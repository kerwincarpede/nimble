pub(crate) mod ai_usage;
pub(crate) mod bench;
pub(crate) mod device;
#[cfg(any(test, target_os = "macos"))]
mod edge;
#[cfg(any(test, target_os = "macos"))]
mod front_app;
pub(crate) mod glass;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod layout;
#[cfg(target_os = "macos")]
mod macos;
pub(crate) mod notice;
#[cfg(any(test, target_os = "macos"))]
pub(crate) mod overview;
pub(crate) mod panels;
#[cfg(any(test, target_os = "macos"))]
mod park;
#[cfg(any(test, target_os = "macos"))]
mod placement;
pub(crate) mod preset;
#[cfg(any(test, target_os = "macos"))]
mod registry;
pub(crate) mod settings;
#[cfg(target_os = "macos")]
mod spaces;
pub(crate) mod system;
pub(crate) mod tooltip;
pub(crate) mod window;
#[cfg(any(test, target_os = "macos"))]
mod wing;

use serde::Serialize;
use tauri::{AppHandle, Manager, WebviewWindow, Window, WindowEvent};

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
    #[serde(skip)]
    primary: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    window_sides: Option<WindowSides>,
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

#[cfg(any(target_os = "macos", test))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Workspace {
    pub name: String,
    pub display_id: Option<String>,
    pub focused: bool,
    pub showing: bool,
    pub windows: usize,
}

#[cfg(any(target_os = "macos", test))]
impl Workspace {
    fn belongs_to(&self, id: &str, primary: bool) -> bool {
        self.display_id
            .as_deref()
            .map_or(primary, |display| display == id)
    }
}

#[cfg(any(target_os = "macos", test))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DisplayWorkspace {
    #[serde(flatten)]
    pub workspace: Workspace,
    pub position: usize,
}

#[cfg(any(target_os = "macos", test))]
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

#[cfg(any(target_os = "macos", test))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DisplayWorkspaces {
    pub managing: bool,
    pub rows: Vec<DisplayWorkspace>,
}

#[cfg(any(target_os = "macos", test))]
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
    display: Display,
    #[cfg(any(target_os = "macos", test))]
    workspaces: DisplayWorkspaces,
    #[cfg(any(target_os = "macos", test))]
    front_app: Option<front_app::FrontApp>,
    #[cfg(any(target_os = "macos", test))]
    panel: Option<panels::OpenPanel>,
    #[cfg(any(target_os = "macos", test))]
    #[serde(skip_serializing_if = "Option::is_none")]
    wing: Option<wing::Presentation>,
    #[cfg(any(target_os = "macos", test))]
    #[serde(skip_serializing_if = "Option::is_none")]
    bench: Option<bench::BenchProgress>,
}

#[cfg(target_os = "macos")]
pub(crate) use macos::{
    announce_layout, has_visible_panels, open_sessions, publish, publish_bench, publish_overview,
    showing_bench_progress,
};

#[cfg(target_os = "macos")]
pub(crate) fn connected_displays(app: &AppHandle) -> Vec<(String, String, bool)> {
    macos::connected(app)
}

pub(crate) fn prepare<R: tauri::Runtime>(app: &AppHandle<R>) {
    #[cfg(target_os = "macos")]
    macos::prepare(app);
    device::prepare(app);
}

pub(crate) fn start(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    macos::start(app);
    #[cfg(not(target_os = "macos"))]
    system::start(app);
}

pub(crate) fn on_window_event(window: &Window, event: &WindowEvent) {
    #[cfg(target_os = "macos")]
    if matches!(event, WindowEvent::Destroyed) {
        glass::forget(window.label());
        macos::on_close(window.app_handle(), window.label());
    }
    #[cfg(not(target_os = "macos"))]
    if matches!(event, WindowEvent::Destroyed) {
        device::bar_closed(window.app_handle(), window.label());
    }
}

pub(crate) fn available_area(id: &str, visible: crate::tiling::Rect) -> crate::tiling::Rect {
    #[cfg(target_os = "macos")]
    return window::area_for_windows(visible, macos::reservation(id).as_ref(), window::support());
    #[cfg(not(target_os = "macos"))]
    {
        let _ = id;
        visible
    }
}

#[cfg(target_os = "macos")]
const FOCUS_EVENT: &str = "bar://focus";

#[cfg(target_os = "macos")]
const RESIGNED_EVENT: &str = "bar://resigned";

pub(crate) fn focus(app: &AppHandle, choose_layout: bool) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    return macos::focus(app, choose_layout);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (app, choose_layout);
        Err("The Workspace bar is only available on macOS.".into())
    }
}

pub(crate) fn release_keyboard() {
    #[cfg(target_os = "macos")]
    macos::release_keyboard();
}

#[tauri::command]
pub(crate) fn bar_release(window: WebviewWindow) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    if macos::snapshot(window.app_handle(), window.label()).is_some() {
        macos::release(window.app_handle(), window.label());
        return Ok(());
    }
    #[cfg(not(target_os = "macos"))]
    let _ = window;
    Err("This window has no Workspace bar.".into())
}

#[tauri::command]
pub(crate) fn bar_focus_pass(window: WebviewWindow, forward: bool) -> Result<bool, String> {
    #[cfg(target_os = "macos")]
    return macos::pass_keyboard(window.app_handle(), window.label(), forward);
    #[cfg(not(target_os = "macos"))]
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
    #[cfg(not(target_os = "macos"))]
    let _ = window;
    Err("This window has no Workspace bar.".into())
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

#[tauri::command]
pub(crate) async fn bar_wing_update(
    window: WebviewWindow,
    presentation: u64,
    width: Option<f64>,
) -> Result<(), String> {
    if !window.label().starts_with("bar-") {
        return Err("This window has no Workspace bar.".into());
    }
    #[cfg(target_os = "macos")]
    return macos::wing_update(window.app_handle(), window.label(), presentation, width);
    #[cfg(not(target_os = "macos"))]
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
    #[cfg(not(target_os = "macos"))]
    let _ = window;
    Err("This window has no Workspace bar.".into())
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
    #[cfg(not(target_os = "macos"))]
    let _ = (window, workspace, layout);
    Err("This window has no Workspace bar.".into())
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
    #[cfg(not(target_os = "macos"))]
    let _ = (window, workspace);
    Err("This window has no Workspace bar.".into())
}

#[tauri::command]
pub(crate) async fn bar_bench_expand(window: WebviewWindow, expanded: bool) -> Result<(), String> {
    if !window.label().starts_with("bar-") {
        return Err("This window has no Workspace bar.".into());
    }
    #[cfg(target_os = "macos")]
    return macos::expand(
        window.app_handle(),
        window.label(),
        macos::Expansion::Bench,
        expanded,
    );
    #[cfg(not(target_os = "macos"))]
    {
        let _ = expanded;
        Ok(())
    }
}

#[tauri::command]
pub(crate) async fn bar_notice_expand(window: WebviewWindow, expanded: bool) -> Result<(), String> {
    if !window.label().starts_with("bar-") {
        return Err("This window has no Workspace bar.".into());
    }
    #[cfg(target_os = "macos")]
    return macos::expand(
        window.app_handle(),
        window.label(),
        macos::Expansion::Notice,
        expanded,
    );
    #[cfg(not(target_os = "macos"))]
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
    Err("This window has no Workspace bar.".into())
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
pub(crate) fn bar_open_page(window: WebviewWindow) -> Result<(), String> {
    open_main_at(&window, "bar://open-bar-page", ())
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
    #[cfg(not(target_os = "macos"))]
    let _ = (window, event, payload);
    Err("This window has no Workspace bar.".into())
}

#[cfg(test)]
mod widget_tests {
    use super::{settings::WidgetSetting, shows_workspaces};

    #[test]
    fn workspaces_show_unless_turned_off() {
        let setting = |id: &str, enabled| WidgetSetting {
            id: id.into(),
            enabled,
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
