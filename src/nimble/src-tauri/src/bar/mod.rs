pub(crate) mod ai_usage;
#[cfg(any(test, target_os = "windows", target_os = "linux", target_os = "macos"))]
mod appbar;
pub(crate) mod bar_presets;
pub(crate) mod bench;
pub(crate) mod bluetooth;
mod colour;
pub(crate) mod device;
#[cfg(any(test, target_os = "macos"))]
mod edge;
mod front_app;
pub(crate) mod geometry;
pub(crate) mod github;
#[cfg(target_os = "linux")]
mod gnome;
pub(crate) mod island;
pub(crate) use front_app::names as front_app_names;
#[cfg(target_os = "linux")]
pub(crate) use front_app::{
    front_window as window_in_front, note as note_front_app, report as report_front_app,
    wanted as shows_front_app,
};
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
#[cfg(any(test, target_os = "macos"))]
mod menu_bar;
pub(crate) mod menu_theme;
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
pub(crate) mod widget_displays;
pub(crate) mod widgets;
pub(crate) mod window;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "linux")]
mod x11;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow, Window, WindowEvent};

#[cfg(target_os = "macos")]
use macos as platform;
#[cfg(target_os = "linux")]
use session as platform;
#[cfg(target_os = "windows")]
use windows as platform;

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
mod platform {
    use tauri::{AppHandle, Window, WindowEvent};

    use super::island::{Drawn, Fit};
    use super::panels::PanelId;
    use super::{Expansion, registry, system, window};

    pub(super) fn start(app: &AppHandle) {
        system::start(app);
    }

    pub(super) fn shutdown() {}

    pub(super) fn on_window_event(_window: &Window, _event: &WindowEvent) {}

    pub(super) fn available_area(_id: &str, visible: crate::tiling::Rect) -> crate::tiling::Rect {
        visible
    }

    pub(super) fn connected(_app: &AppHandle) -> Vec<(String, String, bool)> {
        Vec::new()
    }

    pub(super) fn desk(_app: &AppHandle) -> Option<registry::Desk> {
        None
    }

    pub(super) fn focus(
        _app: &AppHandle,
        _display: Option<String>,
        _start: Option<&'static str>,
    ) -> Result<(), String> {
        Err(super::no_keyboard(window::support().shows_bar).into())
    }

    pub(super) fn release_keyboard() {}

    pub(super) fn release(_app: &AppHandle, _label: &str) -> bool {
        false
    }

    pub(super) fn pass_keyboard(
        _app: &AppHandle,
        _from: &str,
        _forward: bool,
    ) -> Result<bool, String> {
        Ok(false)
    }

    pub(super) fn expand(
        _app: &AppHandle,
        _label: &str,
        _expansion: Expansion,
        _expanded: bool,
    ) -> Result<(), String> {
        Ok(())
    }

    pub(super) fn pointer_position(_app: &AppHandle, _label: &str) -> Result<(f64, f64), String> {
        Err(super::no_bar())
    }

    pub(super) async fn open_panel(
        _app: &AppHandle,
        _label: &str,
        _id: PanelId,
        _hover: bool,
    ) -> Result<(), String> {
        Err(window::UNSUPPORTED.into())
    }

    pub(super) fn fit_panel(
        _app: &AppHandle,
        _label: &str,
        _session: u64,
        _fit: Fit,
    ) -> Result<(), String> {
        Err(window::UNSUPPORTED.into())
    }

    pub(super) fn place_drawn(_app: &AppHandle, _label: &str, _drawn: Drawn) -> Result<(), String> {
        Ok(())
    }

    pub(super) fn finish_close(
        _app: &AppHandle,
        _label: &str,
        _session: u64,
    ) -> Result<(), String> {
        Ok(())
    }

    pub(super) fn close_panel(_app: &AppHandle, _label: &str) -> Result<(), String> {
        Err(window::UNSUPPORTED.into())
    }

    pub(super) fn place_card(
        _app: &AppHandle,
        _label: &str,
        _session: u64,
        _start: f64,
    ) -> Result<(), String> {
        Ok(())
    }

    pub(super) fn place_notice(
        _app: &AppHandle,
        _label: &str,
        _card: (f64, f64, f64, f64),
    ) -> Result<(), String> {
        Ok(())
    }

    pub(super) fn place_parts(
        _app: &AppHandle,
        _label: &str,
        _parts: Vec<(f64, f64)>,
    ) -> Result<(), String> {
        Ok(())
    }

    pub(super) fn pin_panel(_app: &AppHandle, _label: &str) -> Result<(), String> {
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Expansion {
    Bench,
    Notice,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Display {
    id: String,
    notch_width: f64,
    notch_height: f64,
    notch_offset: f64,
    layout: &'static str,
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
    #[serde(skip_serializing_if = "Option::is_none")]
    shape: Option<screens::Shape>,
    /// Which display rule applies here: notched, builtin, external or
    /// ultrawide, for the page.
    #[serde(skip)]
    kind: &'static str,
    /// The bar draws a notch at the top of this display, which has none.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    drawn_notch: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    more_bars: bool,
    /// The number widgets whose % numbers are hidden; left out while every
    /// one shows them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    hidden_percentages: Vec<&'static str>,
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
    pub label: String,
    pub display_id: Option<String>,
    #[serde(skip)]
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
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn rows_for_display(
    rows: &[Workspace],
    id: &str,
    primary: bool,
) -> Vec<DisplayWorkspace> {
    rows.iter()
        .filter(|row| row.belongs_to(id, primary))
        .map(|row| DisplayWorkspace {
            workspace: row.clone(),
        })
        .collect()
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn drawn_rows<'a>(
    rows: &'a [Workspace],
    id: &'a str,
    primary: bool,
) -> impl Iterator<Item = (&'a str, &'a str, Option<&'a str>, bool, usize)> {
    rows.iter()
        .filter(move |row| row.belongs_to(id, primary))
        .map(|row| {
            let Workspace {
                name,
                label,
                display_id,
                focused: _,
                showing,
                windows,
            } = row;
            (
                label.as_str(),
                name.as_str(),
                display_id.as_deref(),
                *showing,
                *windows,
            )
        })
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn draws_the_same_rows(before: &[Workspace], after: &[Workspace], id: &str, primary: bool) -> bool {
    drawn_rows(before, id, primary).eq(drawn_rows(after, id, primary))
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
    front_app: Option<front_app::ShownFrontApp>,
    panel: Option<panels::OpenPanel>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bench: Option<bench::BenchProgress>,
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
pub(crate) use platform::{
    announce_layout, publish, publish_bench, publish_overview, showing_bench_progress,
};

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
pub(crate) use registry::{has_visible_panels, open_sessions};

/// Shows a Bench's plate on the bars that will show its run, or takes it back
/// when the run could not start.
pub(crate) fn catch_bench(app: &AppHandle, caught: Option<&bench::CaughtBench>) {
    if showing_bench_progress(app) {
        registry::catch_bench(app, caught);
    }
}

pub(crate) fn connected_displays(app: &AppHandle) -> Vec<(String, String, bool)> {
    platform::connected(app)
}

fn current_desk(app: &AppHandle) -> Option<registry::Desk> {
    platform::desk(app)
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
    platform::start(app);
    device::restore_display_awake(app);
    settings::settle_theme_in_background(app);
}

pub(crate) fn shutdown() {
    platform::shutdown();
}

pub(crate) fn on_window_event(window: &Window, event: &WindowEvent) {
    platform::on_window_event(window, event);
}

pub(crate) fn available_area(id: &str, visible: crate::tiling::Rect) -> crate::tiling::Rect {
    platform::available_area(id, visible)
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
const FOCUS_EVENT: &str = "bar://focus";

#[cfg(any(target_os = "macos", target_os = "linux"))]
const RESIGNED_EVENT: &str = "bar://resigned";

pub(crate) fn focus(
    app: &AppHandle,
    display: Option<String>,
    start: Option<&'static str>,
) -> Result<(), String> {
    platform::focus(app, display, start)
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

/// Whether a bar shows the panel a `bar-panel` command names, such as
/// `"overview"`.
pub(crate) fn panel_open(app: &AppHandle, panel: &str) -> bool {
    serde_json::from_value::<panels::PanelId>(serde_json::Value::String(panel.into()))
        .is_ok_and(|id| registry::is_panel_open(app, id))
}

pub(crate) fn release_keyboard() {
    platform::release_keyboard();
}

#[cfg(target_os = "linux")]
pub(crate) use x11::app_behind as x11_app_behind;
#[cfg(target_os = "linux")]
pub(crate) use x11::focus_behind as x11_focus_behind;
#[cfg(target_os = "linux")]
pub(crate) use x11::hold_for_restore as x11_hold_for_restore;

fn no_bar() -> String {
    if window::support().shows_bar {
        "This window has no Workspace bar.".into()
    } else {
        window::UNSUPPORTED.into()
    }
}

pub(crate) fn theme_id(app: &AppHandle) -> String {
    let catalogue = bar_presets::current();
    match settings::load(app).theme.source(&catalogue) {
        theme::Source::Shipped(style) => style.id.to_owned(),
        theme::Source::File(_) => "custom".to_owned(),
    }
}

#[cfg(test)]
pub(crate) fn theme_ids() -> impl Iterator<Item = &'static str> {
    styles::shipped().iter().map(|style| style.id)
}

pub(crate) fn shown_widgets(app: &AppHandle) -> Vec<String> {
    registry::windows(app)
        .into_iter()
        .flat_map(|display| display.widgets)
        .filter(|widget| widget.enabled)
        .map(|widget| widget.id)
        .collect()
}

pub(crate) fn has_refused_preset() -> bool {
    !bar_presets::current().problems.is_empty()
}

#[tauri::command]
pub(crate) fn bar_release(window: WebviewWindow) -> Result<(), String> {
    if platform::release(window.app_handle(), window.label()) {
        Ok(())
    } else {
        Err(no_bar())
    }
}

#[tauri::command]
pub(crate) fn bar_focus_pass(window: WebviewWindow, forward: bool) -> Result<bool, String> {
    platform::pass_keyboard(window.app_handle(), window.label(), forward)
}

#[tauri::command]
pub(crate) fn bar_state(window: WebviewWindow) -> Result<Snapshot, String> {
    #[cfg(target_os = "macos")]
    platform::page_asked(window.app_handle(), window.label());
    registry::snapshot(window.app_handle(), window.label()).ok_or_else(no_bar)
}

#[cfg(all(
    feature = "desktop-tests",
    any(target_os = "macos", target_os = "windows", target_os = "linux")
))]
pub(crate) use platform::{probe_close_panel, probe_open_panel, probe_state};

#[cfg(all(
    feature = "desktop-tests",
    any(target_os = "windows", target_os = "linux")
))]
pub(crate) use platform::probe_expand;

#[cfg(all(feature = "desktop-tests", target_os = "windows"))]
pub(crate) use registry::primary_label as probe_primary_label;

#[cfg(all(feature = "desktop-tests", target_os = "windows"))]
pub(crate) use windows::probe_settings_status;

#[tauri::command]
pub(crate) async fn bar_set_workspace_layout(
    window: WebviewWindow,
    workspace: String,
    layout: Option<crate::tiling::tree::Mode>,
) -> Result<(), String> {
    if registry::snapshot(window.app_handle(), window.label()).is_none() {
        return Err(no_bar());
    }
    tauri::async_runtime::spawn_blocking(move || {
        crate::manager::set_bar_workspace_layout(&workspace, layout)
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Brings a window the bar's notice named here: the window a rule sent to
/// another Workspace.
#[tauri::command]
pub(crate) async fn bar_bring_window(window: WebviewWindow, id: u64) -> Result<(), String> {
    if registry::snapshot(window.app_handle(), window.label()).is_none() {
        return Err(no_bar());
    }
    tauri::async_runtime::spawn_blocking(move || crate::manager::bring_window_here(id))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub(crate) async fn bar_switch_workspace(
    window: WebviewWindow,
    workspace: String,
) -> Result<(), String> {
    if registry::snapshot(window.app_handle(), window.label()).is_none() {
        return Err(no_bar());
    }
    tauri::async_runtime::spawn_blocking(move || {
        crate::manager::editor::switch_workspace(&workspace)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub(crate) async fn bar_bench_expand(window: WebviewWindow, expanded: bool) -> Result<(), String> {
    if !window.label().starts_with("bar-") {
        return Err(no_bar());
    }
    platform::expand(
        window.app_handle(),
        window.label(),
        Expansion::Bench,
        expanded,
    )
}

#[tauri::command]
pub(crate) async fn bar_notice_expand(window: WebviewWindow, expanded: bool) -> Result<(), String> {
    if !window.label().starts_with("bar-") {
        return Err(no_bar());
    }
    platform::expand(
        window.app_handle(),
        window.label(),
        Expansion::Notice,
        expanded,
    )
}

#[tauri::command]
pub(crate) async fn bar_pointer_position(window: WebviewWindow) -> Result<(f64, f64), String> {
    if !window.label().starts_with("bar-") {
        return Err(no_bar());
    }
    platform::pointer_position(window.app_handle(), window.label())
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
    if registry::snapshot(window.app_handle(), window.label()).is_none() {
        return Err(no_bar());
    }
    let app = window.app_handle();
    crate::background::reopen(app);
    app.emit_to(crate::background::MAIN, event, payload)
        .map_err(|error| error.to_string())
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
            label: name[..1].into(),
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
    fn named_workspaces_keep_their_label_and_order_on_each_display() {
        let rows = vec![
            row("Mail", Some("built-in")),
            row("Code", Some("built-in")),
            row("Web", Some("external")),
            row("Chat", Some("external")),
        ];
        let labels = |id: &str, primary: bool| {
            rows_for_display(&rows, id, primary)
                .into_iter()
                .map(|row| (row.workspace.name, row.workspace.label))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            labels("external", false),
            [
                ("Web".to_string(), "W".to_string()),
                ("Chat".to_string(), "C".to_string())
            ]
        );
        assert_eq!(
            labels("built-in", true),
            [
                ("Mail".to_string(), "M".to_string()),
                ("Code".to_string(), "C".to_string())
            ]
        );
        let json = serde_json::to_value(&rows_for_display(&rows, "external", false)[0]).unwrap();
        assert_eq!(json["name"], "Web");
        assert_eq!(json["label"], "W");
    }

    #[test]
    fn the_page_is_not_told_which_workspace_has_the_keyboard() {
        let mut rows = vec![row("Mail", Some("built-in")), row("Web", Some("external"))];
        rows[0].focused = true;
        let json = serde_json::to_value(rows_for_display(&rows, "built-in", true)).unwrap();
        assert_eq!(
            json,
            serde_json::json!([{
                "name": "Mail",
                "label": "M",
                "displayId": "built-in",
                "showing": false,
                "windows": 0,
            }])
        );
    }

    #[test]
    fn a_display_s_rows_draw_the_same_until_something_the_bar_shows_changes() {
        use super::draws_the_same_rows;
        let before = vec![row("Mail", Some("built-in")), row("Web", Some("external"))];
        let same = |after: &[Workspace], id: &str| draws_the_same_rows(&before, after, id, false);

        let mut focused = before.clone();
        focused[0].focused = true;
        assert!(same(&focused, "built-in"));
        assert!(same(&focused, "external"));

        let mut showing = before.clone();
        showing[0].showing = true;
        assert!(!same(&showing, "built-in"));
        assert!(same(&showing, "external"));

        let mut filled = before.clone();
        filled[1].windows = 2;
        assert!(same(&filled, "built-in"));
        assert!(!same(&filled, "external"));

        let mut renamed = before.clone();
        renamed[1].name = "Browser".into();
        assert!(!same(&renamed, "external"));

        let mut moved = before.clone();
        moved[0].display_id = Some("external".into());
        assert!(!same(&moved, "built-in"));
        assert!(!same(&moved, "external"));

        let mut relabelled = before.clone();
        relabelled[1].label = "T".into();
        assert!(!same(&relabelled, "external"));
        assert!(same(&relabelled, "built-in"));
    }
}
