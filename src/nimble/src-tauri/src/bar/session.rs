use std::sync::OnceLock;

use tauri::{AppHandle, Emitter, Manager};

use super::bench::BenchProgress;
use super::layout::Reservation;
use super::overview::Overview;
use super::panels::PanelId;
use super::window::{LAYER_SHELL, Support, UNSUPPORTED};
use super::{Snapshot, Workspaces, gnome, linux as layer_shell, registry, system, x11};

static APP: OnceLock<AppHandle> = OnceLock::new();

pub(super) use x11::Expansion;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Backend {
    X11,
    Gnome,
    LayerShell,
}

const fn choose(x11: bool, gnome: bool, layer_shell: bool) -> Option<Backend> {
    if x11 {
        Some(Backend::X11)
    } else if gnome {
        Some(Backend::Gnome)
    } else if layer_shell {
        Some(Backend::LayerShell)
    } else {
        None
    }
}

fn backend() -> Option<Backend> {
    let x11 = x11::available();
    let gnome = !x11 && gnome::available();
    choose(
        x11,
        gnome,
        !x11 && !gnome && crate::layer_shell::available().is_ok(),
    )
}

pub(super) fn gnome_report() -> Option<Option<&'static str>> {
    (backend() == Some(Backend::Gnome)).then(gnome::unavailable)
}

pub(super) fn support() -> Support {
    match backend() {
        Some(Backend::X11) => x11::SUPPORT,
        Some(Backend::Gnome) => gnome::support(),
        Some(Backend::LayerShell) => LAYER_SHELL,
        None => Support::NONE,
    }
}

pub(super) fn start(app: &AppHandle) {
    let _ = APP.set(app.clone());
    system::start(app);
    match backend() {
        Some(Backend::X11) => x11::start(app),
        Some(Backend::Gnome) => gnome::start(app),
        Some(Backend::LayerShell) => layer_shell::start(app),
        None => {}
    }
}

pub(super) fn connected(app: &AppHandle) -> Vec<(String, String, bool)> {
    if x11::available() {
        x11::connected()
    } else if gnome::available() {
        gnome::connected(app)
    } else {
        layer_shell::connected(app)
    }
}

pub(super) fn desk(app: &AppHandle) -> Option<registry::Desk> {
    if x11::available() {
        x11::desk(app)
    } else if gnome::available() {
        gnome::desk(app)
    } else {
        layer_shell::desk(app)
    }
}

pub(super) fn snapshot(app: &AppHandle, label: &str) -> Option<Snapshot> {
    let state = app.state::<registry::State>();
    let registry = state.registry.lock().unwrap_or_else(|p| p.into_inner());
    let panel = registry.panels.get(label)?;
    Some(registry.snapshot(label, &panel.display))
}

pub(super) fn reservation(id: &str) -> Option<Reservation> {
    x11::reservation(id)
}

pub(super) fn on_close(app: &AppHandle, label: &str) {
    if x11::available() {
        x11::on_close(app, label);
    } else if gnome::available() {
        gnome::on_close(app, label);
    }
}

pub(super) fn on_close_request(api: &tauri::CloseRequestApi) {
    if x11::available() || gnome::available() {
        x11::on_close_request(api);
    }
}

pub(super) fn on_focus_lost(app: &AppHandle, label: &str) {
    if x11::available() {
        x11::on_blur(app);
    } else if !gnome::available() && registry::display_label_is_bar(label) {
        layer_shell::on_focus_lost(app, label);
    }
}

pub(super) async fn open_panel(
    app: &AppHandle,
    label: &str,
    id: PanelId,
    hover: bool,
) -> Result<(), String> {
    if x11::available() {
        return x11::open_detail(app, label, id, hover);
    }
    if gnome::available() {
        return gnome::open_detail(app, label, id, hover);
    }
    let (reply, mut received) = tauri::async_runtime::channel(1);
    let handle = app.clone();
    let label = label.to_owned();
    app.run_on_main_thread(move || {
        let _ = reply.try_send(layer_shell::open_panel(&handle, &label, id, hover));
    })
    .map_err(|error| error.to_string())?;
    received
        .recv()
        .await
        .unwrap_or_else(|| Err("The Workspace bar closed.".into()))
}

pub(super) fn fit_panel(
    app: &AppHandle,
    label: &str,
    session: u64,
    fit: super::island::Fit,
) -> Result<(), String> {
    if x11::available() {
        x11::fit_detail(app, label, session, fit)
    } else if gnome::available() {
        gnome::fit_detail(app, label, session, fit)
    } else {
        layer_shell::fit_panel(app, label, session, fit)
    }
}

pub(super) fn place_drawn(
    app: &AppHandle,
    label: &str,
    drawn: super::island::Drawn,
) -> Result<(), String> {
    if x11::available() {
        x11::place_drawn(app, label, drawn)
    } else if gnome::available() {
        gnome::place_drawn(app, label, drawn)
    } else {
        layer_shell::place_drawn(app, label, drawn)
    }
}

pub(super) fn close_panel(app: &AppHandle, label: &str) -> Result<(), String> {
    if x11::available() {
        return x11::close_detail_command(app, label);
    }
    if gnome::available() {
        return gnome::close_detail_command(app, label);
    }
    if snapshot(app, label).is_none() {
        return Err("This window has no Workspace bar.".into());
    }
    let handle = app.clone();
    let label = label.to_owned();
    app.run_on_main_thread(move || {
        layer_shell::close_panel(&handle, &label);
    })
    .map_err(|error| error.to_string())
}

pub(super) fn is_panel_open(app: &AppHandle, id: PanelId) -> bool {
    app.try_state::<registry::State>().is_some_and(|state| {
        let registry = state.registry.lock().unwrap_or_else(|p| p.into_inner());
        registry.details.is_open(id)
    })
}

pub(super) fn pin_panel(app: &AppHandle, label: &str) -> Result<(), String> {
    if x11::available() {
        x11::pin_detail(app, label)
    } else if gnome::available() {
        gnome::pin_detail(app, label)
    } else {
        Ok(())
    }
}

pub(super) fn place_tab(app: &AppHandle, label: &str, tab: (f64, f64, f64)) -> Result<(), String> {
    if x11::available() {
        x11::place_tab(app, label, tab)
    } else {
        Ok(())
    }
}

pub(super) fn place_notice(
    app: &AppHandle,
    label: &str,
    card: super::appbar::NoticeCard,
) -> Result<(), String> {
    if x11::available() {
        x11::place_notice(app, label, card)
    } else {
        Ok(())
    }
}

pub(super) fn place_parts(
    app: &AppHandle,
    label: &str,
    parts: Vec<(f64, f64)>,
) -> Result<(), String> {
    if x11::available() {
        x11::place_parts(app, label, parts)
    } else if gnome::available() {
        gnome::place_parts(app, label, parts)
    } else {
        layer_shell::place_parts(app, label, parts)
    }
}

pub(super) fn expand(
    app: &AppHandle,
    label: &str,
    expansion: Expansion,
    expanded: bool,
) -> Result<(), String> {
    if x11::available() {
        x11::expand(app, label, expansion, expanded)
    } else if gnome::available() {
        gnome::expand(app, label, expansion, expanded)
    } else {
        Ok(())
    }
}

pub(super) fn focus(app: &AppHandle, start: Option<&'static str>) -> Result<(), String> {
    match backend() {
        Some(Backend::X11) => x11::focus(app, start),
        Some(Backend::Gnome) => gnome::focus(app, start),
        // A layer-shell bar takes the keyboard only for a panel you click.
        Some(Backend::LayerShell) => Err(super::NO_KEYBOARD.into()),
        None => Err(UNSUPPORTED.into()),
    }
}

pub(super) fn place_card(
    app: &AppHandle,
    label: &str,
    session: u64,
    start: f64,
) -> Result<(), String> {
    if x11::available() {
        x11::place_card(app, label, session, start)
    } else if gnome::available() {
        gnome::place_card(app, label, session, start)
    } else {
        Ok(())
    }
}

pub(super) fn pass_keyboard(app: &AppHandle, from: &str, forward: bool) -> Result<bool, String> {
    if x11::available() {
        x11::pass_keyboard(app, from, forward)
    } else {
        Ok(false)
    }
}

pub(super) fn release_keyboard() {
    let Some(app) = APP.get() else {
        return;
    };
    if x11::available() {
        x11::release_keyboard(app);
    } else if gnome::available() {
        gnome::release_keyboard(app);
    }
}

pub(super) fn on_scale_change(app: &AppHandle) {
    if x11::available() {
        x11::redraw(app);
    }
}

pub(super) fn release(app: &AppHandle, label: &str) -> bool {
    let on_gnome = gnome::available();
    let shown = (x11::available() || on_gnome) && snapshot(app, label).is_some();
    if shown && on_gnome {
        gnome::release(app, label);
    } else if shown {
        x11::release(app, label);
    }
    shown
}

pub(super) fn wing_update(
    app: &AppHandle,
    label: &str,
    presentation: u64,
    width: Option<f64>,
) -> Result<(), String> {
    if x11::available() {
        x11::wing_update(app, label, presentation, width)
    } else {
        Ok(())
    }
}

pub(super) fn close(app: &AppHandle, label: &str) -> Option<Result<(), String>> {
    let on_gnome = gnome::available();
    if !(x11::available() || on_gnome) || snapshot(app, label).is_none() {
        return None;
    }
    let handle = app.clone();
    let label = label.to_owned();
    let close = if on_gnome { gnome::close } else { x11::close };
    Some(
        app.run_on_main_thread(move || close(&handle, &label))
            .map_err(|error| error.to_string()),
    )
}

pub(crate) fn publish(app: &AppHandle, workspaces: Workspaces) {
    if !workspaces.managing {
        for (label, _) in open_sessions(app, PanelId::Overview) {
            if !release(app, &label) {
                let _ = close_panel(app, &label);
            }
        }
    }
    let state = app.state::<registry::State>();
    let changed = state
        .registry
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .set_workspaces(workspaces);
    let Some((tabs_changed, snapshots)) = changed else {
        return;
    };
    for (label, snapshot) in snapshots {
        let _ = app.emit_to(label, x11::STATE_CHANGED, snapshot);
    }
    if tabs_changed && x11::available() {
        x11::redraw(app);
    } else if tabs_changed && matches!(backend(), Some(Backend::LayerShell)) {
        layer_shell::apply(app);
    }
}

pub(crate) fn open_sessions(app: &AppHandle, id: PanelId) -> Vec<(String, u64)> {
    app.try_state::<registry::State>()
        .map(|state| {
            let registry = state.registry.lock().unwrap_or_else(|p| p.into_inner());
            registry.details.sessions(id)
        })
        .unwrap_or_default()
}

pub(crate) fn publish_overview(app: &AppHandle, sessions: Vec<(String, u64)>, overview: Overview) {
    for (label, session) in sessions {
        let changed = app
            .state::<registry::State>()
            .registry
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .details
            .update(&label, session, &overview);
        if changed {
            x11::emit_snapshot(app, &label);
        }
    }
}

pub(crate) fn announce_layout(change: crate::tiling::LayoutChange) {
    let Some(app) = APP.get() else {
        return;
    };
    if x11::available() {
        x11::announce_layout(app, change);
    } else if gnome::available() {
        gnome::announce_layout(app, change);
    }
}

pub(crate) fn showing_bench_progress(app: &AppHandle) -> bool {
    (x11::available() || gnome::available()) && x11::showing_bench_progress(app)
}

pub(crate) fn publish_bench(app: &AppHandle, progress: BenchProgress) {
    if x11::available() || gnome::available() {
        x11::publish_bench(app, progress);
    }
}

#[cfg(feature = "desktop-tests")]
pub(crate) fn probe_state(app: &AppHandle) -> serde_json::Value {
    if x11::available() {
        x11::probe_panels(app)
    } else if gnome::available() {
        gnome::probe_state(app)
    } else {
        layer_shell::probe_state(app)
    }
}

#[cfg(feature = "desktop-tests")]
pub(crate) fn probe_open_panel(app: &AppHandle, id: PanelId) -> Result<(), String> {
    if x11::available() {
        let label = x11::primary_label(app).ok_or("No visible Workspace bar is open.")?;
        return x11::open_detail(app, &label, id, false);
    }
    if gnome::available() {
        let label = x11::primary_label(app).ok_or("No visible Workspace bar is open.")?;
        return gnome::open_detail(app, &label, id, false);
    }
    let (reply, received) = std::sync::mpsc::channel();
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let _ = reply.send(layer_shell::probe_open_panel(&handle, id));
    })
    .map_err(|error| error.to_string())?;
    received
        .recv_timeout(std::time::Duration::from_secs(5))
        .map_err(|error| error.to_string())?
}

#[cfg(feature = "desktop-tests")]
pub(crate) fn probe_close_panel(app: &AppHandle) -> Result<(), String> {
    if x11::available() {
        let label = x11::primary_label(app).ok_or("No visible Workspace bar is open.")?;
        return x11::close_detail_command(app, &label);
    }
    if gnome::available() {
        let label = x11::primary_label(app).ok_or("No visible Workspace bar is open.")?;
        return gnome::close_detail_command(app, &label);
    }
    let handle = app.clone();
    app.run_on_main_thread(move || layer_shell::probe_close_panel(&handle))
        .map_err(|error| error.to_string())
}

#[cfg(feature = "desktop-tests")]
pub(crate) fn probe_expand(app: &AppHandle, expanded: bool) -> Result<(), String> {
    let label = x11::primary_label(app).ok_or("No visible Workspace bar is open.")?;
    expand(app, &label, Expansion::Bench, expanded)
}

#[cfg(test)]
mod tests {
    use super::*;

    const XWAYLAND: bool = true;

    #[test]
    fn an_x11_session_uses_the_dock_bar_and_never_layer_shell() {
        let x11 = x11::offered(false, true);
        assert_eq!(choose(x11, false, false), Some(Backend::X11));
        assert_eq!(choose(x11, false, true), Some(Backend::X11));
    }

    #[test]
    fn sway_hyprland_and_kde_use_layer_shell_even_with_xwayland() {
        assert_eq!(
            choose(x11::offered(true, XWAYLAND), false, true),
            Some(Backend::LayerShell)
        );
        assert_eq!(
            choose(x11::offered(true, false), false, true),
            Some(Backend::LayerShell)
        );
    }

    #[test]
    fn gnome_on_wayland_uses_the_extension_even_with_xwayland() {
        assert_eq!(
            choose(x11::offered(true, XWAYLAND), true, false),
            Some(Backend::Gnome)
        );
        assert_eq!(choose(x11::offered(true, XWAYLAND), false, false), None);
    }
}
