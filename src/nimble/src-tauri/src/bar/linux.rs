//! The Linux bar backend: one layer-shell surface along an edge of each
//! display on Wayland desktops that offer layer-shell (Sway, Hyprland, KDE):
//! the top for a top bar, or the left or right side for a rail.
//!
//! The compositor places each bar from its anchors and keeps its height, or a
//! rail's width, clear of other windows through the exclusive zone, so
//! nothing here moves windows.
//! Bars sit on the Top layer, which fullscreen apps cover.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use tauri::{
    AppHandle, Emitter, Listener, LogicalSize, Manager, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

use super::ai_usage;
use super::island::{Drawn, Fit, fitted_island_frame, fresh_fit};
use super::layer_edge::{self, exclusive_zone, surface};
use super::layout::Frame;
use super::panels::{OpenPanel, PanelId};
use super::placement;
use super::registry::{PanelState, State, commit_detail, label_for};
use super::screens::{self, Screen};
use super::settings::{self, BarSettings};
use super::window::DisplayArea;
use crate::layer_shell::{Edge, Keyboard, Role, plan};

pub(super) const STATE_CHANGED: &str = "bar://state-changed";
/// How often display and scale changes are checked.
const WATCH: std::time::Duration = std::time::Duration::from_secs(1);

/// One display as GDK reports it, in logical pixels with a top-left origin.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Monitor {
    pub id: String,
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// Read only by comparison, so a rescale rebuilds the bars.
    #[allow(dead_code)]
    pub scale: f64,
    pub primary: bool,
}

struct Bar {
    window: WebviewWindow,
    monitor: usize,
    /// The edge the surface is anchored to and the space it reserves there.
    edge: Edge,
    height: i32,
    /// The bar's own frame and its display's visible area, which place panels.
    closed: Frame,
    visible: Frame,
    full: Frame,
    /// The reserved strip, the closed bar's only clickable part.
    strip: Frame,
    /// The parts of the strip the page drew, `(left, right)` in points; the
    /// rest of the strip lets clicks through. Empty when all of it takes them.
    parts: Vec<(f64, f64)>,
    open: Option<Frame>,
    island: bool,
    drawn: Option<Drawn>,
}

impl Bar {
    /// Where the closed bar takes clicks.
    fn clicks(&self) -> Vec<Frame> {
        layer_edge::drawn(self.strip, self.closed, &self.parts)
    }

    fn rested(&mut self) -> Rested {
        self.open = None;
        self.drawn = None;
        Rested {
            window: self.window.clone(),
            surface: surface(self.full, self.edge, &[self.closed]),
            clicks: self.clicks(),
        }
    }
}

struct Rested {
    window: WebviewWindow,
    surface: Frame,
    clicks: Vec<Frame>,
}

impl Rested {
    fn apply(&self) {
        let size = LogicalSize::new(self.surface.width, self.surface.height);
        let _ = self.window.set_size(size);
        if let Ok(gtk) = self.window.gtk_window() {
            let input = input_rects(self.surface, &self.clicks, None);
            crate::layer_shell::set_input_region(&gtk, &input);
            crate::layer_shell::set_layer(&gtk, crate::layer_shell::Layer::Top);
        }
    }
}

thread_local! {
    static BARS: RefCell<BTreeMap<String, Bar>> = const { RefCell::new(BTreeMap::new()) };
}

/// The displays in the shared bar code's bottom-left origin.
pub(super) fn display_areas(monitors: &[Monitor]) -> (Vec<DisplayArea>, f64) {
    let top = monitors
        .iter()
        .map(|monitor| monitor.y + monitor.height)
        .fold(0.0, f64::max);
    let areas = monitors
        .iter()
        .map(|monitor| {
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
                primary: monitor.primary,
                full_screen: false,
                built_in: super::bar_presets::is_built_in_connector(&monitor.id),
            }
        })
        .collect();
    (areas, top)
}

/// For desktops whose bars run only along the top edge, such as GNOME's: a
/// rail saved on a Mac (or by hand) shows as capsules there instead of
/// reserving a whole side.
pub(super) fn top_only(saved: &BarSettings) -> BarSettings {
    screens::top_only(saved)
}

/// What to do with a display's bar surface.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Surface {
    Keep,
    /// The display moved in GDK's list; point the surface at its new index.
    Move,
    Create,
}

pub(super) fn surface_for(existing: Option<usize>, monitor: usize) -> Surface {
    match existing {
        Some(index) if index == monitor => Surface::Keep,
        Some(_) => Surface::Move,
        None => Surface::Create,
    }
}

/// Where the bar takes clicks: the bar itself and any open panel. The rest of
/// the surface lets clicks through to the windows beneath.
pub(super) fn input_rects(
    surface: Frame,
    closed: &[Frame],
    panel: Option<Frame>,
) -> Vec<(i32, i32, i32, i32)> {
    closed
        .iter()
        .copied()
        .chain(panel)
        .map(|frame| layer_edge::local(surface, frame))
        .collect()
}

pub(super) fn island_input(
    surface: Frame,
    closed: &[Frame],
    panel: Frame,
    drawn: Option<&Drawn>,
    session: u64,
) -> Vec<(i32, i32, i32, i32)> {
    #[allow(clippy::cast_possible_truncation)]
    let point = |value: f64| value.round() as i32;
    let mut rects = input_rects(surface, closed, None);
    if let Some(drawn) = drawn {
        rects.extend(drawn.rects.iter().map(|part| {
            (
                point(part.x),
                point(part.y),
                point(part.width),
                point(part.height),
            )
        }));
    }
    if drawn.is_none_or(|drawn| drawn.session != session) {
        rects.push(layer_edge::local(surface, panel));
    }
    rects
}

fn named_by_compositor(mut monitors: Vec<Monitor>) -> Vec<Monitor> {
    static NAMED: Mutex<Option<(Vec<Monitor>, Vec<Monitor>)>> = Mutex::new(None);
    if !crate::wayland::ready() {
        return monitors;
    }
    let mut cache = NAMED.lock().unwrap_or_else(|p| p.into_inner());
    if let Some((seen, named)) = cache.as_ref()
        && *seen == monitors
    {
        return named.clone();
    }
    let seen = monitors.clone();
    let Some(displays) = crate::wayland::compositor().and_then(|found| found.displays().ok())
    else {
        return monitors;
    };
    let matched = name_monitors(&mut monitors, &displays);
    if matched {
        *cache = Some((seen, monitors.clone()));
    }
    monitors
}

fn name_monitors(monitors: &mut [Monitor], displays: &[crate::wayland::model::Display]) -> bool {
    let corner = |x: f64, y: f64| (x.round() as i32, y.round() as i32);
    let mut all = true;
    for monitor in monitors {
        let found = displays
            .iter()
            .find(|display| (display.frame.x, display.frame.y) == corner(monitor.x, monitor.y));
        match found {
            Some(display) => {
                monitor.id.clone_from(&display.id);
                monitor.primary = display.primary;
            }
            None => all = false,
        }
    }
    all
}

fn monitors(app: &AppHandle) -> Vec<Monitor> {
    let found = app
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .enumerate()
        .map(|(index, monitor)| {
            let scale = monitor.scale_factor();
            let at = monitor.position().to_logical::<f64>(scale);
            let size = monitor.size().to_logical::<f64>(scale);
            let name = monitor
                .name()
                .cloned()
                .unwrap_or_else(|| format!("Display {}", index + 1));
            Monitor {
                id: name.clone(),
                name,
                x: at.x,
                y: at.y,
                width: size.width,
                height: size.height,
                scale,
                primary: index == 0,
            }
        })
        .collect();
    named_by_compositor(found)
}

fn screens(
    app: &AppHandle,
    saved: &BarSettings,
    ai_configured: bool,
) -> (Vec<(usize, Screen)>, f64) {
    let found = monitors(app);
    let (areas, top) = display_areas(&found);
    let planned = screens::plan(areas, top, saved, ai_configured, |_, _, _| None);
    // A rail keeps its Workspaces in a tab along the top, as on X11, unless
    // that display has no Workspaces to show.
    let planned = {
        let state = app.state::<State>();
        let registry = state.registry.lock().unwrap_or_else(|p| p.into_inner());
        screens::without_empty_tabs(planned, &registry.workspaces)
    };
    let bars = planned
        .into_iter()
        .filter_map(|screen| {
            let index = found
                .iter()
                .position(|monitor| monitor.id == screen.display.id)?;
            Some((index, screen))
        })
        .collect();
    (bars, top)
}

/// The connected displays for Settings: id, name and whether it has a notch.
pub(super) fn desk(app: &AppHandle) -> Option<super::registry::Desk> {
    let (areas, desktop_top) = display_areas(&monitors(app));
    Some(super::registry::Desk {
        areas,
        desktop_top,
        top_only: false,
    })
}

pub(super) fn connected(app: &AppHandle) -> Vec<(String, String, bool)> {
    labelled(&monitors(app))
}

fn labelled(monitors: &[Monitor]) -> Vec<(String, String, bool)> {
    let named = |name: &str| monitors.iter().filter(|other| other.name == name).count();
    monitors
        .iter()
        .map(|monitor| {
            let Monitor { id, name, .. } = monitor;
            let label = if id != name && named(name) > 1 {
                format!("{name} ({id})")
            } else {
                name.clone()
            };
            (id.clone(), label, false)
        })
        .collect()
}

fn create(
    app: &AppHandle,
    label: &str,
    monitor: usize,
    (edge, height): (Edge, i32),
    size: LogicalSize<f64>,
) -> Option<WebviewWindow> {
    // Its own size across its edge from the start: a fixed-size window's
    // size request is its minimum, which the settled bar must not exceed.
    let across = match edge {
        Edge::Top | Edge::Bottom => (1.0, size.height.max(1.0)),
        Edge::Left | Edge::Right => (size.width.max(1.0), 1.0),
    };
    let window =
        WebviewWindowBuilder::new(app, label, WebviewUrl::App("index.html?window=bar".into()))
            .title("Workspace bar")
            .transparent(true)
            .decorations(false)
            .shadow(false)
            .resizable(false)
            .skip_taskbar(true)
            .focused(false)
            .inner_size(across.0, across.1)
            .visible(false)
            .build()
            .ok()?;
    let bar = plan(Role::Bar { edge, height });
    let layered = window
        .gtk_window()
        .is_ok_and(|gtk| crate::layer_shell::setup(&gtk, bar, Some(monitor)));
    if let Ok(gtk) = window.gtk_window() {
        crate::layer_shell::map_then_settle(&gtk, bar.anchors, bar.exclusive_zone);
    }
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
    let (wanted, desktop_top) = if saved.enabled && crate::layer_shell::available().is_ok() {
        screens(app, saved, ai_configured)
    } else {
        (Vec::new(), 0.0)
    };
    let mut previous = BARS.with_borrow_mut(std::mem::take);
    let mut next = BTreeMap::new();
    for (monitor, screen) in wanted {
        let label = label_for(&screen.display);
        let (frame, visible, full) = (screen.frame, screen.visible, screen.full);
        let (edge, height) = exclusive_zone(screen.reservation, full, desktop_top, frame);
        let strip = layer_edge::strip(full, frame, edge, height);
        let resting = surface(full, edge, &[frame]);
        let size = LogicalSize::new(resting.width, resting.height);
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
        let existing = previous.remove(&label);
        let bar = match surface_for(existing.as_ref().map(|bar| bar.monitor), monitor) {
            Surface::Keep => existing,
            Surface::Move => existing.map(|mut bar| {
                // The label stays with the display, so the surface follows it.
                if let Ok(gtk) = bar.window.gtk_window() {
                    crate::layer_shell::set_monitor(&gtk, Some(monitor));
                }
                bar.monitor = monitor;
                bar
            }),
            Surface::Create => {
                create(app, &label, monitor, (edge, height), size).map(|window| Bar {
                    window,
                    monitor,
                    edge,
                    height,
                    closed: frame,
                    visible,
                    full,
                    strip,
                    parts: Vec::new(),
                    open: None,
                    island: false,
                    drawn: None,
                })
            }
        };
        let Some(mut bar) = bar else {
            forget(app, &label);
            continue;
        };
        let moved = bar.closed != frame || bar.visible != visible || bar.full != full;
        bar.closed = frame;
        bar.visible = visible;
        bar.full = full;
        bar.strip = strip;
        if (changed || moved) && close_panel(app, &label) {
            bar.rested().apply();
        }
        if bar.edge != edge {
            // A new preset moved the bar to another edge of its display.
            bar.edge = edge;
            if let Ok(gtk) = bar.window.gtk_window() {
                crate::layer_shell::set_anchors(&gtk, plan(Role::Bar { edge, height }).anchors);
            }
        }
        if bar.height != height {
            bar.height = height;
            if let Ok(gtk) = bar.window.gtk_window() {
                crate::layer_shell::set_exclusive_zone(&gtk, height);
            }
        }
        // Shown before sizing: a layer surface sized while hidden is never
        // painted, so the compositor never maps it.
        if !bar.window.is_visible().unwrap_or(false) {
            let _ = bar.window.show();
        }
        let _ = bar.window.set_size(size);
        // After showing: GTK keeps the input shape once the surface exists.
        if let Ok(gtk) = bar.window.gtk_window() {
            crate::layer_shell::set_input_region(&gtk, &input_rects(resting, &bar.clicks(), None));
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

/// Rebuilds the bars from the saved settings, as when a rail's Workspace tab
/// appears or goes because Workspaces moved between displays.
pub(super) fn apply(app: &AppHandle) {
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
        if crate::bar::bar_presets::touches_bar(payload["file"].as_str()) {
            apply(&handle);
        }
    });
    watch(app.clone());
    apply(app);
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
    let (room, session, rows, switching) = {
        let registry = state.registry.lock().unwrap_or_else(|p| p.into_inner());
        let panel = registry
            .panels
            .get(label)
            .filter(|panel| panel.interactive())
            .ok_or("This window has no visible Workspace bar.")?;
        if id == PanelId::Overview && !registry.workspaces.managing {
            return Err("Window management is off.".into());
        }
        super::opt_in::check_panel(&panel.display, id)?;
        let rows = registry
            .workspaces
            .rows
            .iter()
            .map(|row| row.display_id.as_deref())
            .collect::<BTreeSet<_>>()
            .len();
        (
            placement::Room::of(&panel.display),
            registry.revision + 1,
            rows,
            registry.details.get(label).is_some(),
        )
    };
    let (window, edge, full, closed, visible, strip, previous) = BARS
        .with_borrow(|bars| {
            let bar = bars.get(label)?;
            Some((
                bar.window.clone(),
                bar.edge,
                bar.full,
                bar.closed,
                bar.visible,
                bar.clicks(),
                bar.open,
            ))
        })
        .ok_or("This window has no visible Workspace bar.")?;
    let fitted = super::x11::lock(&super::x11::FITTED).get(&id).copied();
    let (panel, detail) = placement::detail_frame(closed, visible, room, id, session, rows, fitted);
    let panel = match previous {
        Some(previous) if room.island && switching => placement::switching_frame(previous, panel),
        _ => panel,
    };
    let drawn = BARS.with_borrow_mut(|bars| {
        let bar = bars.get_mut(label)?;
        bar.open = Some(panel);
        bar.island = room.island;
        if !switching {
            bar.drawn = None;
        }
        bar.drawn.clone()
    });
    // The surface grows away from its edge to hold the panel.
    let open = surface(full, edge, &[closed, panel]);
    let _ = window.set_size(LogicalSize::new(open.width, open.height));
    if let Ok(gtk) = window.gtk_window() {
        let input = if room.island {
            island_input(open, &strip, panel, drawn.as_ref(), session)
        } else {
            input_rects(open, &strip, Some(panel))
        };
        crate::layer_shell::set_input_region(&gtk, &input);
        // Above the click-away surface, which shares the Top layer.
        crate::layer_shell::set_layer(&gtk, crate::layer_shell::Layer::Overlay);
    }
    commit_detail(&state.registry, label, detail, |_| {});
    super::x11::send_readings(app, label, id);
    if !hover {
        take_keyboard(app, label, true);
    }
    // Only a clicked panel holds the keyboard and waits for a click away. A
    // hover panel closes when the pointer leaves, and must not catch the next
    // click meant for a window.
    if !hover {
        let handle = app.clone();
        let owner = label.to_owned();
        crate::layer_shell::show_click_away_everywhere(
            label,
            crate::layer_shell::Layer::Top,
            move || {
                close_panel(&handle, &owner);
            },
        );
    }
    emit_snapshot(app, label);
    Ok(())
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
    super::x11::refresh_system_detail(app);
    crate::layer_shell::hide_click_away_everywhere(label);
    let rested = BARS.with_borrow_mut(|bars| bars.get_mut(label).map(Bar::rested));
    if let Some(rested) = rested {
        rested.apply();
    }
    take_keyboard(app, label, false);
    emit_snapshot(app, label);
    true
}

pub(super) fn fit_panel(
    app: &AppHandle,
    label: &str,
    session: u64,
    fit: Fit,
) -> Result<(), String> {
    if !fit.height.is_finite() {
        return Err("The panel height must be a number.".into());
    }
    let handle = app.clone();
    let label = label.to_owned();
    app.run_on_main_thread(move || {
        let state = handle.state::<State>();
        let (room, open, rows) = {
            let registry = state.registry.lock().unwrap_or_else(|p| p.into_inner());
            let (Some(open), Some(panel)) = (
                registry.details.get_session(&label, session).cloned(),
                registry.panels.get(&label),
            ) else {
                return;
            };
            (
                placement::Room::of(&panel.display),
                open,
                super::x11::workspace_rows(&registry),
            )
        };
        if !fresh_fit(&label, session, fit.seq) {
            return;
        }
        super::x11::lock(&super::x11::FITTED).insert(open.id, fit.height);
        let placed = BARS.with_borrow_mut(|bars| {
            let bar = bars.get_mut(&label)?;
            let (panel, detail) = placement::detail_frame(
                bar.closed,
                bar.visible,
                room,
                open.id,
                open.session,
                rows,
                Some(fit.height),
            );
            let panel = if room.island {
                fitted_island_frame(bar.open, panel, fit.phase)
            } else {
                panel
            };
            bar.open = Some(panel);
            let detail = OpenPanel {
                overview: open.overview.clone(),
                ..detail
            };
            let surface = surface(bar.full, bar.edge, &[bar.closed, panel]);
            let input = if room.island {
                island_input(surface, &bar.clicks(), panel, bar.drawn.as_ref(), session)
            } else {
                input_rects(surface, &bar.clicks(), Some(panel))
            };
            Some((bar.window.clone(), surface, input, detail))
        });
        let Some((window, surface, input, detail)) = placed else {
            return;
        };
        let _ = window.set_size(LogicalSize::new(surface.width, surface.height));
        if let Ok(gtk) = window.gtk_window() {
            crate::layer_shell::set_input_region(&gtk, &input);
        }
        if detail != open {
            commit_detail(&state.registry, &label, detail, |_| {});
            emit_snapshot(&handle, &label);
        }
    })
    .map_err(|error| error.to_string())
}

pub(super) fn place_drawn(app: &AppHandle, label: &str, drawn: Drawn) -> Result<(), String> {
    let handle = app.clone();
    let label = label.to_owned();
    app.run_on_main_thread(move || {
        let current = handle
            .state::<State>()
            .registry
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .details
            .get_session(&label, drawn.session)
            .is_some();
        if !current {
            return;
        }
        BARS.with_borrow_mut(|bars| {
            let Some(bar) = bars.get_mut(&label).filter(|bar| bar.island) else {
                return;
            };
            let Some(panel) = bar.open else {
                return;
            };
            let session = drawn.session;
            bar.drawn = Some(drawn);
            let surface = surface(bar.full, bar.edge, &[bar.closed, panel]);
            if let Ok(gtk) = bar.window.gtk_window() {
                crate::layer_shell::set_input_region(
                    &gtk,
                    &island_input(surface, &bar.clicks(), panel, bar.drawn.as_ref(), session),
                );
            }
        });
    })
    .map_err(|error| error.to_string())
}

/// The page reports the parts of its bar it drew, so the strip beside a pill
/// or between islands lets clicks through to the windows beneath.
pub(super) fn place_parts(
    app: &AppHandle,
    label: &str,
    parts: Vec<(f64, f64)>,
) -> Result<(), String> {
    let handle = app.clone();
    let label = label.to_owned();
    app.run_on_main_thread(move || {
        let open = {
            let state = handle.state::<State>();
            let registry = state.registry.lock().unwrap_or_else(|p| p.into_inner());
            registry.details.get(&label).is_some()
        };
        BARS.with_borrow_mut(|bars| {
            let Some(bar) = bars.get_mut(&label) else {
                return;
            };
            if bar.parts == parts {
                return;
            }
            bar.parts = parts;
            if !open && let Ok(gtk) = bar.window.gtk_window() {
                let resting = surface(bar.full, bar.edge, &[bar.closed]);
                crate::layer_shell::set_input_region(
                    &gtk,
                    &input_rects(resting, &bar.clicks(), None),
                );
            }
        });
    })
    .map_err(|error| error.to_string())
}

/// A bar that loses the keyboard has been clicked away from.
pub(super) fn on_focus_lost(app: &AppHandle, label: &str) {
    let handle = app.clone();
    let label = label.to_owned();
    let _ = app.run_on_main_thread(move || {
        close_panel(&handle, &label);
    });
}

/// The desktop tests read which bars show and whether a panel is open.
#[cfg(feature = "desktop-tests")]
pub(super) fn probe_state(app: &AppHandle) -> serde_json::Value {
    let state = app.state::<State>();
    let registry = state.registry.lock().unwrap_or_else(|p| p.into_inner());
    let bars: Vec<&String> = registry.panels.keys().collect();
    let open: Vec<&String> = registry
        .panels
        .keys()
        .filter(|label| registry.details.get(label).is_some())
        .collect();
    serde_json::json!({
        "bars": bars,
        "open": open,
        "frontApp": registry.front_app.as_ref().map(|app| &app.name),
    })
}

/// Closes the open panel on the first bar, as Escape in it would.
#[cfg(feature = "desktop-tests")]
pub(super) fn probe_close_panel(app: &AppHandle) {
    if let Some(label) = BARS.with_borrow(|bars| bars.keys().next().cloned()) {
        close_panel(app, &label);
    }
}

/// Opens a panel on the first bar, as a click on it would.
#[cfg(feature = "desktop-tests")]
pub(super) fn probe_open_panel(app: &AppHandle, id: PanelId) -> Result<(), String> {
    let label = BARS
        .with_borrow(|bars| bars.keys().next().cloned())
        .ok_or("No Workspace bar is open.")?;
    open_panel(app, &label, id, false)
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
    use super::super::layout::Layout;
    use super::super::registry::display_label_is_bar;
    use super::*;

    fn monitor(id: &str, x: f64, y: f64) -> Monitor {
        Monitor {
            id: id.into(),
            name: id.into(),
            x,
            y,
            width: 1920.0,
            height: 1080.0,
            scale: 1.0,
            primary: (x, y) == (0.0, 0.0),
        }
    }

    #[test]
    fn bars_use_the_compositors_display_ids_so_equal_models_stay_apart() {
        use crate::wayland::model::{Display, Frame};
        let display = |id: &str, x: i32, primary: bool| Display {
            id: id.into(),
            frame: Frame {
                x,
                y: 0,
                width: 1920,
                height: 1080,
            },
            primary,
            ..Display::default()
        };
        let mut found = [monitor("U2723", 1920.0, 0.0), monitor("U2723", 0.0, 0.0)];
        let displays = [display("DP-1", 0, true), display("DP-2", 1920, false)];
        assert!(name_monitors(&mut found, &displays));
        assert_eq!((found[0].id.as_str(), found[0].primary), ("DP-2", false));
        assert_eq!((found[1].id.as_str(), found[1].primary), ("DP-1", true));
        assert!(!name_monitors(&mut found, &displays[..1]));
        let labels = |found: &[Monitor]| {
            labelled(found)
                .into_iter()
                .map(|(id, label, _)| format!("{id}: {label}"))
                .collect::<Vec<_>>()
        };
        assert_eq!(labels(&found), ["DP-2: U2723 (DP-2)", "DP-1: U2723 (DP-1)"]);
        assert_eq!(labels(&found[1..]), ["DP-1: U2723"]);
    }

    #[test]
    fn a_bar_saved_under_its_model_is_found_under_its_connector() {
        let saved: BarSettings = serde_json::from_value(serde_json::json!({
            "displays": { "U2723": { "name": "U2723" } }
        }))
        .unwrap();
        let mut found = monitor("U2723", 0.0, 0.0);
        found.id = "DP-1".into();
        assert_eq!(saved.saved_key("DP-1", &labelled(&[found])), Some("U2723"));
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

    /// The zone each bar reserves on `monitors` with `saved`, in display order.
    fn zones(monitors: &[Monitor], saved: BarSettings) -> Vec<(Edge, i32)> {
        let (areas, top) = display_areas(monitors);
        let saved = BarSettings {
            enabled: true,
            ..saved
        };
        screens::plan(areas, top, &saved, false, |_, _, _| None)
            .iter()
            .filter(|screen| display_label_is_bar(&label_for(&screen.display)))
            .map(|screen| exclusive_zone(screen.reservation, screen.full, top, screen.frame))
            .collect()
    }

    #[test]
    fn a_display_below_another_reserves_only_its_own_bar() {
        let mut top_bars = BarSettings::default();
        top_bars.rules.external = "monolith".into();
        let zones = zones(
            &[monitor("DP-1", 0.0, 0.0), monitor("DP-2", 0.0, 1080.0)],
            top_bars,
        );
        assert_eq!(zones.len(), 2);
        assert_eq!(zones[0], zones[1]);
        let (edge, height) = zones[1];
        assert_eq!(edge, Edge::Top);
        assert!(height > 0 && height < 100, "{zones:?}");
    }

    #[test]
    fn side_by_side_displays_get_outer_rails_that_reserve_their_own_sides() {
        let mut rails = BarSettings::default();
        rails.rules.external = "monolith:outer".into();
        let zones = zones(
            &[monitor("DP-1", 0.0, 0.0), monitor("DP-2", 1920.0, 0.0)],
            rails,
        );
        assert_eq!(zones, [(Edge::Left, 64), (Edge::Right, 64)]);
    }

    #[test]
    fn a_lone_headless_output_takes_the_top_by_default_and_the_left_for_an_outer_rail() {
        let headless = || vec![monitor("HEADLESS-1", 0.0, 0.0)];
        let (edge, _) = zones(&headless(), BarSettings::default())[0];
        assert_eq!(
            edge,
            Edge::Top,
            "every kind of display starts with Monolith"
        );
        let mut rails = BarSettings::default();
        rails.rules.external = "monolith:outer".into();
        assert_eq!(zones(&headless(), rails), [(Edge::Left, 64)]);
    }

    #[test]
    fn the_closed_bar_takes_clicks_only_on_its_reserved_row_not_its_shadow() {
        let full = Frame {
            x: 0.0,
            y: 0.0,
            width: 1920.0,
            height: 1080.0,
        };
        // A capsule row of 46 with 24 of shadow below it.
        let frame = Frame {
            x: 0.0,
            y: 1010.0,
            width: 1920.0,
            height: 70.0,
        };
        let strip = layer_edge::strip(full, frame, Edge::Top, 46);
        let resting = surface(full, Edge::Top, &[frame]);
        assert_eq!(input_rects(resting, &[strip], None), vec![(0, 0, 1920, 46)]);
        let pill = layer_edge::drawn(strip, frame, &[(760.0, 1160.0)]);
        assert_eq!(
            input_rects(resting, &pill, None),
            vec![(760, 0, 400, 46)],
            "beside a pill the strip lets clicks through"
        );
    }

    #[test]
    fn a_bar_follows_its_display_to_a_new_index_instead_of_being_lost() {
        assert_eq!(surface_for(Some(1), 1), Surface::Keep);
        assert_eq!(surface_for(Some(1), 0), Surface::Move);
        assert_eq!(surface_for(None, 0), Surface::Create);
    }

    #[test]
    fn rails_saved_elsewhere_become_bars_along_the_top() {
        let mut saved = BarSettings::default();
        saved.displays.insert(
            "DP-1".into(),
            settings::DisplaySettings {
                position: Some("left".into()),
                ..settings::DisplaySettings::default()
            },
        );
        let (areas, desktop) = display_areas(&[monitor("DP-1", 0.0, 0.0)]);
        let bars = screens::plan(
            areas,
            desktop,
            &BarSettings {
                enabled: true,
                ..top_only(&saved)
            },
            false,
            |_, _, _| None,
        );
        assert!(!bars.is_empty());
        assert!(bars.iter().all(|screen| screen.frame.height < 200.0));
        assert!(
            bars.iter().all(
                |screen| !Layout::from_name(screen.display.layout).is_some_and(Layout::is_rail)
            )
        );
    }

    #[test]
    fn the_bar_takes_clicks_only_on_itself_and_its_open_panel() {
        let full = Frame {
            x: 0.0,
            y: 0.0,
            width: 1920.0,
            height: 1080.0,
        };
        let bar = Frame {
            x: 600.0,
            y: 1040.0,
            width: 720.0,
            height: 40.0,
        };
        let panel = Frame {
            x: 900.0,
            y: 640.0,
            width: 320.0,
            height: 400.0,
        };
        assert_eq!(input_rects(full, &[bar], None), vec![(600, 0, 720, 40)]);
        assert_eq!(
            input_rects(full, &[bar], Some(panel)),
            vec![(600, 0, 720, 40), (900, 40, 320, 400)]
        );
    }

    #[test]
    fn a_hovered_island_takes_clicks_only_where_it_draws() {
        let surface = Frame {
            x: 0.0,
            y: 360.0,
            width: 1920.0,
            height: 720.0,
        };
        let row = Frame {
            x: 671.0,
            y: 1030.0,
            width: 578.0,
            height: 42.0,
        };
        let open = Frame {
            x: 0.0,
            y: 360.0,
            width: 1920.0,
            height: 720.0,
        };
        let clock = |session| Drawn {
            session,
            rects: vec![super::super::island::DrawnRect {
                x: 804.0,
                y: 50.0,
                width: 312.0,
                height: 360.0,
            }],
        };
        let takes = |rects: &[(i32, i32, i32, i32)], (x, y): (i32, i32)| {
            rects.iter().any(|&(left, top, width, height)| {
                (left..left + width).contains(&x) && (top..top + height).contains(&y)
            })
        };
        let settled = island_input(surface, &[row], open, Some(&clock(2)), 2);
        assert!(!takes(&settled, (100, 150)), "far from the Clock");
        assert!(takes(&settled, (960, 200)), "on the Clock");
        assert!(takes(&settled, (700, 20)), "on the island's row");
        let switching = island_input(surface, &[row], open, Some(&clock(1)), 2);
        assert!(
            takes(&switching, (100, 150)),
            "until the page draws the new details, the grown surface takes clicks"
        );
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
