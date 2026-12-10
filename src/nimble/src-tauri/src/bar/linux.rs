//! The Linux bar backend: one layer-shell surface along the top of each
//! display on Wayland desktops that offer layer-shell (Sway, Hyprland, KDE).
//!
//! The compositor places each bar from its anchors and keeps its height clear
//! of other windows through the exclusive zone, so nothing here moves windows.
//! Bars sit on the Top layer, which fullscreen apps cover.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use tauri::{
    AppHandle, Emitter, Listener, LogicalSize, Manager, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

use super::layout::{Frame, Layout, Reservation};
use super::panels::PanelId;
use super::placement;
use super::registry::{PanelState, State, commit_detail, display_label_is_bar, label_for};
use super::screens::{self, Screen};
use super::settings::{self, BarSettings};
use super::window::DisplayArea;
use super::{Snapshot, ai_usage};
use crate::layer_shell::{Edge, Keyboard, Role, plan};

const STATE_CHANGED: &str = "bar://state-changed";
/// How often display and scale changes are checked.
const WATCH: std::time::Duration = std::time::Duration::from_secs(1);

/// One display as GDK reports it, in logical pixels with a top-left origin.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Monitor {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// Read only by comparison, so a rescale rebuilds the bars.
    #[allow(dead_code)]
    pub scale: f64,
}

struct Bar {
    window: WebviewWindow,
    monitor: usize,
    height: i32,
    /// The bar's own frame and its display's visible area, which place panels.
    closed: Frame,
    visible: Frame,
}

thread_local! {
    static BARS: RefCell<BTreeMap<String, Bar>> = const { RefCell::new(BTreeMap::new()) };
}

/// The displays in the shared bar code's bottom-left origin. The first
/// display is primary, since Wayland has no main display.
pub(super) fn display_areas(monitors: &[Monitor]) -> (Vec<DisplayArea>, f64) {
    let top = monitors
        .iter()
        .map(|monitor| monitor.y + monitor.height)
        .fold(0.0, f64::max);
    let areas = monitors
        .iter()
        .enumerate()
        .map(|(index, monitor)| {
            let full = Frame {
                x: monitor.x,
                y: top - monitor.y - monitor.height,
                width: monitor.width,
                height: monitor.height,
            };
            DisplayArea {
                id: monitor.id.clone(),
                name: monitor.id.clone(),
                full,
                visible: full,
                notch_height: 0.0,
                notch_left: 0.0,
                notch_right: 0.0,
                primary: index == 0,
                full_screen: false,
            }
        })
        .collect();
    (areas, top)
}

/// The space a bar keeps clear of other windows: what the shared layout
/// reserves at the top, or else the bar's own height.
pub(super) fn exclusive_height(reservation: Reservation, frame: Frame) -> i32 {
    reservation
        .top
        .unwrap_or_else(|| frame.height.ceil() as i32)
        .max(0)
}

fn monitors(app: &AppHandle) -> Vec<Monitor> {
    app.available_monitors()
        .unwrap_or_default()
        .iter()
        .enumerate()
        .map(|(index, monitor)| {
            let scale = monitor.scale_factor();
            let at = monitor.position().to_logical::<f64>(scale);
            let size = monitor.size().to_logical::<f64>(scale);
            Monitor {
                id: monitor
                    .name()
                    .cloned()
                    .unwrap_or_else(|| format!("Display {}", index + 1)),
                x: at.x,
                y: at.y,
                width: size.width,
                height: size.height,
                scale,
            }
        })
        .collect()
}

fn screens(app: &AppHandle, saved: &BarSettings, ai_configured: bool) -> Vec<(usize, Screen)> {
    let found = monitors(app);
    let (areas, top) = display_areas(&found);
    screens::plan(areas, top, saved, ai_configured, |_, _, _| None)
        .into_iter()
        .filter(|screen| display_label_is_bar(&label_for(&screen.display)))
        .filter_map(|screen| {
            let index = found
                .iter()
                .position(|monitor| monitor.id == screen.display.id)?;
            Some((index, screen))
        })
        .collect()
}

/// The connected displays for Settings: id, name and whether it has a notch.
pub(super) fn connected(app: &AppHandle) -> Vec<(String, String, bool)> {
    monitors(app)
        .into_iter()
        .map(|monitor| (monitor.id.clone(), monitor.id, false))
        .collect()
}

fn create(app: &AppHandle, label: &str, monitor: usize, height: i32) -> Option<WebviewWindow> {
    let window =
        WebviewWindowBuilder::new(app, label, WebviewUrl::App("index.html?window=bar".into()))
            .title("Workspace bar")
            .transparent(true)
            .decorations(false)
            .shadow(false)
            .resizable(false)
            .skip_taskbar(true)
            .focused(false)
            .visible(false)
            .build()
            .ok()?;
    let layered = window.gtk_window().is_ok_and(|gtk| {
        crate::layer_shell::setup(
            &gtk,
            plan(Role::Bar {
                edge: Edge::Top,
                height,
            }),
            Some(monitor),
        )
    });
    if layered {
        Some(window)
    } else {
        let _ = window.destroy();
        None
    }
}

fn emit_snapshot(app: &AppHandle, label: &str) {
    let snapshot = {
        let state = app.state::<State>();
        let mut registry = state.registry.lock().unwrap_or_else(|p| p.into_inner());
        registry.revision += 1;
        registry
            .panels
            .get(label)
            .map(|panel| registry.snapshot(label, &panel.display))
    };
    if let Some(snapshot) = snapshot {
        let _ = app.emit_to(label, STATE_CHANGED, snapshot);
    }
}

/// Makes the bars match the settings and displays. Runs on the main thread.
fn reconcile(app: &AppHandle, saved: &BarSettings, ai_configured: bool) {
    let wanted = if saved.enabled && crate::layer_shell::available().is_ok() {
        screens(app, saved, ai_configured)
    } else {
        Vec::new()
    };
    let mut previous = BARS.with_borrow_mut(std::mem::take);
    let mut next = BTreeMap::new();
    for (monitor, screen) in wanted {
        let label = label_for(&screen.display);
        let (frame, visible) = (screen.frame, screen.visible);
        let height = exclusive_height(screen.reservation, screen.frame);
        let size = LogicalSize::new(screen.full.width, screen.frame.height.max(1.0));
        let state = PanelState {
            display: screen.display,
            shown: true,
            reservation: screen.reservation,
            wing: None,
        };
        let changed = {
            let registry = app.state::<State>();
            let mut registry = registry.registry.lock().unwrap_or_else(|p| p.into_inner());
            registry
                .panels
                .insert(label.clone(), state.clone())
                .as_ref()
                != Some(&state)
        };
        // A bar moved to another display is made again, since its output is
        // fixed when the surface is first shown.
        let bar = previous
            .remove(&label)
            .filter(|bar| bar.monitor == monitor)
            .or_else(|| {
                create(app, &label, monitor, height).map(|window| Bar {
                    window,
                    monitor,
                    height,
                    closed: frame,
                    visible,
                })
            });
        let Some(mut bar) = bar else {
            forget(app, &label);
            continue;
        };
        let moved = bar.closed != frame || bar.visible != visible;
        bar.closed = frame;
        bar.visible = visible;
        if changed || moved {
            close_panel(app, &label);
        }
        let _ = bar.window.set_size(size);
        if bar.height != height {
            bar.height = height;
            if let Ok(gtk) = bar.window.gtk_window() {
                crate::layer_shell::set_exclusive_zone(&gtk, height);
            }
        }
        if !bar.window.is_visible().unwrap_or(false) {
            let _ = bar.window.show();
        }
        if changed {
            emit_snapshot(app, &label);
        }
        next.insert(label, bar);
    }
    for (label, bar) in previous {
        close_panel(app, &label);
        forget(app, &label);
        let _ = bar.window.destroy();
    }
    let any = !next.is_empty();
    BARS.with_borrow_mut(|bars| *bars = next);
    let ai_shown = {
        let state = app.state::<State>();
        let registry = state.registry.lock().unwrap_or_else(|p| p.into_inner());
        registry.has_visible_ai_widget()
    };
    super::registry::follow_visibility(app, any, ai_shown);
}

fn forget(app: &AppHandle, label: &str) {
    let state = app.state::<State>();
    let mut registry = state.registry.lock().unwrap_or_else(|p| p.into_inner());
    registry.panels.remove(label);
}

fn apply(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let saved = settings::load(&app);
        let ai_configured = ai_usage::configured(&app);
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || reconcile(&handle, &saved, ai_configured));
    });
}

/// Rebuilds the bars when a display is added, removed, moved or rescaled.
fn watch(app: AppHandle) {
    std::thread::spawn(move || {
        let mut seen = monitors(&app);
        loop {
            std::thread::sleep(WATCH);
            let now = monitors(&app);
            if now != seen {
                seen = now;
                apply(&app);
            }
        }
    });
}

pub(super) fn start(app: &AppHandle) {
    if crate::layer_shell::available().is_err() {
        return;
    }
    ai_usage::start(app);
    let handle = app.clone();
    app.listen_any(crate::runtime::CONFIG_CHANGED_EVENT, move |event| {
        let payload: serde_json::Value = serde_json::from_str(event.payload()).unwrap_or_default();
        if crate::runtime::touches_settings(payload["file"].as_str()) {
            apply(&handle);
        }
    });
    watch(app.clone());
    apply(app);
}

pub(super) fn snapshot(app: &AppHandle, label: &str) -> Option<Snapshot> {
    let state = app.state::<State>();
    let registry = state.registry.lock().unwrap_or_else(|p| p.into_inner());
    let panel = registry.panels.get(label)?;
    Some(registry.snapshot(label, &panel.display))
}

/// Opens a reading or the overview below the bar. The surface grows down to
/// hold it but keeps its exclusive zone, so windows don't move.
pub(super) fn open_panel(
    app: &AppHandle,
    label: &str,
    id: PanelId,
    hover: bool,
) -> Result<(), String> {
    let state = app.state::<State>();
    let (layout, session, rows) = {
        let registry = state.registry.lock().unwrap_or_else(|p| p.into_inner());
        let panel = registry
            .panels
            .get(label)
            .filter(|panel| panel.interactive())
            .ok_or("This window has no visible Workspace bar.")?;
        if id == PanelId::Overview && !registry.workspaces.managing {
            return Err("Window management is off.".into());
        }
        if id == PanelId::AiUsage && !ai_usage::shows_widget(&panel.display) {
            return Err("Turn on the AI usage widget on the Bar page first.".into());
        }
        let rows = registry
            .workspaces
            .rows
            .iter()
            .map(|row| row.display_id.as_deref())
            .collect::<BTreeSet<_>>()
            .len();
        (
            Layout::from_name(panel.display.layout).unwrap_or(Layout::Full),
            registry.revision + 1,
            rows,
        )
    };
    let (window, frame, detail) = BARS
        .with_borrow(|bars| {
            let bar = bars.get(label)?;
            let (frame, detail) =
                placement::detail_frame(bar.closed, bar.visible, layout, id, session, rows, None);
            Some((bar.window.clone(), frame, detail))
        })
        .ok_or("This window has no visible Workspace bar.")?;
    let _ = window.set_size(LogicalSize::new(
        window_width(&window),
        (frame.y + frame.height).max(frame.height),
    ));
    // Device readings reach the bar through the shared reading channel.
    commit_detail(&state.registry, label, detail, |_| {});
    if !hover {
        take_keyboard(app, label, true);
    }
    emit_snapshot(app, label);
    Ok(())
}

fn window_width(window: &WebviewWindow) -> f64 {
    let scale = window.scale_factor().unwrap_or(1.0);
    window
        .inner_size()
        .map_or(0.0, |size| size.to_logical::<f64>(scale).width)
}

/// Closes the open panel, shrinks the bar back and hands the keyboard back.
/// Escape, a click on another window or a display change all end here.
pub(super) fn close_panel(app: &AppHandle, label: &str) -> bool {
    let closed = {
        let state = app.state::<State>();
        let mut registry = state.registry.lock().unwrap_or_else(|p| p.into_inner());
        registry.details.close(label)
    };
    if !closed {
        return false;
    }
    let resting = BARS.with_borrow(|bars| {
        bars.get(label)
            .map(|bar| (bar.window.clone(), bar.closed.height))
    });
    if let Some((window, height)) = resting {
        let _ = window.set_size(LogicalSize::new(window_width(&window), height.max(1.0)));
    }
    take_keyboard(app, label, false);
    emit_snapshot(app, label);
    true
}

/// A bar that loses the keyboard has been clicked away from.
pub(super) fn on_focus_lost(app: &AppHandle, label: &str) {
    let handle = app.clone();
    let label = label.to_owned();
    let _ = app.run_on_main_thread(move || {
        close_panel(&handle, &label);
    });
}

/// Gives an open bar panel the keyboard, or hands it back when it closes.
/// Layer surfaces take keys only on demand, so the app underneath keeps
/// focus until the user reaches for the panel.
pub(super) fn take_keyboard(app: &AppHandle, label: &str, open: bool) {
    let Some(window) = app.get_webview_window(label) else {
        return;
    };
    let mode = if open {
        crate::layer_shell::keyboard_while(
            Role::Bar {
                edge: Edge::Top,
                height: 0,
            },
            true,
        )
    } else {
        Keyboard::None
    };
    let _ = app.run_on_main_thread(move || {
        if let Ok(gtk) = window.gtk_window() {
            crate::layer_shell::set_keyboard(&gtk, mode);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor(id: &str, x: f64, y: f64) -> Monitor {
        Monitor {
            id: id.into(),
            x,
            y,
            width: 1920.0,
            height: 1080.0,
            scale: 1.0,
        }
    }

    #[test]
    fn displays_turn_into_bottom_left_frames_with_the_first_as_primary() {
        let (areas, top) =
            display_areas(&[monitor("DP-1", 0.0, 0.0), monitor("HDMI-A-1", 1920.0, 0.0)]);
        assert_eq!(top, 1080.0);
        assert!(areas[0].primary && !areas[1].primary);
        assert_eq!(areas[1].full.x, 1920.0);
        assert_eq!(areas[0].full.y, 0.0);
        assert_eq!(areas[0].notch_height, 0.0);
    }

    #[test]
    fn a_display_below_another_sits_lower_in_the_shared_frame() {
        let (areas, top) =
            display_areas(&[monitor("DP-1", 0.0, 0.0), monitor("DP-2", 0.0, 1080.0)]);
        assert_eq!(top, 2160.0);
        assert_eq!(areas[0].full.y, 1080.0);
        assert_eq!(areas[1].full.y, 0.0);
    }

    #[test]
    fn a_bar_keeps_its_reserved_height_clear_or_else_its_own() {
        let frame = Frame {
            x: 0.0,
            y: 0.0,
            width: 1920.0,
            height: 31.4,
        };
        let reserved = Reservation {
            top: Some(40),
            ..Reservation::default()
        };
        assert_eq!(exclusive_height(reserved, frame), 40);
        assert_eq!(exclusive_height(Reservation::default(), frame), 32);
    }

    #[test]
    fn every_display_gets_a_bar_when_the_bar_is_on() {
        let (areas, top) =
            display_areas(&[monitor("DP-1", 0.0, 0.0), monitor("DP-2", 1920.0, 0.0)]);
        let saved = BarSettings {
            enabled: true,
            ..BarSettings::default()
        };
        let bars = screens::plan(areas, top, &saved, false, |_, _, _| None);
        let labels: Vec<String> = bars
            .iter()
            .map(|screen| label_for(&screen.display))
            .filter(|label| display_label_is_bar(label))
            .collect();
        assert_eq!(labels.len(), 2);
    }
}
