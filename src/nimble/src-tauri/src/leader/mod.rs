pub mod hyper;
pub mod input;
pub mod menu;
pub mod model;
pub mod panel;
pub mod portal;
pub mod shortcut;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows", test))]
pub(crate) mod toggle;
pub mod workspace_layer;

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, TryLockError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Listener, Manager, Runtime, WebviewWindow};
use tauri_plugin_global_shortcut::Shortcut;
#[cfg(target_os = "windows")]
use windows::Win32::Foundation::HWND;

use crate::runtime::action::Platform;
use crate::runtime::executor::RunOutcome;
use crate::runtime::{self, RuntimeState};
use model::{Leader, LeaderConfig, LeaderTrigger, MenuItem};

pub const OVERLAY: &str = "overlay";
pub const ACTIVATE_EVENT: &str = "leader://activate";
pub const TRIGGER_STATUS_EVENT: &str = "leader://trigger-status";
pub const CAPS_LOCK_EVENT: &str = "leader://caps-lock";
#[cfg(any(target_os = "linux", target_os = "windows"))]
const NATIVE_INPUT_EVENT: &str = "leader://native-input";
pub const ERROR_EVENT: &str = "leader://error";
pub const ACTIVATE_ARG: &str = "--leader";

#[derive(Debug, Clone, Serialize)]
struct Activation {
    leader: Leader,
    revision: String,
    path: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    capture: Option<u64>,
}

/// The last menu opened, with the captured keys it was sent. Its webview loads
/// this in case it was still starting and missed the events.
#[derive(Debug, Clone)]
struct Opened {
    activation: Activation,
    keys: Vec<Value>,
}

impl Opened {
    #[cfg(any(target_os = "linux", target_os = "windows", test))]
    fn record(&mut self, capture: u64, input: &impl Serialize, key: bool) -> Value {
        let seq = self.keys.len() + 1;
        let event = json!({ "capture": capture, "seq": seq, "input": input });
        if key && self.activation.capture == Some(capture) && seq <= MISSED_KEYS {
            self.keys.push(event.clone());
        }
        event
    }
}

#[cfg(any(target_os = "linux", target_os = "windows", test))]
const MISSED_KEYS: usize = 64;

#[derive(Debug, Clone)]
struct Snapshot {
    config: LeaderConfig,
    revision: String,
}

impl Snapshot {
    fn opening(&self, path: &[String]) -> Option<Activation> {
        let (id, rest) = path.split_first()?;
        let leader = self.config.leader(id)?;
        if !model::opens(&leader.items, rest) {
            return None;
        }
        Some(Activation {
            leader: leader.clone(),
            revision: self.revision.clone(),
            path: rest.to_vec(),
            capture: None,
        })
    }

    fn shortcut_item(&self, path: &[String]) -> Option<MenuItem> {
        let (id, keys) = path.split_first()?;
        if id != workspace_layer::ID
            && self.config.leader(id)?.trigger.mode != model::TriggerMode::Hyper
        {
            return None;
        }
        self.find_item(id, keys, None)
            .ok()
            .filter(|item| !matches!(item, MenuItem::Snippets { .. }))
    }

    fn chords(&self, triggers: &[LeaderTrigger]) -> input::ChordMenus {
        fn add_menu(menus: &mut input::ChordMenus, path: &[String], items: &[MenuItem]) {
            menus.insert(
                path.to_vec(),
                items.iter().map(|item| item.key().to_owned()).collect(),
            );
            for item in items {
                if let MenuItem::Snippets { key, .. } = item {
                    let list = [path, std::slice::from_ref(key)].concat();
                    menus.insert(list, Default::default());
                }
                if cfg!(target_os = "macos")
                    && let MenuItem::Submenu { key, items, .. } = item
                {
                    let mut child = path.to_vec();
                    child.push(key.clone());
                    add_menu(menus, &child, items);
                }
            }
        }

        let mut menus = input::ChordMenus::new();
        for trigger in triggers {
            if let Some((id, rest)) = trigger.path.split_first()
                && let Some(leader) = self.config.leader(id)
                && let Some(items) = model::menu_at(&leader.items, rest)
            {
                add_menu(&mut menus, &trigger.path, items);
            }
        }
        menus
    }

    fn first(&self) -> Option<Vec<String>> {
        Some(vec![self.config.leaders.first()?.id.clone()])
    }

    fn find_item(
        &self,
        leader_id: &str,
        keys: &[String],
        revision: Option<&str>,
    ) -> Result<MenuItem, String> {
        if revision.is_some_and(|revision| menu_changed(&self.revision, revision)) {
            return Err("The leader menu changed. Reopen it before running an action.".into());
        }
        let leader = self
            .config
            .leader(leader_id)
            .ok_or("That leader changed. Open it again.")?;
        model::find_leaf(&leader.items, keys)
            .cloned()
            .ok_or_else(|| "That key does not lead to an action.".into())
    }

    fn try_path(&self, leader_id: &str) -> Result<Vec<String>, String> {
        self.config
            .leader(leader_id)
            .map(|leader| vec![leader.id.clone()])
            .ok_or_else(|| "Save this leader before trying it.".into())
    }
}

#[derive(Default)]
struct Bindings {
    live: Option<Snapshot>,
    registered: Vec<Shortcut>,
    targets: HashMap<u32, Vec<String>>,
    error: Option<String>,
    refused: Vec<shortcut::Refused>,
    recording: Option<u64>,
    lease: u64,
    hyper_shift: bool,
    layout_changed: bool,
}

#[derive(Default)]
pub struct LeaderState {
    native: input::NativeInput,
    shortcut_runner: std::sync::OnceLock<Box<dyn Fn(MenuItem) + Send + Sync>>,
    hyper: Mutex<hyper::HyperState>,
    menu: Mutex<menu::MenuState>,
    opened: Mutex<Option<Opened>>,
    bindings: Mutex<Bindings>,
    update: Mutex<()>,
    retrying: std::sync::atomic::AtomicBool,
    reported: Mutex<Option<Instant>>,
    waiting_report: Mutex<Option<String>>,
    showings: std::sync::atomic::AtomicU64,
    fading: std::sync::atomic::AtomicU64,
    pasting: Mutex<()>,
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    app_windows: Mutex<crate::workspace::LeaderAppWindows>,
}

pub const REPORT_GRACE: Duration = Duration::from_millis(1000);

fn within_grace(reported: Option<Instant>, now: Instant) -> bool {
    reported.is_some_and(|shown| now.saturating_duration_since(shown) < REPORT_GRACE)
}

pub fn on_blur<R: Runtime>(app: &AppHandle<R>) {
    let state = app.state::<LeaderState>();
    if state.native.has_desktop_menu() || fading(app) {
        return;
    }
    #[cfg(target_os = "windows")]
    {
        crate::foreground::trace(|| {
            format!(
                "the menu lost focus with {} in front",
                crate::foreground::front()
            )
        });
        // Windows also reports a blur while the menu is still coming to the front.
        if app
            .get_webview_window(OVERLAY)
            .and_then(|overlay| overlay.hwnd().ok())
            .is_some_and(|window| crate::foreground::is_front(HWND(window.0)))
        {
            return;
        }
    }
    let reported = *lock(&state.reported);
    if !within_grace(reported, Instant::now()) {
        dismiss(app);
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

pub fn read_config(namespace: Option<&Value>) -> Result<LeaderConfig, String> {
    LeaderConfig::from_namespace(namespace, model::default_trigger())
}

fn saved_config(store: &runtime::config::ConfigStore) -> LeaderConfig {
    store
        .read_namespace("leader")
        .ok()
        .and_then(|saved| read_config(saved.as_ref()).ok())
        .unwrap_or_default()
}

pub(crate) fn cut_count(store: &runtime::config::ConfigStore) -> usize {
    fn cuts(items: &[MenuItem]) -> usize {
        items
            .iter()
            .map(|item| match item {
                MenuItem::Submenu { items, .. } => cuts(items),
                _ => 1,
            })
            .sum()
    }
    saved_config(store)
        .leaders
        .iter()
        .map(|leader| cuts(&leader.items))
        .sum()
}

pub(crate) fn watches_keys(store: &runtime::config::ConfigStore) -> bool {
    saved_config(store)
        .leaders
        .iter()
        .any(|leader| leader.trigger.mode != model::TriggerMode::Shortcut)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Loaded {
    config: LeaderConfig,
    revision: String,
    recovered_from: Option<String>,
}

fn load_saved<R: Runtime>(app: &AppHandle<R>) -> Result<Loaded, String> {
    let snapshot = app
        .state::<RuntimeState>()
        .store()
        .load()
        .map_err(|e| e.to_string())?;
    Ok(Loaded {
        config: read_config(snapshot.document.namespaces.get("leader"))?,
        revision: snapshot.revision,
        recovered_from: snapshot.recovered_from,
    })
}

fn load_config<R: Runtime>(app: &AppHandle<R>) -> Result<Snapshot, String> {
    let loaded = load_saved(app)?;
    Ok(Snapshot {
        config: loaded.config,
        revision: loaded.revision,
    })
}

fn load_workspace_shortcuts(
    app: &AppHandle,
    expected: Option<(&str, Shortcut)>,
) -> Result<Snapshot, String> {
    if !cfg!(target_os = "macos") {
        return Err(
            "This Workspace shortcut runs only on macOS. Add it to a leader to use it here.".into(),
        );
    }
    let snapshot = app
        .state::<RuntimeState>()
        .store()
        .load()
        .map_err(|error| error.to_string())?;
    let settings =
        crate::tiling::TilingConfig::from_namespace(snapshot.document.namespaces.get("tiling"))?;
    let layer = settings.shortcuts.workspace_layer;
    if !layer.enabled {
        return Err("Workspace shortcuts are turned off.".into());
    }
    if let Some((key, shortcut)) = expected
        && layer.shortcut(key)? != shortcut
    {
        return Err("The Workspace shortcut changed.".into());
    }
    Ok(Snapshot {
        config: LeaderConfig {
            leaders: vec![layer.leader()],
        },
        revision: snapshot.revision,
    })
}

pub(crate) fn open_workspace_shortcut(app: &AppHandle, key: String, shortcut: Shortcut) {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        match load_workspace_shortcuts(&handle, Some((&key, shortcut))) {
            Ok(live) => {
                let app = handle.clone();
                let _ = handle.run_on_main_thread(move || {
                    present_menu(&app, live, &[workspace_layer::ID.into(), key])
                });
            }
            Err(error) => show_error(&handle, &error),
        }
    });
}

pub fn activate<R: Runtime>(app: &AppHandle<R>) {
    let state = app.state::<LeaderState>();
    let bindings = lock(&state.bindings);
    if bindings.recording.is_some() {
        return;
    }
    let live = bindings.live.clone();
    drop(bindings);
    if let Some(live) = live {
        open_first(app, Ok(live));
    } else {
        let app = app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let live = load_config(&app);
            open_first(&app, live);
        });
    }
}

fn open_first<R: Runtime>(app: &AppHandle<R>, live: Result<Snapshot, String>) {
    match first_menu(live) {
        Ok((live, path)) => present_menu(app, live, &path),
        Err(error) => show_error(app, &error),
    }
}

fn first_menu(live: Result<Snapshot, String>) -> Result<(Snapshot, Vec<String>), String> {
    let live = live?;
    let path = live
        .first()
        .ok_or("You have no leaders yet. Add one on the Leader Cuts page.")?;
    Ok((live, path))
}

impl LeaderState {
    fn start_recording(&self) -> u64 {
        self.native.drop_waiting_menu();
        let mut bindings = lock(&self.bindings);
        bindings.registered.clear();
        bindings.lease = bindings.lease.wrapping_add(1);
        let lease = bindings.lease;
        bindings.recording = Some(lease);
        lease
    }

    fn with_committed_bindings<T>(
        &self,
        select: impl FnOnce(&Bindings) -> Option<T>,
    ) -> Result<Option<T>, Updating> {
        let _update = match self.update.try_lock() {
            Ok(update) => update,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => return Err(Updating),
        };
        let bindings = lock(&self.bindings);
        if bindings.recording.is_some() {
            return Ok(None);
        }
        Ok(select(&bindings))
    }
}

/// The leaders are being reloaded or saved.
#[derive(Debug, PartialEq, Eq)]
struct Updating;

/// Reads the bindings for a key Nimble has already taken from the app in front.
/// During an update, `again` runs on the main thread once it ends. The main thread
/// must not wait itself, because registering shortcuts can need it.
fn committed<R: Runtime, T>(
    app: &AppHandle<R>,
    select: impl FnOnce(&LeaderState, &Bindings) -> Option<T>,
    again: impl FnOnce(&AppHandle<R>) + Send + 'static,
) -> Option<T> {
    let state = app.state::<LeaderState>();
    match state.with_committed_bindings(|bindings| select(&state, bindings)) {
        Ok(selected) => selected,
        Err(Updating) => {
            let app = app.clone();
            tauri::async_runtime::spawn_blocking(move || {
                drop(lock(&app.state::<LeaderState>().update));
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || again(&handle));
            });
            None
        }
    }
}

fn current_live(bindings: &Bindings, current: bool) -> Option<Snapshot> {
    bindings.live.as_ref().filter(|_| current).cloned()
}

fn activate_native<R: Runtime>(app: &AppHandle<R>, path: &[String], generation: u64, held: bool) {
    let retry = path.to_vec();
    let live = committed(
        app,
        |state, bindings| current_live(bindings, state.native.is_current(generation)),
        move |app| activate_native(app, &retry, generation, held),
    );
    if let Some(live) = live {
        present_menu_with_hold(app, live, path, held);
    }
}

fn choose_native(app: &AppHandle, mut path: Vec<String>, key: String, generation: u64) {
    let state = app.state::<LeaderState>();
    let retry = (path.clone(), key.clone());
    let live = committed(
        app,
        |state, bindings| current_live(bindings, state.native.hold_is_current(generation)),
        move |app| choose_native(app, retry.0, retry.1, generation),
    );
    let Some(live) = live else {
        return;
    };
    path.push(key);
    let Some((leader_id, keys)) = path.split_first() else {
        return;
    };
    if let Ok(item) = live.find_item(leader_id, keys, None)
        && !matches!(item, MenuItem::Snippets { .. })
    {
        let menu = if state.native.menu_is_open() {
            CutMenu::Focused
        } else {
            CutMenu::Closed
        };
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let exit = Exit::starting(&app, 0);
            if let Err(error) = run_item(&app, item, menu, &exit).await {
                let own_menu_open = matches!(menu, CutMenu::Focused)
                    && exit.shown(&app)
                    && app.state::<LeaderState>().native.menu_is_open();
                if own_menu_open {
                    dismiss(&app);
                }
                show_error(&app, &error);
            }
        });
    } else if matches!(
        input::session(),
        input::Session::Macos | input::Session::Windows | input::Session::X11
    ) {
        present_menu_with_hold(app, live, &path, cfg!(target_os = "macos"));
    }
}

/// Claims the menu for a Bench. The menu is hidden from then on, so a Bench that
/// cannot start needs its own report.
#[derive(Default)]
struct BenchClaim(std::sync::atomic::AtomicBool);

impl BenchClaim {
    async fn claim(&self, app: &AppHandle, menu: CutMenu, exit: &Exit) -> Result<(), String> {
        let (menu, foreground) = menu.claim(app, exit).await?;
        if foreground.is_some() || matches!(menu, CutMenu::Focused) && exit.released() {
            self.0.store(true, std::sync::atomic::Ordering::Release);
            #[cfg(target_os = "windows")]
            crate::foreground::share();
        }
        Ok(())
    }

    fn report(&self, app: &AppHandle, result: Result<Value, String>) -> Result<Value, String> {
        result.inspect_err(|error| {
            if self.0.load(std::sync::atomic::Ordering::Acquire) {
                show_error(app, error);
            }
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CutMenu {
    Closed,
    Focused,
    Captured(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Close {
    Nothing,
    BeforeAction { settle: Duration },
    AfterAction(u64),
}

const fn close_order(menu: CutMenu, session: input::Session) -> Close {
    match (menu, session) {
        (CutMenu::Closed, _) => Close::Nothing,
        (CutMenu::Captured(id), input::Session::Windows) => Close::AfterAction(id),
        (CutMenu::Focused | CutMenu::Captured(_), _) => Close::BeforeAction {
            settle: CLOSE_SETTLE,
        },
    }
}

const LEAVE_LIMIT: Duration = Duration::from_millis(400);

const fn paste_settle(
    menu: CutMenu,
    session: input::Session,
    paste_waits_for_the_app: bool,
) -> Duration {
    match (menu, session) {
        _ if paste_waits_for_the_app => Duration::ZERO,
        (CutMenu::Captured(_), input::Session::X11) => Duration::ZERO,
        _ => CLOSE_SETTLE,
    }
}

fn leave_time(leave_ms: u64) -> Duration {
    Duration::from_millis(leave_ms).min(LEAVE_LIMIT)
}

#[derive(Clone)]
struct Exit {
    ends: Instant,
    showing: u64,
    replaced: std::sync::Arc<std::sync::OnceLock<bool>>,
    released: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

fn showing<R: Runtime>(app: &AppHandle<R>) -> u64 {
    app.state::<LeaderState>()
        .showings
        .load(std::sync::atomic::Ordering::SeqCst)
}

fn fading<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.state::<LeaderState>()
        .fading
        .load(std::sync::atomic::Ordering::SeqCst)
        == showing(app)
}

impl Exit {
    fn starting<R: Runtime>(app: &AppHandle<R>, leave_ms: u64) -> Self {
        Self {
            ends: Instant::now() + leave_time(leave_ms),
            showing: showing(app),
            replaced: std::sync::Arc::default(),
            released: std::sync::Arc::default(),
        }
    }

    fn before_a_paste(
        &self,
        menu: CutMenu,
        session: input::Session,
        fades_without_keys: bool,
    ) -> Self {
        let keys_wait_for_it =
            matches!(close_order(menu, session), Close::BeforeAction { .. }) && !fades_without_keys;
        Self {
            ends: if keys_wait_for_it {
                Instant::now()
            } else {
                self.ends
            },
            ..self.clone()
        }
    }

    fn released(&self) -> bool {
        self.released.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn release<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        fades_without_keys: bool,
    ) -> Option<tauri::async_runtime::Receiver<()>> {
        use std::sync::atomic::Ordering::SeqCst;
        if !fades_without_keys || self.remaining().is_zero() {
            return None;
        }
        app.state::<LeaderState>()
            .fading
            .store(self.showing, SeqCst);
        self.released.store(true, SeqCst);
        release_menu(app);
        let (exit, handle) = (self.clone(), app.clone());
        let (handed_back, received) = tauri::async_runtime::channel(1);
        let _ = app.run_on_main_thread(move || {
            if exit.shown(&handle)
                && let Some(overlay) = handle.get_webview_window(OVERLAY)
            {
                panel::hand_back(&overlay);
            }
            let _ = handed_back.try_send(());
        });
        self.clone().hide_when_played(app);
        Some(received)
    }

    async fn hand_back<R: Runtime>(&self, app: &AppHandle<R>, fades_without_keys: bool) -> bool {
        match self.release(app, fades_without_keys) {
            Some(mut handed_back) => {
                let _ = handed_back.recv().await;
                true
            }
            None => false,
        }
    }

    async fn hide_now<R: Runtime>(&self, app: &AppHandle<R>) {
        let (exit, handle) = (self.clone(), app.clone());
        let (hidden, mut received) = tauri::async_runtime::channel(1);
        let _ = app.run_on_main_thread(move || {
            if exit.shown(&handle) {
                hide_menu(&handle);
            }
            let _ = hidden.try_send(());
        });
        let _ = received.recv().await;
    }

    fn remaining(&self) -> Duration {
        self.ends.saturating_duration_since(Instant::now())
    }

    fn shown<R: Runtime>(&self, app: &AppHandle<R>) -> bool {
        showing(app) == self.showing
    }

    fn decide(&self, replaced: bool) -> bool {
        *self.replaced.get_or_init(|| replaced)
    }

    async fn replaced<R: Runtime>(&self, app: &AppHandle<R>) -> bool {
        if let Some(replaced) = self.replaced.get() {
            return *replaced;
        }
        let remaining = self.remaining();
        if !remaining.is_zero() {
            let _ = runtime::blocking(move || std::thread::sleep(remaining)).await;
        }
        self.decide(!self.shown(app))
    }

    async fn left<R: Runtime>(&self, app: &AppHandle<R>) {
        let remaining = self.remaining();
        if remaining.is_zero() {
            return;
        }
        let (exit, app) = (self.clone(), app.clone());
        let _ = runtime::blocking(move || {
            std::thread::sleep(remaining);
            let overlay = app.get_webview_window(OVERLAY);
            wait_for(
                || {
                    !exit.shown(&app)
                        || !overlay
                            .as_ref()
                            .is_some_and(|overlay| overlay.is_visible().unwrap_or(false))
                },
                CLOSE_LIMIT,
                Duration::from_millis(5),
            );
        })
        .await;
    }

    fn hide_when_played<R: Runtime>(self, app: &AppHandle<R>) {
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(self.remaining());
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || {
                if self.shown(&handle) {
                    hide_menu(&handle);
                    #[cfg(target_os = "windows")]
                    if self.runs_a_cut() {
                        crate::foreground::share();
                    }
                }
            });
        });
    }

    #[cfg(target_os = "windows")]
    fn runs_a_cut(&self) -> bool {
        self.replaced.get().is_some()
    }
}

impl CutMenu {
    async fn claim(self, app: &AppHandle, exit: &Exit) -> Result<(Self, Option<usize>), String> {
        if let Close::AfterAction(id) = close_order(self, input::session()) {
            exit.decide(false);
            return dismiss_capture(app, id, exit.clone())
                .await
                .map(|foreground| (self, Some(foreground)));
        }
        let foreground = match self {
            Self::Closed => return Ok((self, None)),
            Self::Captured(id) => Some(dismiss_capture(app, id, exit.clone()).await?),
            Self::Focused => {
                if exit.hand_back(app, panel::fades_without_keys()).await {
                    return Ok((self, None));
                }
                None
            }
        };
        if exit.replaced(app).await {
            return Ok((Self::Closed, None));
        }
        Ok((self, foreground))
    }
}

async fn run_item(
    app: &AppHandle,
    item: MenuItem,
    menu: CutMenu,
    exit: &Exit,
) -> Result<Value, String> {
    let ran = run_menu_item(app, item, menu, exit).await?;
    crate::statistics::count(crate::statistics::Feature::LeaderCut);
    Ok(ran)
}

async fn run_menu_item(
    app: &AppHandle,
    item: MenuItem,
    menu: CutMenu,
    exit: &Exit,
) -> Result<Value, String> {
    let (action, opens_on) = match item {
        MenuItem::Action {
            action, opens_on, ..
        } => (*action, opens_on),
        MenuItem::Workspace {
            profile_id, mode, ..
        } => return run_workspace(app, &profile_id, mode, menu, exit).await,
        MenuItem::Bench(item) => return run_bench(app, item.run, menu, exit).await,
        MenuItem::Snippet { snippet, .. } => {
            let removed = snippet_removed(&snippet);
            return run_snippet(app, snippet, removed, menu, exit).await;
        }
        MenuItem::Snippets { .. } | MenuItem::Submenu { .. } => {
            return Err("That key does not lead to an action.".into());
        }
    };
    runtime::executor::preflight(&action, Platform::current()).map_err(|e| e.to_string())?;
    #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
    let mut cut_launch = opens_on
        .as_ref()
        .and_then(|_| toggle::opens_on_app(&action, Platform::current()));
    let (menu, foreground) = menu.claim(app, exit).await?;
    let runs_a_command = matches!(
        action.targets.for_platform(Platform::current()),
        runtime::action::Target::Command { .. }
    );
    if runs_a_command && exit.released() {
        exit.hide_now(app).await;
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    let _ = foreground;
    if let Close::BeforeAction { settle } = close_order(menu, input::session()) {
        close_first(app, menu, exit, settle).await?;
    }
    #[cfg(target_os = "windows")]
    if matches!(menu, CutMenu::Captured(_)) {
        crate::foreground::share();
    }
    #[cfg(target_os = "macos")]
    if let Some(crate::runtime::action::AppId::BundleId { id }) =
        toggle::app_of(&action, Platform::Macos)
    {
        use crate::manager::DeskOutcome;
        let id = id.clone();
        let bundle = id.clone();
        let toggle_apps = menu::settings(app).toggle_apps;
        let outcome = runtime::blocking(move || {
            if toggle_apps && toggle::hide_frontmost(&id) {
                return Ok(DeskOutcome::Done);
            }
            crate::manager::activate_leader_app(&id)
        })
        .await
        .and_then(|result| result)
        .inspect_err(|error| {
            if matches!(menu, CutMenu::Focused) {
                show_error(app, error);
            }
        })?;
        if outcome == DeskOutcome::Done {
            return Ok(json!(RunOutcome::HandedOff));
        }
        let opens_on = runtime::blocking(move || {
            toggle::opens_elsewhere(opens_on, || crate::tiling::macos::app_put_away(&bundle))
        })
        .await?;
        // The app is not running: launch it on its Opens on Workspace, switching there first.
        match opens_on {
            Some(opens_on) => {
                switch_for_opens_on(app, opens_on, matches!(menu, CutMenu::Focused)).await?;
            }
            None => cut_launch = None,
        }
    }
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    if let Some(target) = toggle::app_of(&action, Platform::current()) {
        let target = target.clone();
        let handle = app.clone();
        let hide = menu::settings(app).toggle_apps;
        let reused = runtime::blocking(move || {
            lock(&handle.state::<LeaderState>().app_windows).run(&handle, &target, hide)
        })
        .await?
        .inspect_err(|error| {
            if !matches!(menu, CutMenu::Closed) {
                show_error(app, error);
            }
        })?;
        if reused {
            return Ok(json!(RunOutcome::HandedOff));
        }
    }
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    let opens_on = match (
        opens_on,
        toggle::opens_on_app(&action, Platform::current()).cloned(),
    ) {
        (Some(opens_on), Some(target)) => {
            let handle = app.clone();
            runtime::blocking(move || {
                (crate::manager::opens_on_elsewhere(&opens_on)
                    && !crate::workspace::LeaderAppWindows::any(&handle, &target))
                .then_some(opens_on)
            })
            .await?
        }
        _ => None,
    };
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    let foreground = match opens_on {
        Some(opens_on) => {
            switch_for_opens_on(app, opens_on, !matches!(menu, CutMenu::Closed)).await?;
            match foreground {
                Some(_) => {
                    let handle = app.clone();
                    runtime::blocking(move || crate::workspace::settled_foreground(&handle)).await?
                }
                None => None,
            }
        }
        None => foreground,
    };
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    let focus = match action.targets.for_platform(Platform::current()) {
        crate::runtime::action::Target::App { app: target, .. } => {
            foreground.map(|window| (target.clone(), window))
        }
        _ => None,
    };
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    let focus = match focus {
        Some((target, foreground)) => {
            let handle = app.clone();
            runtime::blocking(move || {
                let before = crate::workspace::cut_windows(&handle, &target);
                (target, foreground, before)
            })
            .await
            .ok()
        }
        None => None,
    };
    let launch = cut_launch.and_then(crate::manager::expect_cut_launch);
    match runtime::run_stored(action).await {
        Ok(outcome) => {
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            if let Some((target, foreground, before)) = focus {
                let handle = app.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    crate::workspace::focus_cut_app(&handle, &target, foreground, &before);
                });
            }
            if let Some(error) = command_failure(&outcome) {
                show_error(app, &error);
            }
            Ok(json!(outcome))
        }
        Err(error) => {
            if let Some(at) = launch {
                crate::manager::cancel_cut_launch(at);
            }
            show_error(app, &error);
            Err(error)
        }
    }
}

async fn close_first(
    app: &AppHandle,
    menu: CutMenu,
    exit: &Exit,
    settle: Duration,
) -> Result<(), String> {
    let (handle, exit) = (app.clone(), exit.clone());
    runtime::blocking(move || {
        if matches!(menu, CutMenu::Focused) && !exit.released() {
            dismiss(&handle);
        }
        wait_for_close(&handle, &exit, settle);
    })
    .await
}

const SNIPPET_GONE: &str = "That snippet was removed. Open the menu again.";

fn snippet_removed(name: &str) -> String {
    format!("The snippet \"{name}\" was removed. Choose another in Leader Cuts.")
}

async fn run_snippet(
    app: &AppHandle,
    name: String,
    removed: String,
    menu: CutMenu,
    exit: &Exit,
) -> Result<Value, String> {
    if cfg!(feature = "desktop-tests") {
        eprintln!("Snippet paste: asked at {} ms", crate::snippets::clock());
    }
    let (handle, wanted) = (app.clone(), name.clone());
    let snippet = runtime::blocking(move || crate::snippets::find(&handle, &wanted))
        .await??
        .ok_or(removed)?;
    #[cfg(target_os = "linux")]
    let held = !matches!(menu, CutMenu::Closed)
        && input::session() == input::Session::Wayland
        && !wait_for_free_modifiers(app).await;
    #[cfg(not(target_os = "linux"))]
    let held = false;
    let menu_seen_with_keys = matches!(menu, CutMenu::Focused)
        && runtime::blocking(crate::snippets::menu_seen_with_keys).await?;
    let exit = exit.before_a_paste(menu, input::session(), panel::fades_without_keys());
    let (menu, _) = menu.claim(app, &exit).await?;
    let pasted = paste_after_the_menu(app, snippet, menu, &exit, held, menu_seen_with_keys).await;
    match pasted {
        Ok(outcome) => {
            crate::snippets::note_use(app, name);
            if outcome == crate::snippets::Outcome::Copied {
                show_error(app, crate::snippets::how_to_paste());
            }
            Ok(Value::Null)
        }
        Err(error) => {
            if !matches!(menu, CutMenu::Closed) {
                show_error(app, &error);
            }
            Err(error)
        }
    }
}

async fn paste_after_the_menu(
    app: &AppHandle,
    snippet: crate::snippets::Prepared,
    menu: CutMenu,
    exit: &Exit,
    held: bool,
    menu_seen_with_keys: bool,
) -> Result<crate::snippets::Outcome, String> {
    if exit.released() {
        exit.hide_now(app).await;
    }
    let session = input::session();
    if matches!(close_order(menu, session), Close::BeforeAction { .. }) {
        let settle = paste_settle(menu, session, crate::snippets::waits_for_the_app());
        close_first(app, menu, exit, settle).await?;
        #[cfg(target_os = "linux")]
        if session == input::Session::Wayland {
            the_desktop_has_seen_the_menu_leave(app, exit).await?;
        }
    }
    let handle = app.clone();
    runtime::blocking(move || {
        let state = handle.state::<LeaderState>();
        let front = crate::snippets::front(&handle);
        let waiting = crate::snippets::Waiting::start();
        let _turn = lock(&state.pasting);
        drop(waiting);
        #[cfg(target_os = "linux")]
        let held = held
            || session == input::Session::X11
                && !(state.native.menu_keys_given_back(CLOSE_LIMIT)
                    && state.native.hyper_let_go(HYPER_LIMIT));
        #[cfg(target_os = "linux")]
        if session == input::Session::X11 {
            state.native.end_hold_on_x11();
        }
        #[cfg(target_os = "linux")]
        let _paused = (session == input::Session::X11
            && state
                .native
                .triggers()
                .iter()
                .any(|trigger| trigger.key == "Insert"))
        .then(|| state.native.paused_on_x11());
        let start = crate::snippets::Start {
            front,
            held,
            menu_was_open: !matches!(menu, CutMenu::Closed),
            menu_seen_with_keys,
            #[cfg(target_os = "linux")]
            left_shift_is_hyper: state.native.left_shift_is_hyper(),
        };
        crate::snippets::paste(&handle, snippet, start)
    })
    .await?
}

async fn report_failure(app: &AppHandle, exit: &Exit, error: &str) {
    if exit.replaced(app).await {
        show_error(app, error);
    }
    exit.left(app).await;
}

#[cfg(target_os = "linux")]
async fn the_desktop_has_seen_the_menu_leave(app: &AppHandle, exit: &Exit) -> Result<(), String> {
    let (handle, exit) = (app.clone(), exit.clone());
    runtime::blocking(move || {
        if let Some(overlay) = handle.get_webview_window(OVERLAY) {
            wait_for(
                || !exit.shown(&handle) || !overlay.is_visible().unwrap_or(false),
                CLOSE_LIMIT,
                Duration::from_millis(1),
            );
        }
    })
    .await?;
    let (seen, mut received) = tauri::async_runtime::channel(1);
    let _ = app.run_on_main_thread(move || {
        if let Some(display) = gtk::gdk::Display::default() {
            display.sync();
        }
        let _ = seen.try_send(());
    });
    let _ = received.recv().await;
    Ok(())
}

#[cfg(target_os = "linux")]
async fn wait_for_free_modifiers(app: &AppHandle) -> bool {
    use gtk::gdk::{Display, Keymap, ModifierType};

    const LIMIT: Duration = Duration::from_secs(3);
    let held = ModifierType::SHIFT_MASK
        | ModifierType::CONTROL_MASK
        | ModifierType::MOD1_MASK
        | ModifierType::MOD4_MASK
        | ModifierType::MOD5_MASK
        | ModifierType::SUPER_MASK;
    let app = app.clone();
    runtime::blocking(move || {
        wait_for(
            || {
                let (reply, free) = std::sync::mpsc::channel();
                let asked = app.run_on_main_thread(move || {
                    let state = Display::default()
                        .and_then(|display| Keymap::for_display(&display))
                        .map(|keymap| ModifierType::from_bits_truncate(keymap.modifier_state()));
                    let _ = reply.send(state.is_none_or(|state| !state.intersects(held)));
                });
                asked.is_err() || free.recv_timeout(LIMIT).unwrap_or(false)
            },
            LIMIT,
            Duration::from_millis(10),
        )
    })
    .await
    .unwrap_or(false)
}

async fn switch_for_opens_on(
    app: &AppHandle,
    opens_on: String,
    report: bool,
) -> Result<(), String> {
    runtime::blocking(move || crate::manager::switch_for_opens_on(&opens_on))
        .await
        .and_then(|result| result)
        .inspect_err(|error| {
            if report {
                show_error(app, error);
            }
        })
}

fn activate_shortcut<R: Runtime>(app: &AppHandle<R>, id: u32) {
    if app.state::<LeaderState>().native.repeats_shortcut() {
        return;
    }
    let activation = committed(
        app,
        |_, bindings| Some((bindings.live.clone()?, bindings.targets.get(&id)?.clone())),
        move |app| activate_shortcut(app, id),
    );
    if let Some((live, path)) = activation {
        present_menu(app, live, &path);
    }
}

#[cfg(target_os = "macos")]
fn activate_secure_path<R: Runtime>(app: &AppHandle<R>, path: &[String]) {
    let retry = path.to_vec();
    let live = committed(
        app,
        |_, bindings| bindings.live.clone(),
        move |app| activate_secure_path(app, &retry),
    );
    if let Some(live) = live {
        present_menu(app, live, path);
    }
}

fn sync_secure_input<R: Runtime>(app: &AppHandle<R>, runtime: Option<input::HyperRuntime>) {
    let state = app.state::<LeaderState>();
    let (triggers, recording) = {
        let bindings = lock(&state.bindings);
        let (triggers, _) = live_triggers(
            bindings.live.as_ref(),
            bindings.error.as_deref(),
            runtime.is_none_or(|rt| rt.include_shift),
        );
        (triggers, bindings.recording.is_some())
    };
    let include_shift = runtime
        .filter(|runtime| runtime.secure_input && !recording)
        .map(|runtime| runtime.include_shift);
    let entries = include_shift
        .map(|include_shift| shortcut::secure_hyper_bindings(&triggers, include_shift))
        .unwrap_or_default();
    shortcut::sync_secure_hotkeys(app, entries, include_shift);
}

fn present_menu<R: Runtime>(app: &AppHandle<R>, live: Snapshot, path: &[String]) {
    present_menu_with_hold(app, live, path, false);
}

fn present_menu_with_hold<R: Runtime>(
    app: &AppHandle<R>,
    live: Snapshot,
    path: &[String],
    held: bool,
) {
    if matches!(
        input::session(),
        input::Session::Windows | input::Session::X11
    ) {
        let handle = app.clone();
        let path = path.to_vec();
        let _ = app.run_on_main_thread(move || present_menu_now(&handle, live, &path, held));
    } else {
        present_menu_now(app, live, path, held);
    }
}

fn present_menu_now<R: Runtime>(app: &AppHandle<R>, live: Snapshot, path: &[String], held: bool) {
    if let Some(item) = live.shortcut_item(path) {
        if let Some(run) = app.state::<LeaderState>().shortcut_runner.get() {
            run(item);
        }
        return;
    }
    if let Some(overlay) = app.get_webview_window(OVERLAY)
        && let Some(mut activation) = live.opening(path)
    {
        let state = app.state::<LeaderState>();
        *lock(&state.reported) = None;
        if held {
            state.native.open_held_menu();
        } else {
            state.native.menu(true);
        }
        let menu = overlay.clone();
        state.native.capture_menu(&overlay, move |capture| {
            activation.capture = capture;
            show_menu(&menu, activation);
        });
    }
}

fn show_menu<R: Runtime>(overlay: &WebviewWindow<R>, activation: Activation) {
    let app = overlay.app_handle();
    let state = app.state::<LeaderState>();
    if activation
        .capture
        .is_some_and(|id| !state.native.capture_active(id))
    {
        return;
    }
    let non_activating = activation.capture.is_some();
    #[cfg(target_os = "linux")]
    if model::has_snippets(&activation.leader.items) {
        crate::bar::note_front_app();
    }
    crate::highlight::report_leader(app, true);
    *lock(&state.opened) = Some(Opened {
        activation: activation.clone(),
        keys: Vec::new(),
    });
    panel::reveal(overlay, false);
    let placement = menu::announce(app);
    let _ = overlay.emit(ACTIVATE_EVENT, activation);
    present(overlay, non_activating, &placement);
}

#[cfg(target_os = "linux")]
static PRESENTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn present<R: Runtime>(
    overlay: &WebviewWindow<R>,
    non_activating: bool,
    placement: &menu::Placement,
) {
    let app = overlay.app_handle().clone();
    app.state::<LeaderState>()
        .showings
        .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    #[cfg(target_os = "linux")]
    {
        use gtk::prelude::GtkWindowExt;
        let _ = overlay.set_focusable(!non_activating);
        if input::session() == input::Session::X11
            && let Ok(window) = overlay.gtk_window()
        {
            window.set_focus_on_map(!non_activating);
        }
        let first = !PRESENTED.swap(true, std::sync::atomic::Ordering::SeqCst);
        // Capture realizes the window on X11, so it can take its place before it shows.
        // Moving it afterwards would shift the choices under the pointer.
        if !first || non_activating {
            menu::place_at(overlay, placement);
        }
        panel::take_keyboard(overlay, !non_activating);
        let _ = overlay.show();
        let window = overlay.clone();
        std::thread::spawn(move || {
            let shown = wait_for(
                || window.is_visible().unwrap_or(false),
                Duration::from_millis(500),
                Duration::from_millis(10),
            );
            if shown {
                menu::place(&app, &window);
                if !non_activating && !app.state::<LeaderState>().native.has_desktop_menu() {
                    let _ = window.set_focus();
                }
            }
        });
    }
    #[cfg(not(target_os = "linux"))]
    {
        #[cfg(target_os = "windows")]
        let _ = overlay.set_focusable(!non_activating);
        menu::place_at(overlay, placement);
        #[cfg(target_os = "windows")]
        if non_activating {
            if !panel::show_non_activating(overlay) {
                dismiss(&app);
            }
            return;
        }
        // Showing the menu activates it, so Nimble needs the right to do that first.
        #[cfg(target_os = "windows")]
        crate::foreground::claim();
        let _ = overlay.show();
        #[cfg(target_os = "windows")]
        if let Ok(window) = overlay.hwnd() {
            let raised = crate::foreground::activate(HWND(window.0));
            crate::foreground::trace(|| format!("the focused menu opened: {raised}"));
        }
        if !non_activating && !panel::is_panel() {
            let _ = overlay.set_focus();
        }
    }
}

pub fn wait_for(ready: impl Fn() -> bool, limit: Duration, every: Duration) -> bool {
    let deadline = Instant::now() + limit;
    loop {
        if ready() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(every);
    }
}

pub fn dismiss<R: Runtime>(app: &AppHandle<R>) {
    if matches!(
        input::session(),
        input::Session::Windows | input::Session::X11
    ) {
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || dismiss_now(&handle));
    } else {
        dismiss_now(app);
    }
}

fn dismiss_now<R: Runtime>(app: &AppHandle<R>) {
    release_menu(app);
    hide_menu(app);
}

fn release_menu<R: Runtime>(app: &AppHandle<R>) {
    let state = app.state::<LeaderState>();
    state.native.menu(false);
    if matches!(
        input::session(),
        input::Session::Windows | input::Session::X11
    ) {
        *lock(&state.reported) = None;
    }
    crate::highlight::report_leader(app, false);
}

fn hide_menu<R: Runtime>(app: &AppHandle<R>) {
    if let Some(overlay) = app.get_webview_window(OVERLAY) {
        panel::hide(&overlay);
    }
    #[cfg(target_os = "macos")]
    if !panel::is_panel() {
        let main_visible = app
            .get_webview_window("main")
            .and_then(|w| w.is_visible().ok())
            .unwrap_or(false);
        if !main_visible {
            let _ = app.hide();
        }
    }
    let waiting = lock(&app.state::<LeaderState>().waiting_report).take();
    if let Some(message) = waiting {
        show_error(app, &message);
    }
}

fn waits_for_menu(state: &LeaderState, message: &str) -> bool {
    let mut waiting = lock(&state.waiting_report);
    let waits = state.native.menu_is_open() && lock(&state.reported).is_none();
    if waits {
        *waiting = Some(message.to_owned());
    }
    waits
}

async fn dismiss_capture(app: &AppHandle, id: u64, leaving: Exit) -> Result<usize, String> {
    let (reply, mut received) = tauri::async_runtime::channel(1);
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let foreground = handle.state::<LeaderState>().native.close_capture(id);
        if foreground.is_some() {
            if leaving.remaining().is_zero() {
                dismiss_now(&handle);
            } else {
                release_menu(&handle);
                leaving.hide_when_played(&handle);
            }
        }
        let _ = reply.try_send(foreground);
    })
    .map_err(|error| error.to_string())?;
    received
        .recv()
        .await
        .flatten()
        .ok_or_else(|| "The leader menu has closed.".to_owned())
}

const RETRY_REFUSED: Duration = Duration::from_secs(10);
const CLOSE_LIMIT: Duration = Duration::from_millis(500);
#[cfg(target_os = "linux")]
const HYPER_LIMIT: Duration = Duration::from_secs(3);
const CLOSE_SETTLE: Duration = Duration::from_millis(50);

#[cfg(all(
    any(target_os = "linux", target_os = "windows"),
    feature = "desktop-tests"
))]
pub(crate) fn capture_state(app: &AppHandle) -> Value {
    app.state::<LeaderState>().native.capture_state()
}

#[cfg(all(
    any(target_os = "linux", target_os = "windows"),
    feature = "desktop-tests"
))]
pub(crate) fn ready(app: &AppHandle) -> bool {
    let Ok(saved) = app.state::<RuntimeState>().store().current_revision() else {
        return false;
    };
    let state = app.state::<LeaderState>();
    state.native.ready()
        && state.with_committed_bindings(|bindings| {
            bindings
                .live
                .as_ref()
                .filter(|live| live.revision == saved)
                .map(|_| ())
        }) == Ok(Some(()))
}

fn open_capture(state: &LeaderState) -> Option<Opened> {
    lock(&state.opened).clone().filter(|opened| {
        opened
            .activation
            .capture
            .is_some_and(|id| state.native.capture_active(id))
    })
}

fn wait_for_close<R: Runtime>(app: &AppHandle<R>, exit: &Exit, settle: Duration) {
    if let Some(overlay) = app.get_webview_window(OVERLAY) {
        wait_for(
            || exit.released() || !exit.shown(app) || !overlay.is_visible().unwrap_or(false),
            CLOSE_LIMIT,
            Duration::from_millis(5),
        );
    }
    std::thread::sleep(settle);
}

#[cfg(all(target_os = "windows", feature = "desktop-tests"))]
pub(crate) fn simulate_session_change(app: &AppHandle, locked: bool) -> Result<(), String> {
    app.state::<LeaderState>()
        .native
        .simulate_session_change(locked)
}

#[cfg(all(target_os = "windows", feature = "desktop-tests"))]
pub(crate) fn simulate_capture_unavailable(app: &AppHandle) {
    app.state::<LeaderState>()
        .native
        .simulate_capture_unavailable();
}

pub fn start(app: &AppHandle) {
    let handle = app.clone();
    let _ = app
        .state::<LeaderState>()
        .shortcut_runner
        .set(Box::new(move |item| {
            let app = handle.clone();
            tauri::async_runtime::spawn(async move {
                let exit = Exit::starting(&app, 0);
                if let Err(error) = run_item(&app, item, CutMenu::Closed, &exit).await {
                    show_error(&app, &error);
                }
            });
        }));
    if let Some(overlay) = app.get_webview_window(OVERLAY) {
        panel::convert(&overlay);
    }
    #[cfg(target_os = "macos")]
    {
        let handle = app.clone();
        runtime::key_layout::macos::follow(move || {
            lock(&handle.state::<LeaderState>().bindings).layout_changed = true;
            refresh_saved(&handle);
        });
        hyper::follow_session(app);
    }
    refresh_saved(app);
    let handle = app.clone();
    app.listen(runtime::CONFIG_CHANGED_EVENT, move |_| {
        refresh_saved(&handle)
    });
    follow_status(app);
    input::start(app);
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || hyper::start(&handle));
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || menu::start(&handle));
}

fn follow_status<R: Runtime>(app: &AppHandle<R>) {
    let handle = app.clone();
    app.listen(TRIGGER_STATUS_EVENT, move |_| {
        let app = handle.clone();
        tauri::async_runtime::spawn_blocking(move || {
            hyper::sync(&app);
            #[cfg(target_os = "linux")]
            crate::snippets::warm(&app);
        });
    });
}

fn refresh_saved<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<LeaderState>();
        let _update = lock(&state.update);
        match load_config(&app) {
            Ok(live) => {
                let include_shift = hyper::status(&app).include_shift;
                let unchanged = {
                    let mut bindings = lock(&state.bindings);
                    let moved = std::mem::take(&mut bindings.layout_changed);
                    !moved
                        && bindings.hyper_shift == include_shift
                        && bindings.live.as_ref().is_some_and(|previous| {
                            previous.revision == live.revision && previous.config == live.config
                        })
                };
                if unchanged {
                    return;
                }
                let validation = live.config.validate_bindings();
                let triggers = if validation.is_ok() {
                    live.config.bindings(include_shift)
                } else {
                    Vec::new()
                };
                let registration = use_triggers(&app, &triggers);
                let triggers = if registration.is_ok() {
                    triggers
                } else {
                    Vec::new()
                };
                install_config(
                    &app,
                    live,
                    &triggers,
                    validation.err().or(registration.err()),
                    include_shift,
                );
            }
            Err(error) => {
                let _ = set_shortcuts(&app, &[]);
                let include_shift = hyper::status(&app).include_shift;
                let mut bindings = lock(&state.bindings);
                bindings.hyper_shift = include_shift;
                state.native.drop_waiting_menu();
                bindings.live = None;
                bindings.targets.clear();
                bindings.refused.clear();
                bindings.error = Some(error);
                state.native.configure(&[]);
                portal::start(&app, &[]);
                let _ = app.emit(TRIGGER_STATUS_EVENT, ());
            }
        }
    });
}

fn set_shortcuts<R: Runtime>(app: &AppHandle<R>, requested: &[Shortcut]) -> Result<(), String> {
    let state = app.state::<LeaderState>();
    let bindings = lock(&state.bindings);
    if input::session() == input::Session::Wayland || bindings.recording.is_some() {
        return Ok(());
    }
    let old = bindings.registered.clone();
    drop(bindings);
    shortcut::replace(app, &old, requested)?;
    lock(&state.bindings).registered = requested.to_vec();
    Ok(())
}

fn use_triggers<R: Runtime>(app: &AppHandle<R>, triggers: &[LeaderTrigger]) -> Result<(), String> {
    let state = app.state::<LeaderState>();
    let registration = register_triggers(app, triggers);
    if registration.is_err() {
        let _ = set_shortcuts(app, &[]);
        state.native.configure(&[]);
    }
    let (refused, result) = match registration {
        Ok(refused) => (refused, Ok(())),
        Err(error) => (Vec::new(), Err(error)),
    };
    if !refused.is_empty() {
        retry_later(app);
    }
    lock(&state.bindings).refused = refused;
    result
}

fn register_triggers<R: Runtime>(
    app: &AppHandle<R>,
    triggers: &[LeaderTrigger],
) -> Result<Vec<shortcut::Refused>, String> {
    let state = app.state::<LeaderState>();
    let wanted: Vec<_> = shortcut::bindings(triggers)?
        .into_iter()
        .map(|(key, _)| key)
        .collect();
    let mut held = lock(&state.bindings).registered.clone();
    held.retain(|key| wanted.contains(key));
    set_shortcuts(app, &held)?;
    state.native.apply(triggers)?;
    Ok(shortcut::add_each(held, wanted, |keys| {
        set_shortcuts(app, keys)
    }))
}

fn retry_later<R: Runtime>(app: &AppHandle<R>) {
    use std::sync::atomic::Ordering;

    if app
        .state::<LeaderState>()
        .retrying
        .swap(true, Ordering::Relaxed)
    {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(RETRY_REFUSED);
        app.state::<LeaderState>()
            .retrying
            .store(false, Ordering::Relaxed);
        retry_refused(&app);
    });
}

fn retry_refused<R: Runtime>(app: &AppHandle<R>) {
    let workspace_keys = workspace_keys(app);
    let state = app.state::<LeaderState>();
    let _update = lock(&state.update);
    let (held, refused) = {
        let bindings = lock(&state.bindings);
        if bindings.recording.is_some() {
            return;
        }
        (bindings.registered.clone(), bindings.refused.clone())
    };
    let (yielded, free): (Vec<_>, Vec<_>) = refused.into_iter().partition(|(key, _)| {
        workspace_keys
            .as_ref()
            .is_none_or(|keys| keys.contains(&key.id()))
    });
    let tried = free.len();
    let still = shortcut::add_each(held, free.into_iter().map(|(key, _)| key), |keys| {
        set_shortcuts(app, keys)
    });
    if !still.is_empty() || workspace_keys.is_none() && !yielded.is_empty() {
        retry_later(app);
    }
    if still.len() < tried {
        lock(&state.bindings).refused = [yielded, still].concat();
        let _ = app.emit(TRIGGER_STATUS_EVENT, ());
    }
}

fn workspace_keys<R: Runtime>(app: &AppHandle<R>) -> Option<std::collections::BTreeSet<u32>> {
    let saved = app
        .state::<RuntimeState>()
        .store()
        .read_namespace("tiling")
        .ok()?;
    crate::manager::configured_keys(saved.as_ref()).ok()
}

fn refusals(state: &LeaderState) -> Vec<shortcut::Refused> {
    let mut refused = lock(&state.bindings).refused.clone();
    refused.extend(state.native.refused());
    refused
}

fn install_config<R: Runtime>(
    app: &AppHandle<R>,
    live: Snapshot,
    triggers: &[LeaderTrigger],
    error: Option<String>,
    include_shift: bool,
) {
    let state = app.state::<LeaderState>();
    let targets = shortcut::bindings(triggers)
        .unwrap_or_default()
        .into_iter()
        .map(|(key, trigger)| (key.id(), trigger.path.clone()))
        .collect();
    state.native.set_chords(live.chords(triggers));
    {
        let mut bindings = lock(&state.bindings);
        if bindings
            .live
            .as_ref()
            .is_some_and(|old| menu_changed(&live.revision, &old.revision))
        {
            state.native.drop_waiting_menu();
        }
        bindings.live = Some(live);
        bindings.hyper_shift = include_shift;
        bindings.targets = targets;
        bindings.error = error;
    }
    portal::start(app, triggers);
    sync_secure_input(app, hyper::active_runtime(app));
    let _ = app.emit(TRIGGER_STATUS_EVENT, ());
}

fn live_triggers(
    live: Option<&Snapshot>,
    existing_error: Option<&str>,
    include_shift: bool,
) -> (Vec<LeaderTrigger>, Option<String>) {
    match live {
        Some(live) => match live.config.validate_bindings() {
            Ok(()) => (live.config.bindings(include_shift), None),
            Err(error) => (Vec::new(), Some(error)),
        },
        None => (Vec::new(), existing_error.map(str::to_owned)),
    }
}

fn menu_changed(on_disk: &str, opened: &str) -> bool {
    let outside_settings = |part: &&str| {
        !matches!(
            part.split_once('='),
            Some(("graph" | runtime::settings::SETTINGS, _))
        )
    };
    on_disk
        .split(';')
        .filter(outside_settings)
        .ne(opened.split(';').filter(outside_settings))
}

fn leaders_changed(on_disk: &str, based_on: &str) -> bool {
    runtime::config::revision_part(on_disk, "leaders")
        != runtime::config::revision_part(based_on, "leaders")
}

fn keep_unread(raw: Option<Value>, edited: Value) -> Value {
    let Some(raw) = raw.filter(|raw| raw.get("leaders").is_some_and(Value::is_array)) else {
        return edited;
    };
    let previous = read_config(Some(&raw))
        .ok()
        .and_then(|read| serde_json::to_value(read).ok());
    match previous {
        Some(previous) => runtime::edits::apply_edits(&raw, &previous, edited),
        None => edited,
    }
}

fn save_config<R: Runtime>(
    app: &AppHandle<R>,
    config: LeaderConfig,
    based_on: &str,
) -> Result<Value, String> {
    config.validate()?;
    let value = serde_json::to_value(&config).map_err(|e| e.to_string())?;
    let state = app.state::<LeaderState>();
    let _update = lock(&state.update);
    let store = app.state::<RuntimeState>().store();
    let revision = store.current_revision().map_err(|e| e.to_string())?;
    if leaders_changed(&revision, based_on) {
        return Err(runtime::config::ConfigError::Conflict { on_disk: revision }.to_string());
    }
    let hyper_status = hyper::status(app);
    let include_shift = hyper_status.include_shift;
    let triggers = config.bindings(include_shift);
    let (old, old_error, was_recording) = {
        let mut bindings = lock(&state.bindings);
        let (old, old_error) = live_triggers(
            bindings.live.as_ref(),
            bindings.error.as_deref(),
            include_shift,
        );
        hyper::validate_trigger_changes(&state, hyper_status.supported, &old, &triggers)?;
        let was_recording = bindings.recording.take().is_some();
        (old, old_error, was_recording)
    };
    if was_recording {
        state.native.pause(false);
    }
    let problem = use_triggers(app, &triggers)
        .err()
        .or_else(|| shortcut::refusal(&shortcut::newly_refused(&refusals(&state), &old)));
    let restore = || {
        let restored = use_triggers(app, &old);
        lock(&state.bindings).error = old_error.or(restored.err());
        let _ = app.emit(TRIGGER_STATUS_EVENT, ());
    };
    if let Some(error) = problem {
        restore();
        return Err(error);
    }
    let saved = store.update_namespace("leader", based_on, |raw| Ok(keep_unread(raw, value)));
    let revision = match saved {
        Ok(revision) => revision,
        Err(error) => {
            restore();
            return Err(error.to_string());
        }
    };
    install_config(
        app,
        Snapshot {
            config,
            revision: revision.clone(),
        },
        &triggers,
        None,
        include_shift,
    );
    runtime::announce_change(app, &revision);
    Ok(json!({ "revision": revision }))
}

fn stop_recording<R: Runtime>(app: &AppHandle<R>, lease: Option<u64>) -> Result<(), String> {
    let state = app.state::<LeaderState>();
    let _update = lock(&state.update);
    let include_shift = hyper::status(app).include_shift;
    let (triggers, validation_error) = {
        let mut bindings = lock(&state.bindings);
        if bindings.recording.is_none() || (lease.is_some() && lease != bindings.recording) {
            return Ok(());
        }
        bindings.recording = None;
        live_triggers(
            bindings.live.as_ref(),
            bindings.error.as_deref(),
            include_shift,
        )
    };
    state.native.pause(false);
    let update = use_triggers(app, &triggers);
    sync_secure_input(app, hyper::active_runtime(app));
    lock(&state.bindings).error = validation_error.or(update.clone().err());
    let _ = app.emit(TRIGGER_STATUS_EVENT, ());
    update
}

fn record<R: Runtime>(app: &AppHandle<R>, enabled: bool) -> Result<(), String> {
    if !enabled {
        return stop_recording(app, None);
    }
    let state = app.state::<LeaderState>();
    let _update = lock(&state.update);
    let old = lock(&state.bindings).registered.clone();
    shortcut::replace(app, &old, &[])?;
    let lease = state.start_recording();
    state.native.pause(true);
    sync_secure_input(app, None);
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(16));
        let _ = stop_recording(&app, Some(lease));
    });
    Ok(())
}

fn show_error<R: Runtime>(app: &AppHandle<R>, message: &str) {
    let Some(overlay) = app.get_webview_window(OVERLAY) else {
        return;
    };
    let app = app.clone();
    let message = message.to_owned();
    std::thread::spawn(move || {
        wait_for(
            || !overlay.is_visible().unwrap_or(false),
            Duration::from_millis(500),
            Duration::from_millis(10),
        );
        if waits_for_menu(&app.state::<LeaderState>(), &message) {
            return;
        }
        if matches!(
            input::session(),
            input::Session::Windows | input::Session::X11
        ) {
            let _ = app.run_on_main_thread(move || {
                let state = overlay.app_handle().state::<LeaderState>();
                state.native.menu(true);
                let menu = overlay.clone();
                state.native.capture_menu(&overlay, move |capture| {
                    let state = menu.app_handle().state::<LeaderState>();
                    if capture.is_some_and(|id| !state.native.capture_active(id)) {
                        return;
                    }
                    *lock(&state.reported) = Some(Instant::now());
                    let placement = menu::announce(menu.app_handle());
                    let _ = menu.emit(
                        ERROR_EVENT,
                        json!({ "message": message, "capture": capture }),
                    );
                    crate::highlight::report_leader(menu.app_handle(), true);
                    present(&menu, capture.is_some(), &placement);
                });
            });
            return;
        }
        *lock(&app.state::<LeaderState>().reported) = Some(Instant::now());
        let placement = menu::announce(&app);
        panel::reveal(&overlay, false);
        let _ = overlay.emit(ERROR_EVENT, &message);
        present(&overlay, false, &placement);
        std::thread::sleep(REPORT_GRACE);
        let still_reporting = lock(&app.state::<LeaderState>().reported).is_some();
        if still_reporting
            && closes_after_grace(
                overlay.is_visible().unwrap_or(false),
                overlay.is_focused().unwrap_or(false),
            )
        {
            dismiss(&app);
        }
    });
}

fn closes_after_grace(visible: bool, focused: bool) -> bool {
    visible && !focused
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeaderStatus {
    pub default_trigger: Option<LeaderTrigger>,
    pub error: Option<String>,
    pub refused: Vec<String>,
    pub suggestions: Vec<String>,
    pub native_input: bool,
    pub native_error: Option<String>,
    pub portal: portal::PortalStatus,
    pub hyper: hyper::HyperStatus,
}

#[derive(Debug, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum LeaderRequest {
    Status,
    Load,
    Validate {
        items: Vec<MenuItem>,
    },
    SaveConfig {
        config: LeaderConfig,
        based_on: String,
    },
    RecordTrigger {
        enabled: bool,
    },
    StillActive,
    SetHyper {
        #[serde(flatten)]
        config: hyper::HyperConfig,
    },
    MenuSettings,
    MenuLook,
    SetMenuSettings {
        settings: menu::MenuSettings,
    },
    Run {
        leader_id: String,
        keys: Vec<String>,
        revision: Option<String>,
        capture: Option<u64>,
        #[serde(default)]
        leave_ms: u64,
    },
    /// The key of a Bench was pressed, and its run follows once the menu has left.
    HandOff {
        leader_id: String,
        keys: Vec<String>,
        revision: Option<String>,
        at: f64,
    },
    Snippets,
    PasteSnippet {
        name: String,
        capture: Option<u64>,
        #[serde(default)]
        leave_ms: u64,
    },
    NewSnippet {
        name: String,
        capture: Option<u64>,
    },
    Dismiss {
        capture: Option<u64>,
        #[serde(default)]
        leave_ms: u64,
    },
    Reveal,
    Activate,
    Open {
        leader_id: String,
    },
}

fn status<R: Runtime>(app: &AppHandle<R>) -> LeaderStatus {
    let state = app.state::<LeaderState>();
    let native = state.native.capability();
    let refused = refusals(&state);
    let (error, triggers) = {
        let bindings = lock(&state.bindings);
        let (triggers, _) = live_triggers(bindings.live.as_ref(), None, bindings.hyper_shift);
        (bindings.error.clone(), triggers)
    };
    LeaderStatus {
        default_trigger: model::default_trigger(),
        error: error.or_else(|| shortcut::refusal(&refused)),
        refused: shortcut::refused_leaders(&refused, &triggers),
        suggestions: shortcut::suggestions()
            .into_iter()
            .map(String::from)
            .collect(),
        native_input: native.available,
        native_error: native.error,
        portal: portal::status(),
        hyper: hyper::status(app),
    }
}

fn command_failure(outcome: &RunOutcome) -> Option<String> {
    match outcome {
        RunOutcome::TimedOut { output } => {
            Some(with_output("The command timed out.", output, false))
        }
        RunOutcome::Exited {
            code,
            stdout,
            stderr,
            truncated,
        } if *code != Some(0) => {
            let message = code.map_or_else(
                || "The command was stopped.".into(),
                |code| format!("The command exited with code {code}."),
            );
            let detail = if stderr.trim().is_empty() {
                stdout.trim()
            } else {
                stderr.trim()
            };
            Some(with_output(&message, detail, *truncated))
        }
        _ => None,
    }
}

fn with_output(message: &str, output: &str, truncated: bool) -> String {
    let mut excerpt = output.trim().chars();
    let body: String = excerpt.by_ref().take(600).collect();
    let suffix = if truncated || excerpt.next().is_some() {
        " (Output shortened.)"
    } else {
        ""
    };
    if body.is_empty() {
        format!("{message}{suffix}")
    } else {
        format!("{message}\n{body}{suffix}")
    }
}

async fn pressed_item(
    app: &AppHandle,
    leader_id: &str,
    keys: &[String],
    revision: Option<&str>,
) -> Result<MenuItem, String> {
    let live = if leader_id == workspace_layer::ID {
        let handle = app.clone();
        runtime::blocking(move || load_workspace_shortcuts(&handle, None)).await??
    } else {
        fresh(app).await?
    };
    live.find_item(leader_id, keys, revision)
}

const fn bench_action(run: model::BenchRun) -> crate::workspace::BenchAction {
    match run {
        model::BenchRun::Back => crate::workspace::BenchAction::Back,
        model::BenchRun::Reapply => crate::workspace::BenchAction::Reapply,
    }
}

fn pressed_bench(item: &MenuItem) -> Option<crate::workspace::Pressed> {
    match item {
        MenuItem::Workspace {
            profile_id, mode, ..
        } => Some(crate::workspace::Pressed::Saved(profile_id.clone(), *mode)),
        MenuItem::Bench(item) => Some(crate::workspace::Pressed::Action(bench_action(item.run))),
        MenuItem::Action { .. }
        | MenuItem::Snippets { .. }
        | MenuItem::Snippet { .. }
        | MenuItem::Submenu { .. } => None,
    }
}

async fn run_workspace(
    app: &AppHandle,
    profile_id: &str,
    mode: model::WorkspaceMode,
    menu: CutMenu,
    exit: &Exit,
) -> Result<Value, String> {
    let overlay = app.clone();
    let report = app.clone();
    let leaving = exit.clone();
    let claim = BenchClaim::default();
    let result = crate::workspace::run_saved(
        app,
        profile_id,
        mode,
        claim.claim(app, menu, exit),
        move || {
            if matches!(menu, CutMenu::Focused) && !leaving.released() && leaving.shown(&overlay) {
                dismiss(&overlay);
            }
        },
        move |shortfall| {
            if let Some(message) = shortfall {
                show_error(&report, &message);
            }
        },
    )
    .await;
    claim.report(app, result)
}

async fn run_bench(
    app: &AppHandle,
    run: model::BenchRun,
    menu: CutMenu,
    exit: &Exit,
) -> Result<Value, String> {
    let overlay = app.clone();
    let report = app.clone();
    let leaving = exit.clone();
    let action = bench_action(run);
    let claim = BenchClaim::default();
    let result = crate::workspace::run_bench(
        app,
        action,
        claim.claim(app, menu, exit),
        move || {
            if matches!(menu, CutMenu::Focused) && !leaving.released() && leaving.shown(&overlay) {
                dismiss(&overlay);
            }
        },
        move |shortfall| {
            if let Some(message) = shortfall {
                show_error(&report, &message);
            }
        },
    )
    .await;
    claim.report(app, result)
}

async fn still_active() -> Result<bool, String> {
    #[cfg(target_os = "linux")]
    return runtime::blocking(crate::x11_client::nimble_is_active).await;
    #[cfg(not(target_os = "linux"))]
    Ok(false)
}

#[tauri::command]
pub async fn leader_request(app: AppHandle, request: LeaderRequest) -> Result<Value, String> {
    match request {
        LeaderRequest::Status => serde_json::to_value(status(&app)).map_err(|e| e.to_string()),
        LeaderRequest::Load => {
            let handle = app.clone();
            let loaded = runtime::blocking(move || load_saved(&handle)).await??;
            let mut loaded = serde_json::to_value(loaded).map_err(|e| e.to_string())?;
            // A menu opened while its webview was still starting missed its event.
            if let Some(opened) = open_capture(&app.state::<LeaderState>()) {
                loaded["activation"] = json!(opened.activation);
                loaded["keys"] = json!(opened.keys);
            }
            Ok(loaded)
        }
        LeaderRequest::Validate { items } => model::validate(&items).map(|()| Value::Null),
        LeaderRequest::SaveConfig { config, based_on } => {
            let handle = app.clone();
            runtime::blocking(move || save_config(&handle, config, &based_on)).await?
        }
        LeaderRequest::SetHyper { config } => {
            let handle = app.clone();
            let status = runtime::blocking(move || hyper::set_config(&handle, config)).await??;
            serde_json::to_value(status).map_err(|e| e.to_string())
        }
        LeaderRequest::MenuSettings => {
            serde_json::to_value(menu::settings(&app)).map_err(|e| e.to_string())
        }
        LeaderRequest::MenuLook => {
            serde_json::to_value(menu::look(&app)).map_err(|e| e.to_string())
        }
        LeaderRequest::SetMenuSettings { settings } => {
            let handle = app.clone();
            let saved = runtime::blocking(move || menu::set(&handle, settings)).await??;
            serde_json::to_value(saved).map_err(|e| e.to_string())
        }
        LeaderRequest::RecordTrigger { enabled } => {
            let handle = app.clone();
            runtime::blocking(move || record(&handle, enabled)).await??;
            Ok(Value::Null)
        }
        LeaderRequest::StillActive => still_active().await.map(Value::Bool),
        LeaderRequest::Run {
            leader_id,
            keys,
            revision,
            capture,
            leave_ms,
        } => {
            let exit = Exit::starting(&app, leave_ms);
            let menu = capture.map_or(CutMenu::Focused, CutMenu::Captured);
            let result = match pressed_item(&app, &leader_id, &keys, revision.as_deref()).await {
                Ok(item) => run_item(&app, item, menu, &exit).await,
                Err(error) => Err(error),
            };
            if let Err(error) = &result {
                crate::bar::catch_bench(&app, None);
                report_failure(&app, &exit, error).await;
            }
            result
        }
        LeaderRequest::Snippets => {
            let handle = app.clone();
            let selector = runtime::blocking(move || crate::snippets::select(&handle)).await??;
            serde_json::to_value(selector).map_err(|error| error.to_string())
        }
        LeaderRequest::PasteSnippet {
            name,
            capture,
            leave_ms,
        } => {
            let exit = Exit::starting(&app, leave_ms);
            let menu = capture.map_or(CutMenu::Focused, CutMenu::Captured);
            let result = run_snippet(&app, name, SNIPPET_GONE.into(), menu, &exit).await;
            match &result {
                Ok(_) => crate::statistics::count(crate::statistics::Feature::LeaderCut),
                Err(error) => report_failure(&app, &exit, error).await,
            }
            result
        }
        LeaderRequest::NewSnippet { name, capture } => {
            match capture {
                Some(id) => {
                    let exit = Exit::starting(&app, 0);
                    dismiss_capture(&app, id, exit).await?;
                }
                None => dismiss(&app),
            }
            runtime::blocking(move || crate::main_window::new_snippet(&app, &name)).await??;
            Ok(Value::Null)
        }
        LeaderRequest::HandOff {
            leader_id,
            keys,
            revision,
            at,
        } => {
            let item = pressed_item(&app, &leader_id, &keys, revision.as_deref()).await?;
            if let Some(pressed) = pressed_bench(&item)
                && let Some(caught) = crate::workspace::caught(&app, pressed, at).await
            {
                crate::bar::catch_bench(&app, Some(&caught));
            }
            Ok(Value::Null)
        }
        LeaderRequest::Dismiss { capture, leave_ms } => {
            let exit = Exit::starting(&app, leave_ms);
            if let Some(id) = capture {
                let _ = dismiss_capture(&app, id, exit).await;
            } else {
                let _ = exit.release(&app, panel::fades_without_keys());
                if !exit.released() && !exit.replaced(&app).await {
                    dismiss(&app);
                }
            }
            Ok(Value::Null)
        }
        LeaderRequest::Reveal => {
            if let Some(overlay) = app.get_webview_window(OVERLAY) {
                panel::reveal(&overlay, true);
            }
            Ok(Value::Null)
        }
        LeaderRequest::Activate => {
            activate(&app);
            Ok(Value::Null)
        }
        LeaderRequest::Open { leader_id } => {
            let live = fresh(&app).await?;
            let path = live.try_path(&leader_id)?;
            present_menu(&app, live, &path);
            Ok(Value::Null)
        }
    }
}

async fn fresh(app: &AppHandle) -> Result<Snapshot, String> {
    let handle = app.clone();
    runtime::blocking(move || load_config(&handle)).await?
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_menu_keeps_the_keys_its_webview_may_have_missed() {
        let live = Snapshot {
            config: LeaderConfig {
                leaders: vec![leader("a", "Tab", model::TriggerMode::Tap, vec![])],
            },
            revision: "rev-1".into(),
        };
        let mut activation = live.opening(&["a".into()]).unwrap();
        activation.capture = Some(3);
        let mut opened = Opened {
            activation,
            keys: Vec::new(),
        };
        let first = opened.record(3, &"p", true);
        opened.record(3, &"click", false);
        opened.record(2, &"old", true);
        let second = opened.record(3, &"s", true);
        assert_eq!(second, json!({ "capture": 3, "seq": 2, "input": "s" }));
        assert_eq!(opened.keys, [first, second]);
    }

    #[test]
    fn a_snippets_cut_opens_its_selector_instead_of_running() {
        let cut: MenuItem =
            serde_json::from_value(json!({ "type": "snippets", "key": "s", "label": "Snippets" }))
                .unwrap();
        let live = Snapshot {
            config: LeaderConfig {
                leaders: vec![leader("a", "", model::TriggerMode::Hyper, vec![cut])],
            },
            revision: "rev-1".into(),
        };
        let path = ["a".to_owned(), "s".to_owned()];
        assert!(live.shortcut_item(&path).is_none());
        assert_eq!(live.opening(&path).unwrap().path, ["s"]);
    }

    #[test]
    fn a_cut_for_one_snippet_runs_from_a_hyper_leader_and_a_workspace_shortcut() {
        let cut: MenuItem = serde_json::from_value(
            json!({ "type": "snippet", "key": "e", "label": "Email", "snippet": "Email" }),
        )
        .unwrap();
        let live = Snapshot {
            config: LeaderConfig {
                leaders: vec![leader(
                    "a",
                    "",
                    model::TriggerMode::Hyper,
                    vec![cut.clone()],
                )],
            },
            revision: "rev-1".into(),
        };
        let path = ["a".to_owned(), "e".to_owned()];
        assert_eq!(live.shortcut_item(&path), Some(cut.clone()));
        assert_eq!(
            live.find_item("a", &path[1..], Some("rev-1")),
            Ok(cut.clone())
        );
        assert!(live.opening(&path).is_none());

        let layer: workspace_layer::WorkspaceLayer = serde_json::from_value(json!({ "items": [
                { "type": "snippet", "key": "e", "label": "Email", "snippet": "Email" },
                { "type": "submenu", "key": "t", "label": "Text", "items": [
                    { "type": "snippet", "key": "e", "label": "Email", "snippet": "Email" }
                ] }
            ] }))
        .unwrap();
        assert_eq!(layer.validate(), Ok(()));
        let live = Snapshot {
            config: LeaderConfig {
                leaders: vec![layer.leader()],
            },
            revision: "rev-1".into(),
        };
        let path = |keys: &[&str]| -> Vec<String> {
            std::iter::once(workspace_layer::ID)
                .chain(keys.iter().copied())
                .map(str::to_owned)
                .collect()
        };
        assert_eq!(live.shortcut_item(&path(&["e"])), Some(cut.clone()));
        assert!(live.opening(&path(&["t"])).is_some());
        let inside = path(&["t", "e"]);
        assert_eq!(
            live.find_item(workspace_layer::ID, &inside[1..], Some("rev-1")),
            Ok(cut)
        );
    }

    #[test]
    fn a_snippet_hides_a_menu_its_keys_would_wait_for_and_lets_the_others_fade() {
        use input::Session::{Macos, Wayland, Windows, X11};
        let app = tauri::test::mock_builder()
            .manage(LeaderState::default())
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let exit = Exit::starting(app.handle(), 180);
        let hides_at_once = |menu, session, fades_without_keys| {
            exit.before_a_paste(menu, session, fades_without_keys)
                .remaining()
                .is_zero()
        };
        assert!(hides_at_once(CutMenu::Captured(7), X11, false));
        assert!(hides_at_once(CutMenu::Focused, X11, false));
        assert!(hides_at_once(CutMenu::Focused, Windows, false));
        assert!(hides_at_once(CutMenu::Focused, Wayland, false));
        assert!(!hides_at_once(CutMenu::Captured(7), Windows, false));
        assert!(!hides_at_once(CutMenu::Focused, Macos, true));
        assert!(!hides_at_once(CutMenu::Focused, Wayland, true));
        assert!(!exit.remaining().is_zero());
        let hurried = exit.before_a_paste(CutMenu::Focused, X11, false);
        hurried.decide(true);
        assert!(tauri::async_runtime::block_on(exit.replaced(app.handle())));
    }

    #[test]
    fn a_paste_settles_only_where_nothing_tells_it_the_app_has_the_keyboard() {
        use input::Session::{Macos, Wayland, Windows, X11};
        let settle = paste_settle;
        assert_eq!(settle(CutMenu::Focused, Macos, true), Duration::ZERO);
        assert_eq!(settle(CutMenu::Focused, Wayland, true), Duration::ZERO);
        assert_eq!(settle(CutMenu::Captured(7), X11, false), Duration::ZERO);
        for session in [X11, Wayland, Windows] {
            assert_eq!(settle(CutMenu::Focused, session, false), CLOSE_SETTLE);
        }
    }

    #[test]
    fn a_leader_save_conflicts_only_with_leaders_toml_changes() {
        use crate::runtime::config::ConfigStore;
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path()).upgraded();
        let loaded = store
            .save_namespace(
                "leader",
                serde_json::json!({"leaders": []}),
                &store.current_revision().unwrap(),
            )
            .unwrap();
        crate::runtime::settings::save(&store, "textScale", serde_json::json!(120)).unwrap();
        crate::runtime::settings::save(&store, "keyboard", serde_json::json!("iso")).unwrap();
        let on_disk = store.current_revision().unwrap();
        assert_ne!(on_disk, loaded);
        assert!(!super::leaders_changed(&on_disk, &loaded));
        store
            .save_namespace(
                "leader",
                serde_json::to_value(two_leaders().config).unwrap(),
                &on_disk,
            )
            .unwrap();
        assert!(super::leaders_changed(
            &store.current_revision().unwrap(),
            &loaded
        ));
    }

    use super::*;

    fn leader(id: &str, key: &str, mode: model::TriggerMode, items: Vec<MenuItem>) -> Leader {
        Leader {
            id: id.into(),
            name: id.to_uppercase(),
            description: None,
            trigger: model::Trigger {
                key: key.into(),
                mode,
                hold_ms: model::DEFAULT_HOLD_MS,
            },
            help_mode: model::HelpMode::Delayed,
            help_delay_ms: 2000,
            items,
        }
    }

    fn workspace_item(key: &str, profile_id: &str) -> MenuItem {
        MenuItem::Workspace {
            auto_label: None,
            key: key.into(),
            label: "Work".into(),
            profile_id: profile_id.into(),
            mode: model::WorkspaceMode::Restore,
        }
    }

    fn two_leaders() -> Snapshot {
        Snapshot {
            config: LeaderConfig {
                leaders: vec![
                    leader(
                        "main",
                        "Control+Alt+Space",
                        model::TriggerMode::Shortcut,
                        vec![MenuItem::Submenu {
                            auto_label: None,
                            key: "p".into(),
                            label: "Profiles".into(),
                            items: vec![workspace_item("w", "work")],
                        }],
                    ),
                    leader(
                        "apps",
                        "",
                        model::TriggerMode::Tap,
                        vec![workspace_item("h", "home")],
                    ),
                ],
            },
            revision: "rev-1".into(),
        }
    }

    #[test]
    fn opening_the_first_leader_says_why_when_it_cannot() {
        let (_, path) = first_menu(Ok(two_leaders())).unwrap();
        assert_eq!(path, ["main"]);
        let mut empty = two_leaders();
        empty.config.leaders.clear();
        assert_eq!(
            first_menu(Ok(empty)).err().as_deref(),
            Some("You have no leaders yet. Add one on the Leader Cuts page.")
        );
        assert_eq!(
            first_menu(Err("settings.toml is damaged.".into()))
                .err()
                .as_deref(),
            Some("settings.toml is damaged.")
        );
    }

    #[test]
    fn hyper_chords_run_leaves_directly_but_open_submenus() {
        let mut live = two_leaders();
        live.config.leaders[0].trigger.mode = model::TriggerMode::Hyper;
        live.config.leaders[0]
            .items
            .push(workspace_item("w", "work"));
        assert!(live.shortcut_item(&["main".into(), "w".into()]).is_some());
        assert!(live.opening(&["main".into(), "w".into()]).is_none());
        assert!(live.shortcut_item(&["main".into(), "p".into()]).is_none());
        assert!(live.opening(&["main".into(), "p".into()]).is_some());
        assert!(live.shortcut_item(&["main".into()]).is_none());
        assert!(live.shortcut_item(&["apps".into(), "h".into()]).is_none());
        assert!(live.shortcut_item(&["gone".into(), "w".into()]).is_none());
        assert!(live.shortcut_item(&[]).is_none());
    }

    #[test]
    fn a_list_of_snippets_is_a_menu_without_cuts_of_its_own() {
        let mut live = two_leaders();
        live.config.leaders[0].trigger.mode = model::TriggerMode::Hold;
        live.config.leaders[0].trigger.key = "MetaRight".into();
        live.config.leaders[0].items.push(MenuItem::Snippets {
            key: "s".into(),
            auto_label: None,
            label: "Find a snippet".into(),
        });
        let menus = live.chords(&live.config.bindings(true));
        assert!(menus[&vec!["main".to_owned()]].contains("s"));
        assert!(menus[&vec!["main".to_owned(), "s".to_owned()]].is_empty());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn native_chords_include_each_submenu_on_the_way_to_an_action() {
        let mut live = two_leaders();
        live.config.leaders[0].trigger.mode = model::TriggerMode::Hold;
        live.config.leaders[0].trigger.key = "MetaRight".into();
        let menus = live.chords(&live.config.bindings(true));
        let root = vec!["main".to_owned()];
        let submenu = vec!["main".to_owned(), "p".to_owned()];
        let leaf = vec!["main".to_owned(), "p".to_owned(), "w".to_owned()];
        assert_eq!(menus[&root], ["p".to_owned()].into());
        assert_eq!(menus[&submenu], ["w".to_owned()].into());
        assert!(!menus.contains_key(&leaf));
        assert!(live.opening(&submenu).is_some());
        assert_eq!(
            live.find_item(&leaf[0], &leaf[1..], None),
            Ok(workspace_item("w", "work"))
        );
    }

    #[test]
    fn a_binding_path_opens_its_leader_and_names_it_in_the_payload() {
        let live = two_leaders();
        let activation = live.opening(&["apps".into()]).unwrap();
        assert_eq!(
            serde_json::to_value(&activation).unwrap(),
            json!({
                "leader": {
                    "id": "apps",
                    "name": "APPS",
                    "trigger": { "key": "", "mode": "tap", "holdMs": 300 },
                    "helpMode": "delayed",
                    "helpDelayMs": 2000,
                    "items": [{
                        "type": "workspace",
                        "key": "h",
                        "label": "Work",
                        "profileId": "home",
                        "mode": "restore",
                    }],
                },
                "revision": "rev-1",
                "path": [],
            })
        );
        let nested = live.opening(&["main".into(), "p".into()]).unwrap();
        assert_eq!(nested.leader.id, "main");
        assert_eq!(nested.path, ["p"]);
        assert!(live.opening(&[]).is_none());
        assert!(live.opening(&["gone".into()]).is_none());
        assert!(live.opening(&["main".into(), "x".into()]).is_none());
    }

    #[test]
    fn a_load_returns_the_migrated_config_with_its_revision() {
        let loaded = Loaded {
            config: LeaderConfig::from_namespace(
                Some(&json!({ "rootShortcut": "Control+Alt+Space" })),
                None,
            )
            .unwrap(),
            revision: "rev-1".into(),
            recovered_from: None,
        };
        assert_eq!(
            serde_json::to_value(&loaded).unwrap(),
            json!({
                "config": { "leaders": [{
                    "id": "leader-1",
                    "name": "Main",
                    "trigger": { "key": "Control+Alt+Space", "mode": "shortcut", "holdMs": 300 },
                    "helpMode": "delayed",
                    "helpDelayMs": 2000,
                    "items": [],
                }] },
                "revision": "rev-1",
                "recoveredFrom": null,
            })
        );
    }

    #[test]
    fn activation_opens_the_first_leader_or_nothing() {
        assert_eq!(two_leaders().first(), Some(vec!["main".to_string()]));
        let empty = Snapshot {
            config: LeaderConfig::default(),
            revision: "rev".into(),
        };
        assert_eq!(empty.first(), None);
    }

    #[test]
    fn runs_resolve_keys_inside_the_named_leader() {
        let live = two_leaders();
        let keys = |k: &[&str]| k.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            live.find_item("main", &keys(&["p", "w"]), Some("rev-1")),
            Ok(workspace_item("w", "work"))
        );
        assert_eq!(
            live.find_item("apps", &keys(&["h"]), None),
            Ok(workspace_item("h", "home"))
        );
        assert_eq!(
            live.find_item("apps", &keys(&["p", "w"]), None)
                .unwrap_err(),
            "That key does not lead to an action."
        );
        assert_eq!(
            live.find_item("main", &keys(&["p"]), None).unwrap_err(),
            "That key does not lead to an action."
        );
        assert_eq!(
            live.find_item("gone", &keys(&["h"]), None).unwrap_err(),
            "That leader changed. Open it again."
        );
        assert!(
            live.find_item("main", &keys(&["p", "w"]), Some("rev-0"))
                .unwrap_err()
                .contains("Reopen it")
        );
    }

    #[test]
    fn an_open_menu_still_runs_after_nimble_saves_a_new_display() {
        let home = tempfile::tempdir().unwrap();
        let runtime = RuntimeState::open_in(
            home.path().join("config"),
            home.path().join("data"),
            home.path().join("workspaces"),
            &home.path().join("nimble"),
        );
        let store = runtime.store();
        let live = || Snapshot {
            revision: store.current_revision().unwrap(),
            ..two_leaders()
        };
        let opened = live().revision;
        let run = || live().find_item("apps", &["h".into()], Some(&opened));

        runtime.note_displays(&json!([{"id": "H1", "name": "HISENSE"}]));
        assert_ne!(live().revision, opened);
        assert_eq!(run(), Ok(workspace_item("h", "home")));

        store
            .save_namespace("leader", json!({"leaders": []}), &live().revision)
            .unwrap();
        assert!(run().unwrap_err().contains("Reopen it"));
    }

    #[test]
    fn trying_a_leader_needs_it_saved() {
        let live = two_leaders();
        assert_eq!(live.try_path("apps"), Ok(vec!["apps".to_string()]));
        assert_eq!(
            live.try_path("draft").unwrap_err(),
            "Save this leader before trying it."
        );
    }

    #[test]
    fn triggers_only_see_committed_activation_bindings() {
        let state = LeaderState::default();
        let snapshot = |revision: &str| Snapshot {
            config: LeaderConfig::default(),
            revision: revision.to_string(),
        };
        lock(&state.bindings).live = Some(snapshot("old"));
        let current = || {
            state.with_committed_bindings(|bindings| Some(bindings.live.as_ref()?.revision.clone()))
        };
        assert_eq!(current(), Ok(Some("old".into())));
        {
            let _update = lock(&state.update);
            assert_eq!(current(), Err(Updating));
            lock(&state.bindings).live = Some(snapshot("saved"));
            assert_eq!(current(), Err(Updating));
        }
        assert_eq!(current(), Ok(Some("saved".into())));
    }

    #[test]
    fn a_leader_pressed_during_an_update_opens_after_it() {
        let app = tauri::test::mock_builder()
            .manage(LeaderState::default())
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let state = app.state::<LeaderState>();
        let (send, opened) = std::sync::mpsc::channel();
        let update = lock(&state.update);
        let now = committed(
            app.handle(),
            |_, _| Some(()),
            move |_| send.send(()).unwrap(),
        );
        assert_eq!(now, None);
        assert!(opened.recv_timeout(Duration::from_millis(50)).is_err());
        drop(update);
        assert_eq!(opened.recv_timeout(Duration::from_secs(5)), Ok(()));
    }

    #[test]
    fn requests_parse_from_the_page() {
        let request: LeaderRequest = serde_json::from_value(json!({
            "kind": "run",
            "leaderId": "leader-2",
            "keys": ["o", "b"],
            "revision": "rev-1"
        }))
        .unwrap();
        assert!(
            matches!(request, LeaderRequest::Run { leader_id, keys, revision, .. } if leader_id == "leader-2" && keys == ["o", "b"] && revision.as_deref() == Some("rev-1"))
        );
        let unrevised: LeaderRequest =
            serde_json::from_value(json!({ "kind": "run", "leaderId": "a", "keys": [] })).unwrap();
        assert!(matches!(
            &unrevised,
            LeaderRequest::Run { revision: None, .. }
        ));
        assert!(
            serde_json::from_value::<LeaderRequest>(json!({ "kind": "run", "keys": ["o"] }))
                .is_err()
        );
        let open: LeaderRequest =
            serde_json::from_value(json!({ "kind": "open", "leaderId": "leader-1" })).unwrap();
        assert!(matches!(open, LeaderRequest::Open { leader_id } if leader_id == "leader-1"));
        assert!(matches!(unrevised, LeaderRequest::Run { leave_ms: 0, .. }));
        let leaving = serde_json::from_value(
            json!({ "kind": "run", "leaderId": "a", "keys": ["o"], "capture": 4, "leaveMs": 180 }),
        )
        .unwrap();
        assert!(matches!(
            leaving,
            LeaderRequest::Run {
                capture: Some(4),
                leave_ms: 180,
                ..
            }
        ));
        assert!(
            serde_json::from_value::<LeaderRequest>(
                json!({ "kind": "run", "leaderId": "a", "keys": ["o"], "leaveMs": -1 })
            )
            .is_err()
        );
        let pressed = serde_json::from_value(
            json!({ "kind": "handOff", "leaderId": "a", "keys": ["o"], "at": 1_700_000_000_123.0 }),
        )
        .unwrap();
        assert!(matches!(pressed, LeaderRequest::HandOff { at, .. } if at == 1_700_000_000_123.0));
        assert!(serde_json::from_value::<LeaderRequest>(json!({ "kind": "open" })).is_err());
        let save: LeaderRequest = serde_json::from_value(json!({
            "kind": "saveConfig",
            "config": { "leaders": [leader("a", "Tab", model::TriggerMode::Hold, vec![])] },
            "basedOn": "rev-1"
        }))
        .unwrap();
        assert!(
            matches!(save, LeaderRequest::SaveConfig { config, based_on } if based_on == "rev-1" && config.leaders[0].id == "a")
        );
        assert!(matches!(
            serde_json::from_value::<LeaderRequest>(json!({ "kind": "load" })),
            Ok(LeaderRequest::Load)
        ));
        let settings: LeaderRequest = serde_json::from_value(json!({
            "kind": "setMenuSettings",
            "settings": { "place": "topRight", "screen": "main", "seeThrough": 40, "roundness": 12, "motion": "calm" }
        }))
        .unwrap();
        assert!(
            matches!(settings, LeaderRequest::SetMenuSettings { settings } if settings.place == menu::Place::TopRight && settings.motion == menu::Motion::Calm)
        );
        for kind in ["status", "dismiss", "reveal", "activate", "menuSettings"] {
            assert!(serde_json::from_value::<LeaderRequest>(json!({ "kind": kind })).is_ok());
        }
        assert!(matches!(
            serde_json::from_value::<LeaderRequest>(json!({ "kind": "validate", "items": [] })),
            Ok(LeaderRequest::Validate { items }) if items.is_empty()
        ));
        let record: LeaderRequest =
            serde_json::from_value(json!({ "kind": "recordTrigger", "enabled": true })).unwrap();
        assert!(matches!(
            record,
            LeaderRequest::RecordTrigger { enabled: true }
        ));
        let hyper_minimal: LeaderRequest =
            serde_json::from_value(json!({ "kind": "setHyper", "enabled": true })).unwrap();
        assert!(matches!(
            hyper_minimal,
            LeaderRequest::SetHyper { config }
                if config.enabled
                    && config.key == hyper::HyperKey::CapsLock
                    && config.quick_press == hyper::QuickPress::None
                    && config.include_shift
                    && !config.secure_input
        ));
        let hyper_full: LeaderRequest = serde_json::from_value(json!({
            "kind": "setHyper",
            "enabled": true,
            "key": "rightOption",
            "quickPress": "escape",
            "includeShift": false,
            "secureInput": true
        }))
        .unwrap();
        assert!(matches!(
            hyper_full,
            LeaderRequest::SetHyper { config }
                if config.enabled
                    && config.key == hyper::HyperKey::RightOption
                    && config.quick_press == hyper::QuickPress::Escape
                    && !config.include_shift
                    && config.secure_input
        ));
        assert!(
            serde_json::from_value::<LeaderRequest>(json!({ "kind": "exec", "cmd": "rm" }))
                .is_err()
        );
    }

    #[test]
    fn only_a_captured_windows_menu_closes_after_its_action_starts() {
        use input::Session::{Macos, Wayland, Windows, X11};
        let closes_first = Close::BeforeAction {
            settle: CLOSE_SETTLE,
        };
        for session in [Macos, Windows, X11, Wayland] {
            assert_eq!(close_order(CutMenu::Closed, session), Close::Nothing);
            assert_eq!(close_order(CutMenu::Focused, session), closes_first);
        }
        assert_eq!(
            close_order(CutMenu::Captured(7), Windows),
            Close::AfterAction(7)
        );
        for session in [Macos, X11, Wayland] {
            assert_eq!(close_order(CutMenu::Captured(7), session), closes_first);
        }
    }

    #[test]
    fn the_page_cannot_keep_a_leaving_menu_up_for_long() {
        assert_eq!(leave_time(0), Duration::ZERO);
        assert_eq!(leave_time(180), Duration::from_millis(180));
        assert_eq!(leave_time(400), LEAVE_LIMIT);
        assert_eq!(leave_time(60_000), LEAVE_LIMIT);
        assert_eq!(leave_time(u64::MAX), LEAVE_LIMIT);
    }

    #[test]
    fn a_menu_shown_while_another_leaves_is_not_the_one_that_left() {
        let app = tauri::test::mock_builder()
            .manage(LeaderState::default())
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let app = app.handle();
        let shows_another = || {
            app.state::<LeaderState>()
                .showings
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        };

        let left = Exit::starting(app, 0);
        assert!(left.shown(app));
        assert!(!tauri::async_runtime::block_on(left.replaced(app)));
        shows_another();
        assert!(!left.shown(app));
        assert!(!tauri::async_runtime::block_on(left.replaced(app)));

        let replaced = Exit::starting(app, 0);
        shows_another();
        assert!(tauri::async_runtime::block_on(replaced.replaced(app)));
        assert!(!replaced.clone().shown(app));

        let leaving = Exit::starting(app, 60);
        let started = Instant::now();
        assert!(!tauri::async_runtime::block_on(leaving.replaced(app)));
        assert!(started.elapsed() >= Duration::from_millis(60));
        assert_eq!(leaving.remaining(), Duration::ZERO);

        let claimed = Exit::starting(app, 60_000);
        assert!(!claimed.decide(false));
        shows_another();
        assert!(!tauri::async_runtime::block_on(claimed.replaced(app)));

        let closing = Exit::starting(app, 60);
        let started = Instant::now();
        tauri::async_runtime::block_on(closing.left(app));
        assert!(started.elapsed() >= Duration::from_millis(60));
        let started = Instant::now();
        tauri::async_runtime::block_on(closing.left(app));
        assert!(started.elapsed() < Duration::from_millis(60));
    }

    #[test]
    fn a_menu_gives_the_keyboard_back_before_it_has_faded() {
        let app = tauri::test::mock_builder()
            .manage(LeaderState::default())
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let app = app.handle();
        let state = app.state::<LeaderState>();
        let show = || {
            state.native.menu(true);
            state
                .showings
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        };

        show();
        let held = Exit::starting(app, 400);
        assert!(held.release(app, false).is_none());
        assert!(!held.released());
        assert!(state.native.menu_is_open());

        let exit = Exit::starting(app, 400);
        assert!(exit.release(app, true).is_some());
        assert!(exit.released());
        assert!(!exit.remaining().is_zero());
        assert!(!state.native.menu_is_open());

        state.native.menu(true);
        on_blur(app);
        assert!(state.native.menu_is_open());

        show();
        assert!(!exit.shown(app));
        on_blur(app);
        assert!(!state.native.menu_is_open());
    }

    #[test]
    fn a_cut_does_not_wait_for_the_next_menu_to_close() {
        let app = tauri::test::mock_builder()
            .manage(LeaderState::default())
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        tauri::WebviewWindowBuilder::new(&app, OVERLAY, Default::default())
            .build()
            .unwrap();
        let app = app.handle();
        let exit = Exit::starting(app, 0);
        let started = Instant::now();
        wait_for_close(app, &exit, Duration::ZERO);
        assert!(started.elapsed() >= CLOSE_LIMIT);

        app.state::<LeaderState>()
            .showings
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let started = Instant::now();
        wait_for_close(app, &exit, Duration::ZERO);
        assert!(started.elapsed() < CLOSE_LIMIT);
    }

    #[test]
    fn an_error_waits_for_the_open_menu_to_close() {
        let app = tauri::test::mock_builder()
            .manage(LeaderState::default())
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let app = app.handle();
        let state = app.state::<LeaderState>();
        assert!(!waits_for_menu(&state, "early"));
        state.native.menu(true);
        assert!(waits_for_menu(&state, "first"));
        assert!(waits_for_menu(&state, "The command exited with code 1."));
        assert_eq!(
            lock(&state.waiting_report).as_deref(),
            Some("The command exited with code 1.")
        );
        dismiss_now(app);
        assert_eq!(*lock(&state.waiting_report), None);
        assert!(!waits_for_menu(&state, "late"));

        state.native.menu(true);
        *lock(&state.reported) = Some(Instant::now());
        assert!(!waits_for_menu(
            &state,
            "a newer error replaces the one shown"
        ));
    }

    #[test]
    fn a_command_hides_its_fading_menu_at_once_but_not_the_next_menu() {
        let app = tauri::test::mock_builder()
            .manage(LeaderState::default())
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let app = app.handle();
        let state = app.state::<LeaderState>();
        let hides = |exit: &Exit| {
            *lock(&state.waiting_report) = Some("shown once the menu hides".into());
            tauri::async_runtime::block_on(exit.hide_now(app));
            lock(&state.waiting_report).is_none()
        };
        let exit = Exit::starting(app, 400);
        assert!(hides(&exit));
        assert!(!exit.remaining().is_zero());

        state
            .showings
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        assert!(!hides(&exit));
    }

    #[test]
    fn a_cut_runs_as_soon_as_the_keyboard_is_back_while_the_menu_fades() {
        let app = tauri::test::mock_builder()
            .manage(LeaderState::default())
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        tauri::WebviewWindowBuilder::new(&app, OVERLAY, Default::default())
            .build()
            .unwrap();
        let app = app.handle();
        app.state::<LeaderState>()
            .showings
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let exit = Exit::starting(app, 400);
        assert!(tauri::async_runtime::block_on(exit.hand_back(app, true)));
        wait_for_close(app, &exit, Duration::ZERO);
        assert!(!exit.remaining().is_zero());
        assert!(exit.shown(app));

        let slow = Exit::starting(app, 400);
        assert!(!tauri::async_runtime::block_on(slow.hand_back(app, false)));
        assert!(!slow.released());
    }

    #[test]
    fn command_failures_bound_output_and_report_exit_causes() {
        assert_eq!(command_failure(&RunOutcome::HandedOff), None);
        assert_eq!(
            command_failure(&RunOutcome::Exited {
                code: Some(0),
                stdout: "ok".into(),
                stderr: String::new(),
                truncated: false,
            }),
            None
        );
        assert_eq!(
            command_failure(&RunOutcome::TimedOut {
                output: String::new()
            })
            .as_deref(),
            Some("The command timed out.")
        );
        assert_eq!(
            command_failure(&RunOutcome::TimedOut {
                output: "waiting for the server\n".into()
            })
            .as_deref(),
            Some("The command timed out.\nwaiting for the server")
        );
        assert_eq!(
            command_failure(&RunOutcome::Exited {
                code: Some(2),
                stdout: "stdout detail".into(),
                stderr: "   ".into(),
                truncated: false,
            })
            .as_deref(),
            Some("The command exited with code 2.\nstdout detail")
        );
        assert_eq!(
            command_failure(&RunOutcome::Exited {
                code: None,
                stdout: String::new(),
                stderr: String::new(),
                truncated: true,
            })
            .as_deref(),
            Some("The command was stopped. (Output shortened.)")
        );
        let huge = "x".repeat(800);
        let message = command_failure(&RunOutcome::Exited {
            code: Some(1),
            stdout: String::new(),
            stderr: huge,
            truncated: false,
        })
        .unwrap();
        assert!(message.starts_with("The command exited with code 1.\n"));
        assert!(message.ends_with(" (Output shortened.)"));
        assert_eq!(
            message.split_once('\n').unwrap().1,
            format!("{} (Output shortened.)", "x".repeat(600))
        );
    }

    #[test]
    fn imported_commands_run_and_editing_conflicts_are_refused() {
        use crate::runtime::action::{Action, CommandMode, CommandSpec, PlatformTargets, Target};
        use crate::runtime::config::{ConfigError, ConfigStore};
        use crate::runtime::executor::{self, Launcher};

        struct NoopLauncher;
        impl Launcher for NoopLauncher {
            fn spawn_detached(&self, _program: &str, _args: &[String]) -> Result<(), String> {
                Ok(())
            }
        }
        let raycast = Action {
            id: "rc".into(),
            label: "Raycast".into(),
            targets: PlatformTargets {
                macos: Target::Url {
                    url: "raycast://extensions/a/b?arguments=%7B%7D".into(),
                },
                windows: Target::Url {
                    url: "raycast://extensions/a/b?arguments=%7B%7D".into(),
                },
                linux: Target::Url {
                    url: "raycast://extensions/a/b?arguments=%7B%7D".into(),
                },
            },
        };
        assert_eq!(
            executor::run(&raycast, Platform::current(), &NoopLauncher),
            Ok(RunOutcome::HandedOff)
        );

        let dir = tempfile::tempdir().unwrap();
        let export_dir = tempfile::tempdir().unwrap();
        let export_file = export_dir.path().join("export.json");

        let store = ConfigStore::new(dir.path().to_path_buf()).upgraded();
        let first = store.load().unwrap();
        let command = CommandSpec {
            mode: CommandMode::Shell {
                script: "printf '1234567890' >&2; exit 4".into(),
            },
            cwd: None,
            env: vec![],
            timeout_ms: 5000,
            max_output_bytes: 5,
        };
        let config = LeaderConfig {
            leaders: vec![leader(
                "ops-leader",
                "Tab",
                model::TriggerMode::Hold,
                vec![MenuItem::Submenu {
                    auto_label: None,
                    key: "o".into(),
                    label: "Ops".into(),
                    items: vec![MenuItem::Action {
                        auto_label: None,
                        opens_on: None,
                        key: "r".into(),
                        action: Box::new(Action {
                            id: "run-op".into(),
                            label: "Run op".into(),
                            targets: PlatformTargets {
                                macos: Target::Command {
                                    command: command.clone(),
                                },
                                windows: Target::Command {
                                    command: command.clone(),
                                },
                                linux: Target::Command {
                                    command: command.clone(),
                                },
                            },
                        }),
                    }],
                }],
            )],
        };

        let saved_rev = store
            .save_namespace(
                "leader",
                serde_json::to_value(&config).unwrap(),
                &first.revision,
            )
            .unwrap();
        assert!(matches!(
            store.save_namespace(
                "leader",
                serde_json::to_value(&config).unwrap(),
                &first.revision
            ),
            Err(ConfigError::Conflict { .. })
        ));

        store.export(&export_file).unwrap();
        let target_dir = tempfile::tempdir().unwrap();
        let imported_store = ConfigStore::new(target_dir.path().to_path_buf()).upgraded();
        let initial_rev = imported_store.load().unwrap().revision;
        imported_store.import(&export_file, &initial_rev).unwrap();
        let imported = imported_store.load().unwrap();
        assert_eq!(
            runtime::config::revision_part(&imported.revision, "leaders"),
            runtime::config::revision_part(&saved_rev, "leaders")
        );
        assert_ne!(imported.revision, initial_rev);
        let parsed = read_config(imported.document.namespaces.get("leader")).unwrap();
        let ops = parsed.leader("ops-leader").unwrap();
        let action = model::find_action(&ops.items, &["o".into(), "r".into()]).unwrap();

        assert_eq!(action.targets.linux, Target::Command { command });
        assert!(executor::preflight(action, Platform::current()).is_ok());

        #[cfg(unix)]
        {
            let outcome = executor::run(action, Platform::Linux, &NoopLauncher).unwrap();
            let summary = command_failure(&outcome).unwrap();
            assert!(summary.contains("exited with code 4"));
            assert!(summary.contains("12345"));
            assert!(summary.contains("(Output shortened.)"));
        }
    }

    #[test]
    fn a_trigger_reaches_a_stored_workspace_item_after_export_and_import() {
        use crate::runtime::config::ConfigStore;

        let config = two_leaders().config;
        assert!(config.validate().is_ok());

        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path().to_path_buf()).upgraded();
        let first = store.load().unwrap();
        store
            .save_namespace(
                "leader",
                serde_json::to_value(&config).unwrap(),
                &first.revision,
            )
            .unwrap();
        let export = dir.path().join("export.json");
        store.export(&export).unwrap();
        let other = tempfile::tempdir().unwrap();
        let imported = ConfigStore::new(other.path().to_path_buf()).upgraded();
        let base = imported.load().unwrap().revision;
        imported.import(&export, &base).unwrap();
        let parsed =
            read_config(imported.load().unwrap().document.namespaces.get("leader")).unwrap();

        assert_eq!(parsed, config);
        let bindings = parsed.bindings(true);
        assert_eq!(bindings.len(), 1);
        let live = Snapshot {
            config: parsed,
            revision: "rev".into(),
        };
        let opened = live.opening(&bindings[0].path).unwrap();
        assert_eq!(opened.leader.id, "main");
        assert!(opened.path.is_empty());
        let keys = ["p".to_string(), "w".to_string()];
        assert!(matches!(
            model::find_leaf(&opened.leader.items, &keys),
            Some(MenuItem::Workspace { profile_id, mode: model::WorkspaceMode::Restore, .. })
                if profile_id == "work"
        ));
        assert!(model::find_action(&opened.leader.items, &keys).is_none());
    }

    #[test]
    fn a_report_ignores_focus_loss_only_briefly_and_menus_never_do() {
        let now = Instant::now();
        assert!(!within_grace(None, now));
        assert!(within_grace(Some(now), now));
        assert!(within_grace(
            Some(now),
            now + REPORT_GRACE - Duration::from_millis(1)
        ));
        assert!(!within_grace(Some(now), now + REPORT_GRACE));
        assert!(within_grace(Some(now + Duration::from_millis(5)), now));
    }

    #[test]
    fn a_report_left_without_focus_closes_and_never_refocuses() {
        assert!(closes_after_grace(true, false));
        assert!(!closes_after_grace(true, true));
        assert!(!closes_after_grace(false, false));
        assert!(!closes_after_grace(false, true));
    }

    #[test]
    fn focus_waits_until_the_overlay_is_shown() {
        let checks = std::cell::Cell::new(0);
        let shown = wait_for(
            || {
                checks.set(checks.get() + 1);
                checks.get() >= 3
            },
            Duration::from_secs(2),
            Duration::from_millis(1),
        );
        assert!(shown);
        assert_eq!(checks.get(), 3);
        assert!(!wait_for(
            || false,
            Duration::from_millis(20),
            Duration::from_millis(5)
        ));
    }

    #[test]
    fn saving_and_recording_keep_leaders_beside_a_shortcut_another_app_took() {
        if input::session() == input::Session::Wayland {
            return;
        }
        let home = tempfile::tempdir().unwrap();
        let folder = |name: &str| home.path().join(name);
        let app = tauri::test::mock_builder()
            .manage(LeaderState::default())
            .manage(RuntimeState::open_in(
                folder("config"),
                folder("data"),
                folder("workspaces"),
                &folder("nimble"),
            ))
            .manage(shortcut::FakeKeys::default())
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let app = app.handle();
        let keys = app.state::<shortcut::FakeKeys>();
        let save = |chords: &[&str]| {
            let config = LeaderConfig {
                leaders: chords
                    .iter()
                    .zip(["a", "b", "c"])
                    .map(|(key, id)| leader(id, key, model::TriggerMode::Shortcut, vec![]))
                    .collect(),
            };
            let revision = app
                .state::<RuntimeState>()
                .store()
                .current_revision()
                .unwrap();
            save_config(app, config, &revision)
        };
        let (taken, free) = ("Control+Alt+KeyA", "Control+Alt+KeyB");
        save(&[taken, free]).unwrap();
        assert!(keys.holds(taken) && keys.holds(free));
        assert!(status(app).refused.is_empty());

        record(app, true).unwrap();
        assert!(!keys.holds(taken) && !keys.holds(free));
        keys.take(taken);
        record(app, false).unwrap();

        let shown = status(app);
        assert_eq!(shown.refused, ["a"]);
        assert!(shown.error.is_some());
        assert!(keys.holds(free));

        save(&[taken, free, "Control+Alt+KeyC"]).unwrap();
        assert_eq!(status(app).refused, ["a"]);
        assert!(keys.holds(free) && keys.holds("Control+Alt+KeyC"));

        keys.take("Control+Alt+KeyD");
        assert!(save(&[taken, free, "Control+Alt+KeyD"]).is_err());
        assert_eq!(status(app).refused, ["a"]);
        assert!(keys.holds(free) && keys.holds("Control+Alt+KeyC"));

        keys.free(taken);
        assert!(save(&[taken, free, "Control+Alt+KeyD"]).is_err());
        assert!(status(app).refused.is_empty());
        assert_eq!(status(app).error, None);
        assert!(keys.holds(taken) && keys.holds(free));

        save(&["Control+Alt+KeyE", free]).unwrap();
        assert!(status(app).refused.is_empty());
        assert_eq!(status(app).error, None);
        assert!(keys.holds("Control+Alt+KeyE") && !keys.holds("Control+Alt+KeyC"));
    }

    #[test]
    fn a_cut_moved_to_another_key_takes_its_comments_along() {
        let text = r#"version = 2

[leaders.main]
name = "Main"

[leaders.main.trigger]
key = "F7"
mode = "tap"

[leaders.main.keys]
# Every day
t = { url = "https://example.com", label = "Example" } # home
w = { snippets = true } # words
# Deep
"g h" = { url = "https://example.org", label = "Other" } # far

[leaders.main.menus]
g = "Go" # out
"#;
        let moved = |change: &dyn Fn(&mut Vec<MenuItem>)| {
            let home = tempfile::tempdir().unwrap();
            let file = home.path().join("settings.toml");
            std::fs::write(&file, text).unwrap();
            let store = runtime::config::ConfigStore::new(home.path());
            let mut config = saved_config(&store);
            change(&mut config.leaders[0].items);
            let edited = serde_json::to_value(&config).unwrap();
            store
                .update_namespace("leader", &store.current_revision().unwrap(), |raw| {
                    Ok(keep_unread(raw, edited))
                })
                .unwrap();
            assert_eq!(saved_config(&store), config);
            std::fs::read_to_string(&file).unwrap()
        };
        fn rekey(item: &mut MenuItem, to: &str) {
            match item {
                MenuItem::Action { key, .. }
                | MenuItem::Snippets { key, .. }
                | MenuItem::Submenu { key, .. } => *key = to.into(),
                _ => unreachable!(),
            }
        }
        assert_eq!(
            moved(&|items| rekey(&mut items[0], "x")),
            text.replace(
                "t = { url = \"https://example.com\", label = \"Example\" }",
                "x = { url = \"https://example.com\", label = \"Example\", id = \"main:t\" }"
            )
        );
        let swapped = moved(&|items| {
            rekey(&mut items[0], "w");
            rekey(&mut items[1], "t");
        });
        assert!(
            swapped.contains("# Every day\nw = ")
                && swapped.contains("t = { snippets = true } # words"),
            "{swapped}"
        );
        let menu = moved(&|items| rekey(&mut items[2], "k"));
        assert!(
            menu.contains("# Deep\n\"k h\" = ")
                && menu.contains("} # far")
                && menu.contains("k = \"Go\" # out"),
            "{menu}"
        );
        let relabelled = moved(&|items| {
            rekey(&mut items[0], "x");
            let MenuItem::Action { action, .. } = &mut items[0] else {
                unreachable!();
            };
            action.label = "Home page".into();
        });
        assert!(
            relabelled.contains("# Every day\nx = ") && relabelled.contains("} # home"),
            "{relabelled}"
        );
    }

    #[test]
    fn renaming_a_leader_changes_only_its_name_in_the_file() {
        let home = tempfile::tempdir().unwrap();
        let file = home.path().join("settings.toml");
        let text = r#"version = 2

[leaders.main]
name = "Main"
note = "mine"

[leaders.main.trigger]
key = "F7"
mode = "tap"
note = "left"

[leaders.main.keys]
t = { url = "https://example.com", label = "Example", note = "kept" }
"g h" = { url = "https://example.org", label = "Other" }

[leaders.main.menus]
g = "Go"
"#;
        std::fs::write(&file, text).unwrap();
        let store = runtime::config::ConfigStore::new(home.path());
        let save = |change: &dyn Fn(&mut LeaderConfig)| {
            let mut config = saved_config(&store);
            change(&mut config);
            let edited = serde_json::to_value(config).unwrap();
            store
                .update_namespace("leader", &store.current_revision().unwrap(), |raw| {
                    Ok(keep_unread(raw, edited))
                })
                .unwrap();
            std::fs::read_to_string(&file).unwrap()
        };
        let renamed = text.replace("\"Main\"", "\"Everything\"");
        assert_eq!(
            save(&|config| config.leaders[0].name = "Everything".into()),
            renamed
        );
        let relabelled = save(&|config| {
            let MenuItem::Action { action, .. } = &mut config.leaders[0].items[0] else {
                panic!("the first cut opens a URL");
            };
            action.label = "Home page".into();
        });
        assert!(
            relabelled.contains("Home page") && relabelled.contains(r#"note = "kept""#),
            "{relabelled}"
        );
        assert!(!save(&|config| config.leaders.clear()).contains("leaders"));
    }

    #[test]
    fn saving_leaders_keeps_what_nimble_cannot_read_in_the_file() {
        if input::session() == input::Session::Wayland {
            return;
        }
        let home = tempfile::tempdir().unwrap();
        let folder = |name: &str| home.path().join(name);
        let text = r#"version = 2

[leaders.main]
name = "Main"
note = "mine"

[leaders.main.trigger]
key = "Control+Alt+KeyA"
mode = "shortcut"

[leaders.main.keys]
t = { url = "https://example.com", label = "Example", note = "kept" }
"#;
        std::fs::create_dir_all(folder("nimble")).unwrap();
        let file = folder("nimble").join("settings.toml");
        std::fs::write(&file, text).unwrap();
        let app = tauri::test::mock_builder()
            .manage(LeaderState::default())
            .manage(RuntimeState::open_in(
                folder("config"),
                folder("data"),
                folder("workspaces"),
                &folder("nimble"),
            ))
            .manage(shortcut::FakeKeys::default())
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let store = app.state::<RuntimeState>().store();
        let mut config = saved_config(&store);
        config.leaders[0].name = "Everything".into();
        save_config(app.handle(), config, &store.current_revision().unwrap()).unwrap();
        assert_eq!(
            std::fs::read_to_string(file).unwrap(),
            text.replace("\"Main\"", "\"Everything\"")
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_tap_key_refused_after_startup_warns_only_on_its_leader() {
        let app = tauri::test::mock_builder()
            .manage(LeaderState::default())
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let app = app.handle();
        let config = LeaderConfig {
            leaders: vec![
                leader("a", "F7", model::TriggerMode::Tap, vec![]),
                leader("b", "F8", model::TriggerMode::Hold, vec![]),
            ],
        };
        let triggers = config.bindings(true);
        let live = Snapshot {
            config,
            revision: "leaders=first".into(),
        };
        use_triggers(app, &triggers).unwrap();
        install_config(app, live, &triggers, None, true);
        assert_eq!(status(app).error, None);

        let native = &app.state::<LeaderState>().native;
        native.refuse_in_x11(&[tauri_plugin_global_shortcut::Code::F8]);
        assert_eq!(status(app).refused, ["b"]);
        assert!(status(app).error.unwrap().contains("F8"));

        native.refuse_in_x11(&[]);
        assert!(status(app).refused.is_empty());
        assert_eq!(status(app).error, None);
    }

    #[test]
    fn a_refused_shortcut_comes_back_once_free_unless_a_workspace_command_wants_it() {
        if input::session() == input::Session::Wayland {
            return;
        }
        let home = tempfile::tempdir().unwrap();
        let folder = |name: &str| home.path().join(name);
        let app = tauri::test::mock_builder()
            .manage(LeaderState::default())
            .manage(RuntimeState::open_in(
                folder("config"),
                folder("data"),
                folder("workspaces"),
                &folder("nimble"),
            ))
            .manage(shortcut::FakeKeys::default())
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let app = app.handle();
        let keys = app.state::<shortcut::FakeKeys>();
        let store = app.state::<RuntimeState>().store();
        let [free, wanted, working] = ["Control+Alt+KeyA", "Control+Alt+KeyB", "Control+Alt+KeyC"];
        let config = LeaderConfig {
            leaders: [("a", free), ("b", wanted), ("c", working)]
                .map(|(id, key)| leader(id, key, model::TriggerMode::Shortcut, vec![]))
                .to_vec(),
        };
        save_config(app, config, &store.current_revision().unwrap()).unwrap();
        let save_workspace_keys = |direct: Value| {
            let settings = json!({ "shortcuts": { "direct": direct } });
            store
                .save_namespace("tiling", settings, &store.current_revision().unwrap())
                .unwrap();
        };
        save_workspace_keys(json!({ wanted: "focus left" }));

        record(app, true).unwrap();
        keys.take(free);
        keys.take(wanted);
        record(app, false).unwrap();
        retry_refused(app);
        assert_eq!(status(app).refused, ["a", "b"]);

        keys.free(free);
        keys.free(wanted);
        record(app, true).unwrap();
        retry_refused(app);
        assert!(!keys.holds(free));
        keys.take(free);
        keys.take(wanted);
        record(app, false).unwrap();

        keys.free(free);
        keys.free(wanted);
        retry_refused(app);
        assert!(keys.holds(free) && !keys.holds(wanted) && keys.holds(working));
        assert_eq!(status(app).refused, ["b"]);
        assert!(status(app).error.is_some());

        save_workspace_keys(json!({}));
        retry_refused(app);
        assert!(keys.holds(free) && keys.holds(wanted) && keys.holds(working));
        assert!(status(app).refused.is_empty());
        assert_eq!(status(app).error, None);
    }

    #[test]
    fn leaders_that_cannot_be_read_are_tried_once_not_over_and_over() {
        let home = tempfile::tempdir().unwrap();
        let folder = |name: &str| home.path().join(name);
        std::fs::create_dir_all(folder("nimble")).unwrap();
        std::fs::write(folder("nimble").join("settings.toml"), "version = 1\n").unwrap();
        std::fs::write(
            folder("nimble").join("leaders.toml"),
            "version = 1\n[leaders.apps]\nname = 3\n",
        )
        .unwrap();
        let app = tauri::test::mock_builder()
            .manage(LeaderState::default())
            .manage(RuntimeState::open_in(
                folder("config"),
                folder("data"),
                folder("workspaces"),
                &folder("nimble"),
            ))
            .manage(shortcut::FakeKeys::default())
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let app = app.handle();
        let (announced, announcements) = std::sync::mpsc::channel();
        app.listen(TRIGGER_STATUS_EVENT, move |_| {
            let _ = announced.send(());
        });
        follow_status(app);

        refresh_saved(app);

        announcements.recv_timeout(Duration::from_secs(10)).unwrap();
        let quiet = Duration::from_millis(500);
        let repeats = std::iter::from_fn(|| announcements.recv_timeout(quiet).ok())
            .take(20)
            .count();
        assert!(status(app).error.is_some());
        assert!(repeats < 4, "announced {repeats} more times");
    }

    #[test]
    fn a_missing_namespace_has_no_leaders() {
        assert_eq!(read_config(None).unwrap(), LeaderConfig::default());
        assert!(read_config(Some(&json!({ "items": 3 }))).is_err());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_waiting_menu_is_dropped_by_changed_leaders_and_recording() {
        let app = tauri::test::mock_builder()
            .manage(LeaderState::default())
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let app = app.handle();
        let state = app.state::<LeaderState>();
        let install = |revision: &str| {
            let live = Snapshot {
                revision: revision.into(),
                ..two_leaders()
            };
            install_config(app, live, &[], None, true);
        };
        let waits_after = |cancel: &dyn Fn()| {
            state.native.menu(true);
            state.native.request_menu();
            cancel();
            assert_eq!(state.native.menu_is_open(), state.native.has_desktop_menu());
            state.native.has_desktop_menu()
        };

        install("leaders=first");
        assert!(waits_after(&|| install("leaders=first")));
        assert!(waits_after(&|| install("leaders=first;settings=changed")));
        assert!(!waits_after(&|| install("leaders=changed")));
        assert!(!waits_after(&|| dismiss_now(app)));
        assert!(!waits_after(&|| {
            state.start_recording();
        }));
    }

    #[test]
    fn live_triggers_guards_invalid_configs_and_preserves_errors() {
        let valid = two_leaders();
        let (triggers, error) = live_triggers(Some(&valid), Some("stale error"), true);
        assert_eq!(triggers.len(), 1);
        assert_eq!(error, None);

        let invalid = Snapshot {
            config: LeaderConfig {
                leaders: vec![
                    leader("a", "Tab", model::TriggerMode::Hold, vec![]),
                    leader("b", "Tab", model::TriggerMode::Tap, vec![]),
                ],
            },
            revision: "r2".into(),
        };
        let (triggers, error) = live_triggers(Some(&invalid), None, true);
        assert!(triggers.is_empty());
        assert_eq!(error.as_deref(), Some("Two leaders use Tab."));

        let (triggers, error) = live_triggers(None, Some("failed to parse leader config"), true);
        assert!(triggers.is_empty());
        assert_eq!(error.as_deref(), Some("failed to parse leader config"));
    }
}
