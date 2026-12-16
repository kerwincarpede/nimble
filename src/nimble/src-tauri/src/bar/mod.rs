pub(crate) mod ai_usage;
#[cfg(any(test, target_os = "windows", target_os = "linux", target_os = "macos"))]
mod appbar;
pub(crate) mod bar_presets;
pub(crate) mod bench;
pub(crate) mod bluetooth;
pub(crate) mod device;
#[cfg(any(test, target_os = "macos"))]
mod edge;
mod front_app;
pub(crate) mod geometry;
pub(crate) mod github;
#[cfg(target_os = "linux")]
mod gnome;
pub(crate) mod island;
#[cfg(target_os = "linux")]
pub(crate) use front_app::{report as report_front_app, wanted as shows_front_app};
#[cfg(target_os = "linux")]
pub(crate) use gnome::changed as gnome_changed;
pub(crate) mod glass;
#[cfg(any(test, target_os = "linux"))]
mod layer_edge;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod layout;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
pub(crate) mod migrate;
pub(crate) mod network;
pub(crate) mod notice;
mod opt_in;
pub(crate) mod overview;
mod palettes;
pub(crate) mod panels;
mod park;
mod placement;
pub(crate) mod preset;
mod registry;
mod screens;
#[cfg(target_os = "linux")]
mod session;
pub(crate) mod settings;
#[cfg(target_os = "macos")]
mod spaces;
pub(crate) mod styles;
pub(crate) mod system;
pub(crate) mod teams;
pub(crate) mod theme;
pub(crate) mod tooltip;
pub(crate) mod window;
#[cfg(target_os = "windows")]
mod windows;
mod wing;
#[cfg(target_os = "linux")]
mod x11;

use serde::Serialize;
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
use tauri::Manager;
use tauri::{AppHandle, WebviewWindow, Window, WindowEvent};

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Display {
    id: String,
    notch_width: f64,
    notch_height: f64,
    notch_offset: f64,
    layout: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    wing_limit: Option<f64>,
    narrow: bool,
    widgets: Vec<settings::WidgetSetting>,
    preset: preset::Preset,
    /// The bar preset this display resolved to.
    bar_preset: String,
    /// Why this display could not show its preset as it is, if so.
    #[serde(skip_serializing_if = "Option::is_none")]
    fallback: Option<String>,
    #[serde(skip)]
    primary: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    window_sides: Option<WindowSides>,
    /// Where the display sits on the desktop, for the page's overview: x, y,
    /// width and height in the system's own points.
    #[serde(skip)]
    area: [f64; 4],
    #[serde(skip)]
    frame: [f64; 4],
    /// Which of its preset's bars this is: 0 for the first, which also
    /// carries the display's Workspace tab.
    #[serde(skip)]
    bar: usize,
    /// How the bar window draws this bar from its preset: its edge, length,
    /// size and zones. `None` keeps the bar's own layout.
    #[serde(skip_serializing_if = "Option::is_none")]
    shape: Option<screens::Shape>,
    /// Which display rule applies here: notched, builtin, external or
    /// ultrawide, for the page.
    #[serde(skip)]
    kind: &'static str,
    /// The bar draws a notch at the top of this display, which has none.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    drawn_notch: bool,
    /// Left out while the % numbers show, as they do until they are hidden.
    #[serde(skip_serializing_if = "std::clone::Clone::clone")]
    show_percentages: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub(crate) struct WindowSides {
    pub left: f64,
    pub right: f64,
}

#[cfg(target_os = "macos")]
static WINDOW_EDGES: std::sync::Mutex<std::collections::BTreeMap<String, (i32, i32)>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

#[cfg(target_os = "macos")]
pub(crate) fn publish_window_edges(
    app: &AppHandle,
    edges: std::collections::BTreeMap<String, (i32, i32)>,
) {
    {
        let mut current = WINDOW_EDGES
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        if *current == edges {
            return;
        }
        *current = edges;
    }
    macos::redraw(app);
}

#[cfg(target_os = "macos")]
fn window_sides(id: &str, x: f64, width: f64) -> Option<WindowSides> {
    let edges = WINDOW_EDGES
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let &(left, right) = edges.get(id)?;
    Some(WindowSides {
        left: (f64::from(left) - x).max(0.0),
        right: (x + width - f64::from(right)).max(0.0),
    })
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn shows_workspaces(widgets: &[settings::WidgetSetting]) -> bool {
    widgets
        .iter()
        .find(|widget| widget.id == "workspaces")
        .is_none_or(|widget| widget.enabled)
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Workspace {
    pub name: String,
    pub display_id: Option<String>,
    pub focused: bool,
    pub showing: bool,
    pub windows: usize,
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
impl Workspace {
    fn belongs_to(&self, id: &str, primary: bool) -> bool {
        self.display_id
            .as_deref()
            .map_or(primary, |display| display == id)
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DisplayWorkspace {
    #[serde(flatten)]
    pub workspace: Workspace,
    pub position: usize,
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn rows_for_display(
    rows: &[Workspace],
    id: &str,
    primary: bool,
) -> Vec<DisplayWorkspace> {
    rows.iter()
        .enumerate()
        .filter(|(_, row)| row.belongs_to(id, primary))
        .map(|(index, row)| DisplayWorkspace {
            workspace: row.clone(),
            position: index + 1,
        })
        .collect()
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DisplayWorkspaces {
    pub managing: bool,
    pub rows: Vec<DisplayWorkspace>,
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Workspaces {
    pub managing: bool,
    pub rows: Vec<Workspace>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Snapshot {
    revision: u64,
    /// The system the bar runs on, so the page can match its conventions.
    platform: crate::runtime::action::Platform,
    display: Display,
    workspaces: DisplayWorkspaces,
    front_app: Option<front_app::FrontApp>,
    panel: Option<panels::OpenPanel>,
    #[serde(skip_serializing_if = "Option::is_none")]
    wing: Option<wing::Presentation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bench: Option<bench::BenchProgress>,
}

#[cfg(target_os = "macos")]
pub(crate) use macos::{
    announce_layout, open_sessions, publish, publish_bench, publish_overview,
    showing_bench_progress,
};

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
pub(crate) use registry::has_visible_panels;

#[cfg(target_os = "windows")]
pub(crate) use windows::{
    announce_layout, open_sessions, publish, publish_bench, publish_overview,
    showing_bench_progress,
};

#[cfg(target_os = "linux")]
pub(crate) use session::{
    announce_layout, open_sessions, publish, publish_bench, publish_overview,
    showing_bench_progress,
};

#[cfg(target_os = "macos")]
pub(crate) fn connected_displays(app: &AppHandle) -> Vec<(String, String, bool)> {
    macos::connected(app)
}

#[cfg(target_os = "windows")]
pub(crate) fn connected_displays(app: &AppHandle) -> Vec<(String, String, bool)> {
    windows::connected(app)
}

#[cfg(target_os = "linux")]
pub(crate) fn connected_displays(app: &AppHandle) -> Vec<(String, String, bool)> {
    session::connected(app)
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
pub(crate) fn connected_displays(_app: &AppHandle) -> Vec<(String, String, bool)> {
    Vec::new()
}

#[cfg(target_os = "macos")]
fn current_desk(app: &AppHandle) -> Option<registry::Desk> {
    macos::desk(app)
}

#[cfg(target_os = "windows")]
fn current_desk(app: &AppHandle) -> Option<registry::Desk> {
    windows::desk(app)
}

#[cfg(target_os = "linux")]
fn current_desk(app: &AppHandle) -> Option<registry::Desk> {
    session::desk(app)
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
fn current_desk(_app: &AppHandle) -> Option<registry::Desk> {
    None
}

pub(crate) fn prepare<R: tauri::Runtime>(app: &AppHandle<R>) {
    registry::prepare(app);
    device::prepare(app);
    network::prepare(app);
    bluetooth::prepare(app);
    teams::prepare(app);
    github::prepare(app);
}

pub(crate) fn start(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    macos::start(app);
    #[cfg(target_os = "windows")]
    windows::start(app);
    #[cfg(target_os = "linux")]
    session::start(app);
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    system::start(app);
    settings::settle_theme_in_background(app);
}

/// Gives back what the bar holds from the system before Nimble exits.
pub(crate) fn shutdown() {
    #[cfg(target_os = "windows")]
    windows::release_all();
}

pub(crate) fn on_window_event(window: &Window, event: &WindowEvent) {
    #[cfg(target_os = "macos")]
    if matches!(event, WindowEvent::Destroyed) {
        glass::forget(window.label());
        macos::on_close(window.app_handle(), window.label());
    }
    #[cfg(target_os = "linux")]
    match event {
        WindowEvent::Destroyed => session::on_close(window.app_handle(), window.label()),
        _ if !window.label().starts_with("bar-") => {}
        WindowEvent::CloseRequested { api, .. } => session::on_close_request(api),
        WindowEvent::Focused(false) => {
            session::on_focus_lost(window.app_handle(), window.label());
        }
        WindowEvent::ScaleFactorChanged { .. } => session::on_scale_change(window.app_handle()),
        _ => {}
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    let _ = (window, event);
}

pub(crate) fn available_area(id: &str, visible: crate::tiling::Rect) -> crate::tiling::Rect {
    #[cfg(target_os = "macos")]
    return window::area_for_windows(visible, macos::reservation(id).as_ref(), window::support());
    #[cfg(target_os = "windows")]
    return window::area_for_windows(
        visible,
        windows::reservation(id).as_ref(),
        window::support(),
    );
    #[cfg(target_os = "linux")]
    return session::reservation(id).map_or(visible, |rest| layout::reserve(visible, &rest));
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    {
        let _ = id;
        visible
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
const FOCUS_EVENT: &str = "bar://focus";

#[cfg(any(target_os = "macos", target_os = "linux"))]
const RESIGNED_EVENT: &str = "bar://resigned";

pub(crate) fn focus(app: &AppHandle, start: Option<&'static str>) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    return macos::focus(app, start);
    #[cfg(target_os = "linux")]
    return session::focus(app, start);
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = (app, start);
        Err(no_keyboard(window::support().shows_bar).into())
    }
}

#[cfg_attr(target_os = "macos", allow(dead_code))]
const NO_KEYBOARD: &str = "The Workspace bar can’t take the keyboard on this system.";

#[cfg_attr(any(target_os = "macos", target_os = "linux"), allow(dead_code))]
fn no_keyboard(shows_bar: bool) -> &'static str {
    if shows_bar {
        NO_KEYBOARD
    } else {
        window::UNSUPPORTED
    }
}

pub(crate) fn release_keyboard() {
    #[cfg(target_os = "macos")]
    macos::release_keyboard();
    #[cfg(target_os = "linux")]
    session::release_keyboard();
}

#[cfg(target_os = "linux")]
pub(crate) use x11::app_behind as x11_app_behind;
#[cfg(target_os = "linux")]
pub(crate) use x11::focus_behind as x11_focus_behind;
#[cfg(target_os = "linux")]
pub(crate) use x11::hold_for_restore as x11_hold_for_restore;

/// Why a bar command found no bar: this window has none, or this system
/// has no bar backend at all.
fn no_bar() -> String {
    if window::support().shows_bar {
        "This window has no Workspace bar.".into()
    } else {
        window::UNSUPPORTED.into()
    }
}

#[tauri::command]
pub(crate) fn bar_release(window: WebviewWindow) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    if macos::snapshot(window.app_handle(), window.label()).is_some() {
        macos::release(window.app_handle(), window.label());
        return Ok(());
    }
    #[cfg(target_os = "linux")]
    if session::release(window.app_handle(), window.label()) {
        return Ok(());
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    let _ = window;
    Err(no_bar())
}

#[tauri::command]
pub(crate) fn bar_focus_pass(window: WebviewWindow, forward: bool) -> Result<bool, String> {
    #[cfg(target_os = "macos")]
    return macos::pass_keyboard(window.app_handle(), window.label(), forward);
    #[cfg(target_os = "linux")]
    return session::pass_keyboard(window.app_handle(), window.label(), forward);
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = (window, forward);
        Ok(false)
    }
}

#[tauri::command]
pub(crate) fn bar_state(window: WebviewWindow) -> Result<Snapshot, String> {
    #[cfg(target_os = "macos")]
    if let Some(snapshot) = macos::snapshot(window.app_handle(), window.label()) {
        return Ok(snapshot);
    }
    #[cfg(target_os = "windows")]
    if let Some(snapshot) = windows::snapshot(window.app_handle(), window.label()) {
        return Ok(snapshot);
    }
    #[cfg(target_os = "linux")]
    if let Some(snapshot) = session::snapshot(window.app_handle(), window.label()) {
        return Ok(snapshot);
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    let _ = window;
    Err(no_bar())
}

#[cfg(all(feature = "desktop-tests", target_os = "windows"))]
pub(crate) fn probe_state(app: &AppHandle) -> serde_json::Value {
    windows::probe_panels(app)
}

#[cfg(all(feature = "desktop-tests", target_os = "windows"))]
pub(crate) fn probe_settings_status(app: &AppHandle) -> serde_json::Value {
    windows::probe_settings_status(app)
}

#[cfg(all(feature = "desktop-tests", target_os = "windows"))]
pub(crate) fn probe_expand(app: &AppHandle, expanded: bool) -> Result<(), String> {
    windows::probe_expand(app, expanded)
}

#[cfg(all(feature = "desktop-tests", target_os = "windows"))]
pub(crate) fn probe_open_panel(app: &AppHandle, id: panels::PanelId) -> Result<(), String> {
    let label = windows::primary_label(app).ok_or("No visible Workspace bar is open.")?;
    windows::open_detail(app, &label, id, false)
}

#[cfg(all(feature = "desktop-tests", target_os = "windows"))]
pub(crate) fn probe_primary_label(app: &AppHandle) -> Option<String> {
    windows::primary_label(app)
}

#[cfg(all(feature = "desktop-tests", target_os = "windows"))]
pub(crate) fn probe_close_panel(app: &AppHandle) -> Result<(), String> {
    let label = windows::primary_label(app).ok_or("No visible Workspace bar is open.")?;
    windows::close_detail_command(app, &label)
}

#[cfg(all(feature = "desktop-tests", target_os = "macos"))]
pub(crate) fn probe_state(app: &AppHandle) -> serde_json::Value {
    macos::probe_panels(app)
}

#[cfg(all(feature = "desktop-tests", target_os = "macos"))]
pub(crate) fn probe_open_panel(app: &AppHandle, id: panels::PanelId) -> Result<(), String> {
    let label = macos::primary_label(app).ok_or("No visible Workspace bar is open.")?;
    macos::open_detail(app, &label, id, false)
}

#[cfg(all(feature = "desktop-tests", target_os = "macos"))]
pub(crate) fn probe_close_panel(app: &AppHandle) -> Result<(), String> {
    let label = macos::primary_label(app).ok_or("No visible Workspace bar is open.")?;
    macos::close_detail_command(app, &label)
}

#[cfg(all(feature = "desktop-tests", target_os = "linux"))]
pub(crate) use session::{probe_close_panel, probe_expand, probe_open_panel, probe_state};

#[tauri::command]
pub(crate) async fn bar_wing_update(
    window: WebviewWindow,
    presentation: u64,
    width: Option<f64>,
) -> Result<(), String> {
    if !window.label().starts_with("bar-") {
        return Err(no_bar());
    }
    #[cfg(target_os = "macos")]
    return macos::wing_update(window.app_handle(), window.label(), presentation, width);
    #[cfg(target_os = "linux")]
    return session::wing_update(window.app_handle(), window.label(), presentation, width);
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = (presentation, width);
        Ok(())
    }
}

#[tauri::command]
pub(crate) async fn bar_close(window: WebviewWindow) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    if macos::snapshot(window.app_handle(), window.label()).is_some() {
        let app = window.app_handle().clone();
        let label = window.label().to_owned();
        return window
            .app_handle()
            .run_on_main_thread(move || macos::close(&app, &label))
            .map_err(|error| error.to_string());
    }
    #[cfg(target_os = "windows")]
    if windows::snapshot(window.app_handle(), window.label()).is_some() {
        let app = window.app_handle().clone();
        let label = window.label().to_owned();
        return tauri::async_runtime::spawn_blocking(move || windows::close(&app, &label))
            .await
            .map_err(|error| error.to_string());
    }
    #[cfg(target_os = "linux")]
    if let Some(closed) = session::close(window.app_handle(), window.label()) {
        return closed;
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    let _ = window;
    Err(no_bar())
}

#[tauri::command]
pub(crate) async fn bar_set_workspace_layout(
    window: WebviewWindow,
    workspace: String,
    layout: Option<crate::tiling::tree::Mode>,
) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    if macos::snapshot(window.app_handle(), window.label()).is_some() {
        return tauri::async_runtime::spawn_blocking(move || {
            crate::manager::set_bar_workspace_layout(&workspace, layout)
        })
        .await
        .map_err(|error| error.to_string())?;
    }
    #[cfg(target_os = "windows")]
    if windows::snapshot(window.app_handle(), window.label()).is_some() {
        return tauri::async_runtime::spawn_blocking(move || {
            crate::manager::set_bar_workspace_layout(&workspace, layout)
        })
        .await
        .map_err(|error| error.to_string())?;
    }
    #[cfg(target_os = "linux")]
    if session::snapshot(window.app_handle(), window.label()).is_some() {
        return tauri::async_runtime::spawn_blocking(move || {
            crate::manager::set_bar_workspace_layout(&workspace, layout)
        })
        .await
        .map_err(|error| error.to_string())?;
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    let _ = (window, workspace, layout);
    Err(no_bar())
}

#[tauri::command]
pub(crate) async fn bar_switch_workspace(
    window: WebviewWindow,
    workspace: String,
) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    if macos::snapshot(window.app_handle(), window.label()).is_some() {
        return tauri::async_runtime::spawn_blocking(move || {
            crate::manager::editor::switch_workspace(&workspace)
        })
        .await
        .map_err(|error| error.to_string())?;
    }
    #[cfg(target_os = "windows")]
    if windows::snapshot(window.app_handle(), window.label()).is_some() {
        return tauri::async_runtime::spawn_blocking(move || {
            crate::manager::editor::switch_workspace(&workspace)
        })
        .await
        .map_err(|error| error.to_string())?;
    }
    #[cfg(target_os = "linux")]
    if session::snapshot(window.app_handle(), window.label()).is_some() {
        return tauri::async_runtime::spawn_blocking(move || {
            crate::manager::editor::switch_workspace(&workspace)
        })
        .await
        .map_err(|error| error.to_string())?;
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    let _ = (window, workspace);
    Err(no_bar())
}

#[tauri::command]
pub(crate) async fn bar_bench_expand(window: WebviewWindow, expanded: bool) -> Result<(), String> {
    if !window.label().starts_with("bar-") {
        return Err(no_bar());
    }
    #[cfg(target_os = "macos")]
    return macos::expand(
        window.app_handle(),
        window.label(),
        macos::Expansion::Bench,
        expanded,
    );
    #[cfg(target_os = "windows")]
    return windows::expand(window.app_handle(), window.label(), true, expanded);
    #[cfg(target_os = "linux")]
    return session::expand(
        window.app_handle(),
        window.label(),
        session::Expansion::Bench,
        expanded,
    );
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    {
        let _ = expanded;
        Ok(())
    }
}

#[tauri::command]
pub(crate) async fn bar_notice_expand(window: WebviewWindow, expanded: bool) -> Result<(), String> {
    if !window.label().starts_with("bar-") {
        return Err(no_bar());
    }
    #[cfg(target_os = "macos")]
    return macos::expand(
        window.app_handle(),
        window.label(),
        macos::Expansion::Notice,
        expanded,
    );
    #[cfg(target_os = "windows")]
    return windows::expand(window.app_handle(), window.label(), false, expanded);
    #[cfg(target_os = "linux")]
    return session::expand(
        window.app_handle(),
        window.label(),
        session::Expansion::Notice,
        expanded,
    );
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    {
        let _ = expanded;
        Ok(())
    }
}

#[tauri::command]
pub(crate) async fn bar_pointer_position(window: WebviewWindow) -> Result<(f64, f64), String> {
    #[cfg(target_os = "macos")]
    if window.label().starts_with("bar-") {
        return macos::pointer_position(window.app_handle(), window.label());
    }
    #[cfg(not(target_os = "macos"))]
    let _ = window;
    Err(no_bar())
}

#[tauri::command]
pub(crate) fn bar_open_workspaces(window: WebviewWindow) -> Result<(), String> {
    open_main_at(&window, "bar://open-workspaces", ())
}

#[tauri::command]
pub(crate) fn bar_open_benches(
    window: WebviewWindow,
    profile_id: Option<String>,
) -> Result<(), String> {
    open_main_at(&window, "bar://open-benches", profile_id)
}

#[tauri::command]
pub(crate) fn bar_open_page(
    window: WebviewWindow,
    configure: Option<String>,
) -> Result<(), String> {
    let configure = configure.filter(|widget| widget == github::WIDGET);
    open_main_at(&window, "bar://open-bar-page", configure)
}

fn open_main_at<P: Serialize + Clone>(
    window: &WebviewWindow,
    event: &str,
    payload: P,
) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    if macos::snapshot(window.app_handle(), window.label()).is_some() {
        use tauri::Emitter;
        let app = window.app_handle();
        crate::background::reopen(app);
        return app
            .emit_to(crate::background::MAIN, event, payload)
            .map_err(|error| error.to_string());
    }
    #[cfg(target_os = "windows")]
    if windows::snapshot(window.app_handle(), window.label()).is_some() {
        use tauri::Emitter;
        let app = window.app_handle();
        crate::background::reopen(app);
        return app
            .emit_to(crate::background::MAIN, event, payload)
            .map_err(|error| error.to_string());
    }
    #[cfg(target_os = "linux")]
    if session::snapshot(window.app_handle(), window.label()).is_some() {
        use tauri::Emitter;
        let app = window.app_handle();
        crate::background::reopen(app);
        return app
            .emit_to(crate::background::MAIN, event, payload)
            .map_err(|error| error.to_string());
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    let _ = (window, event, payload);
    Err(no_bar())
}

#[doc(hidden)]
pub(crate) fn preset_resolution_to_measure(count: usize) -> impl Fn() -> usize {
    use bar_presets::DisplayKind;
    let folder = std::env::temp_dir().join("nimble-preset-bench");
    let _ = std::fs::create_dir_all(bar_presets::folder(&folder));
    for n in 0..8 {
        let _ = std::fs::write(
            bar_presets::folder(&folder).join(format!("custom-{n}.toml")),
            "type = \"bar\"\n[[bars]]\nedge = \"outer\"\n",
        );
    }
    let catalogue = bar_presets::load(&folder);
    let mut bar: settings::BarSettings = serde_json::from_value(serde_json::json!({
        "theme": { "id": "ember" },
        "rules": { "external": "custom-0", "ultrawide": "monolith:bottom" }
    }))
    .expect("bar settings");
    let kinds = [
        (DisplayKind::NotchedBuiltIn, (1512.0, 982.0)),
        (DisplayKind::External, (2560.0, 1440.0)),
        (DisplayKind::External, (3440.0, 1440.0)),
        (DisplayKind::BuiltIn, (1920.0, 1200.0)),
    ];
    let displays = (0..count)
        .map(|n| {
            let key = format!("display-{n}");
            let choice = settings::DisplaySettings {
                position: (n % 3 == 1).then(|| "left".into()),
                ..settings::DisplaySettings::default()
            };
            bar.displays.insert(key.clone(), choice);
            (key, kinds[n % kinds.len()])
        })
        .collect::<Vec<_>>();
    move || {
        displays
            .iter()
            .map(|(key, (kind, size))| {
                settings::resolve_display(&bar.displays[key], *kind, *size, &bar, &catalogue)
                    .source
                    .id()
                    .len()
            })
            .filter(|id| *id > 0)
            .count()
    }
}

#[cfg(test)]
mod widget_tests {
    use super::{settings::WidgetSetting, shows_workspaces};

    #[test]
    fn workspaces_show_unless_turned_off() {
        let setting = |id: &str, enabled| WidgetSetting {
            id: id.into(),
            enabled,
            zone: None,
        };
        assert!(shows_workspaces(&[]));
        assert!(shows_workspaces(&[setting("clock", false)]));
        assert!(shows_workspaces(&[setting("workspaces", true)]));
        assert!(!shows_workspaces(&[setting("workspaces", false)]));
    }
}

#[cfg(test)]
mod tests {
    use super::{Workspace, rows_for_display};

    #[test]
    fn a_system_with_a_bar_that_cannot_take_keys_says_so() {
        use super::{NO_KEYBOARD, no_keyboard, window::UNSUPPORTED};
        assert_eq!(no_keyboard(true), NO_KEYBOARD);
        assert_eq!(no_keyboard(false), UNSUPPORTED);
        assert_ne!(NO_KEYBOARD, UNSUPPORTED);
    }

    fn row(name: &str, display: Option<&str>) -> Workspace {
        Workspace {
            name: name.into(),
            display_id: display.map(Into::into),
            focused: false,
            showing: false,
            windows: 0,
        }
    }

    #[test]
    fn each_bar_lists_only_its_own_displays_workspaces() {
        let rows = vec![
            row("1", Some("built-in")),
            row("2", Some("external")),
            row("3", None),
            row("4", Some("built-in")),
        ];
        let names = |id: &str, primary: bool| {
            rows_for_display(&rows, id, primary)
                .into_iter()
                .map(|row| row.workspace.name)
                .collect::<Vec<_>>()
        };
        assert_eq!(names("built-in", true), ["1", "3", "4"]);
        assert_eq!(names("external", false), ["2"]);
        assert!(names("elsewhere", false).is_empty());
    }

    #[test]
    fn named_workspaces_keep_their_configured_position_on_each_display() {
        let rows = vec![
            row("Mail", Some("built-in")),
            row("Code", Some("built-in")),
            row("Web", Some("external")),
            row("Chat", Some("external")),
        ];
        let positions = |id: &str, primary: bool| {
            rows_for_display(&rows, id, primary)
                .into_iter()
                .map(|row| (row.workspace.name, row.position))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            positions("external", false),
            [("Web".to_string(), 3), ("Chat".to_string(), 4)]
        );
        assert_eq!(
            positions("built-in", true),
            [("Mail".to_string(), 1), ("Code".to_string(), 2)]
        );
        let json = serde_json::to_value(&rows_for_display(&rows, "external", false)[0]).unwrap();
        assert_eq!(json["name"], "Web");
        assert_eq!(json["position"], 3);
    }
}
