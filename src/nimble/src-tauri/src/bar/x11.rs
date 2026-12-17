pub(super) mod geometry;
mod keyboard;
mod server;
mod watch;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, RwLock};
use std::time::Duration;

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use tauri::{
    AppHandle, Emitter, Listener, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

use self::geometry::{
    Shape, area_for_bar, clamp_to, scale_reservation, strut_for, takes_click, to_bounds, to_frame,
    union,
};
pub(super) use self::server::lock;
use self::server::{Connected, View, with_connection};
use super::island::{Drawn, Fit, fitted_island_frame, fresh_fit};
use super::layout::{self, Frame, Reservation};
use super::notice::LayoutNotice;
use super::panels::{OpenPanel, PanelId};
use super::placement::{Room, switching_frame};
use super::registry::{
    PanelState, State, combine, commit_detail, keyboard_sibling, label_for, pass_start,
    reservations,
};
use super::screens::{self, Screen};
use super::settings::{self, BarSettings};
use super::window::{BarWindows, DisplayArea, Level, Support};
use super::wing::Presentation;
use super::{ai_usage, front_app, system};
use crate::tiling::Rect;
use crate::x11_displays::Strut;

pub(super) const STATE_CHANGED: &str = "bar://state-changed";
pub(super) const LAYOUT_CHANGED: &str = "bar://layout-changed";
const PARKED: &str = "bar://parked";
static WING_PRESENTATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub(super) const SUPPORT: Support = Support {
    shows_bar: true,
    reserves_space: true,
    notch: false,
    menu_bar: false,
};

pub(crate) fn available() -> bool {
    offered(
        crate::workspace::is_wayland_session(),
        std::env::var("DISPLAY").is_ok_and(|display| !display.is_empty()),
    )
}

pub(super) const fn offered(wayland_session: bool, display: bool) -> bool {
    display && !wayland_session
}

struct Bar {
    window: WebviewWindow,
    xid: u32,
    frame: Option<Frame>,
    shown: bool,
    strut: Option<Strut>,
    closed: Option<Frame>,
    visible: Option<Frame>,
    desktop_height: i32,
    scale: f64,
    wing_limit: Option<Frame>,
    wing_width: Option<f64>,
    want: Option<(Rect, Vec<Rect>)>,
    refused: Option<Rect>,
    painted: Option<Option<Vec<Rect>>>,
    card_start: Option<f64>,
    island: bool,
    drawn: Option<Drawn>,
    layout: layout::Layout,
    bench_expanded: bool,
    notice_expanded: bool,
    notice_card: Option<super::appbar::NoticeCard>,
    tab: Option<(f64, f64, f64)>,
    /// The parts of a top or bottom bar the page drew, `(left, right)` in
    /// points; the row beside them lets clicks through.
    parts: Vec<(f64, f64)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Expansion {
    Bench,
    Notice,
}

#[derive(Default)]
struct Desktop {
    enabled: bool,
    settings: BarSettings,
    ai_configured: bool,
    closed: BTreeSet<String>,
    bars: BTreeMap<String, Bar>,
}

static DESKTOP: Mutex<Option<Desktop>> = Mutex::new(None);
static RESERVATIONS: RwLock<BTreeMap<String, Reservation>> = RwLock::new(BTreeMap::new());

fn desktop<T>(run: impl FnOnce(&mut Desktop) -> T) -> T {
    let mut slot = DESKTOP.lock().unwrap_or_else(|poison| poison.into_inner());
    run(slot.get_or_insert_with(Desktop::default))
}

pub(super) fn start(app: &AppHandle) {
    ai_usage::start(app);
    let handle = app.clone();
    app.listen_any(crate::runtime::CONFIG_CHANGED_EVENT, move |event| {
        let payload: serde_json::Value = serde_json::from_str(event.payload()).unwrap_or_default();
        if crate::bar::bar_presets::touches_bar(payload["file"].as_str()) {
            apply(&handle);
        }
    });
    apply(app);
    watch::start(app);
}

fn enabled() -> bool {
    desktop(|desktop| desktop.enabled)
}

fn hold_bars(app: &AppHandle, again: bool) {
    let _ = app.run_on_main_thread(move || {
        desktop(|desktop| {
            for bar in desktop.bars.values_mut() {
                if again {
                    bar.refused = None;
                }
                sync_native(bar);
            }
        });
    });
}

fn apply(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let saved = settings::load(&app);
        let ai_configured = ai_usage::configured(&app);
        let saved_enabled = saved.enabled;
        let changed = desktop(|desktop| {
            if desktop.enabled == saved.enabled
                && desktop.settings == saved
                && desktop.ai_configured == ai_configured
            {
                return false;
            }
            if desktop.enabled != saved.enabled {
                desktop.closed.clear();
            }
            desktop.enabled = saved.enabled;
            desktop.settings = saved;
            desktop.ai_configured = ai_configured;
            true
        });
        if changed {
            if saved_enabled {
                watch::refresh();
            }
            redraw(&app);
        }
    });
}

pub(super) fn redraw(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || reconcile(&handle));
}

fn scale(app: &AppHandle) -> f64 {
    app.primary_monitor()
        .ok()
        .flatten()
        .map_or(1.0, |monitor| monitor.scale_factor())
        .max(1.0)
}

fn is_running(pid: i32) -> bool {
    std::path::Path::new(&format!("/proc/{pid}")).exists()
}

fn update_front_app(app: &AppHandle, x: &Connected) {
    let mut current = x.front_app();
    let state = app.state::<State>();
    let known = state.registry.lock().unwrap().front_app.clone();
    if let Some(front) = current.as_mut() {
        front.icon = match known {
            Some(known) if known.pid == front.pid => known.icon,
            _ => u32::try_from(front.pid)
                .ok()
                .and_then(crate::workspace::icon_of_pid),
        };
    }
    let snapshots = {
        let mut registry = state.registry.lock().unwrap();
        let next = front_app::shown_after(
            &registry.front_app,
            current,
            std::process::id() as i32,
            is_running,
        );
        if registry.front_app == next {
            return;
        }
        registry.set_front_app(next)
    };
    for (label, snapshot) in snapshots {
        let _ = app.emit_to(label, STATE_CHANGED, snapshot);
    }
}

struct X11<'a> {
    app: &'a AppHandle,
    scale: f64,
    view: View,
}

fn xid(window: &WebviewWindow) -> Option<u32> {
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Xlib(handle) => u32::try_from(handle.window).ok(),
        RawWindowHandle::Xcb(handle) => Some(handle.window.get()),
        _ => None,
    }
}

impl BarWindows for X11<'_> {
    type Window = Bar;

    fn displays(&mut self) -> (Vec<DisplayArea>, f64) {
        let View { areas, height, .. } = &self.view;
        let frame = |bounds| to_frame(bounds, *height, self.scale);
        let areas = areas
            .iter()
            .map(|area| DisplayArea {
                id: area.id.clone(),
                name: area.id.clone(),
                full: frame(area_for_bar(area.bounds, area.clear)),
                visible: frame(area.clear),
                notch_height: 0.0,
                notch_left: 0.0,
                notch_right: 0.0,
                primary: area.primary,
                full_screen: area.fullscreen,
                built_in: super::bar_presets::is_built_in_connector(&area.id),
            })
            .collect();
        (areas, f64::from(*height) / self.scale)
    }

    fn create(&mut self, label: &str) -> Option<Bar> {
        let window = WebviewWindowBuilder::new(
            self.app,
            label,
            WebviewUrl::App("index.html?window=bar".into()),
        )
        .title("Workspace bar")
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .resizable(true)
        .theme(crate::appearance::native_theme(self.app))
        .skip_taskbar(true)
        .focused(false)
        .always_on_top(true)
        .visible_on_all_workspaces(true)
        .visible(false)
        .build()
        .ok()?;
        if let Ok(gtk_window) = window.gtk_window() {
            use gtk::prelude::{GtkWindowExt, WidgetExt};
            gtk_window.set_type_hint(gtk::gdk::WindowTypeHint::Dock);
            gtk_window.set_accept_focus(false);
            gtk_window.set_focus_on_map(false);
            gtk_window.realize();
        }
        let Some(xid) = xid(&window) else {
            let _ = window.destroy();
            return None;
        };
        keyboard::add_bar(label, xid);
        Some(Bar {
            window,
            xid,
            frame: None,
            shown: false,
            strut: None,
            closed: None,
            visible: None,
            desktop_height: self.view.height,
            scale: self.scale,
            wing_limit: None,
            wing_width: None,
            want: None,
            refused: None,
            painted: None,
            card_start: None,
            island: false,
            drawn: None,
            layout: layout::Layout::Full,
            bench_expanded: false,
            notice_expanded: false,
            notice_card: None,
            tab: None,
            parts: Vec::new(),
        })
    }

    fn place(&mut self, bar: &mut Bar, frame: Frame) {
        bar.desktop_height = self.view.height;
        bar.scale = self.scale;
        move_bar(bar, frame, None);
    }

    fn hide(&mut self, bar: &mut Bar, _animate: bool) {
        if bar.shown {
            let _ = bar.window.hide();
            bar.shown = false;
        }
    }

    fn destroy(&mut self, bar: &Bar) -> bool {
        keyboard::remove_bar(bar.window.label());
        bar.window.destroy().is_ok()
    }

    fn set_level(&mut self, _bar: &Bar, _level: Level) {}

    fn take_keyboard(&mut self, bar: &Bar) -> bool {
        keyboard::take(&bar.window, bar.window.label(), bar.xid)
    }

    fn watch_pointer(&mut self, _watch: bool) {}

    fn watch_click_away(&mut self, _label: &str) {}

    fn stop_click_away(&mut self, _label: &str) -> bool {
        false
    }

    fn set_click_through(&mut self, bar: &Bar, through: bool) {
        let _ = bar.window.set_ignore_cursor_events(through);
    }
}

fn move_bar(bar: &mut Bar, frame: Frame, panel: Option<&OpenPanel>) {
    let place = |frame| to_bounds(frame, bar.desktop_height, bar.scale);
    let room = bar
        .visible
        .zip(bar.closed)
        .map(|(visible, closed)| union(place(visible), place(closed)));
    let bounds = clamp_to(place(frame), room);
    if bar.frame != Some(frame) {
        let _ = bar.window.set_size(tauri::PhysicalSize::new(
            bounds.width.max(1) as u32,
            bounds.height.max(1) as u32,
        ));
        let _ = bar
            .window
            .set_position(tauri::PhysicalPosition::new(bounds.x, bounds.y));
        bar.frame = Some(frame);
    }
    if !bar.shown {
        let _ = bar.window.show();
        bar.shown = true;
    }
    let hits = geometry::hits(
        bounds,
        &Shape {
            layout: bar.layout,
            closed: bar.closed.map_or(bounds, place),
            scale: bar.scale,
            panel,
            card_start: bar.card_start,
            island: (bar.island && panel.is_some()).then_some(bar.drawn.as_ref()),
            bench: bar.bench_expanded,
            tab: bar.tab,
            parts: &bar.parts,
        },
    );
    bar.want = Some((bounds, hits));
    bar.refused = None;
    sync_native(bar);
}

fn resting(bar: &Bar) -> Option<Frame> {
    let closed = bar.closed?;
    Some(if bar.bench_expanded || bar.notice_expanded {
        layout::bench_frame(closed, bar.layout, bar.wing_limit)
    } else {
        closed
    })
}

fn sync_native(bar: &mut Bar) {
    if !bar.shown {
        return;
    }
    let Some((bounds, hits)) = &bar.want else {
        return;
    };
    let (window, strut, refused) = (bar.xid, bar.strut, bar.refused);
    let notice = bar.notice_card.filter(|_| bar.notice_expanded);
    let painted = (!crate::highlight::x11::composited())
        .then(|| geometry::painted(*bounds, hits, notice, bar.scale));
    let repaint = bar.painted.as_ref() != Some(&painted);
    let synced = with_connection(|x| {
        let refused = x.hold_bounds(window, *bounds, refused);
        if x.strut(window) != strut {
            x.set_strut(window, strut)?;
        }
        x.set_input_region(window, hits)?;
        if repaint {
            x.set_painted_region(window, painted.as_deref())?;
        }
        Some(refused)
    });
    if synced.is_some() {
        bar.painted = Some(painted);
    }
    bar.refused = synced.flatten();
}

fn reconcile(app: &AppHandle) {
    let (enabled, saved, ai_configured, closed, mut previous) = desktop(|desktop| {
        (
            desktop.enabled,
            desktop.settings.clone(),
            desktop.ai_configured,
            desktop.closed.clone(),
            std::mem::take(&mut desktop.bars),
        )
    });
    let scale = scale(app);
    let Some(view) = watch::view().filter(|view| !enabled || !view.areas.is_empty()) else {
        desktop(|desktop| desktop.bars = previous);
        return;
    };
    let mut backend = X11 { app, scale, view };
    let mut next = BTreeMap::new();
    let mut reserved = BTreeMap::new();
    if enabled {
        let mut screens = screens::bars(&mut backend, &saved, ai_configured, |_, _, _| None);
        if !crate::highlight::x11::composited() {
            for screen in &mut screens {
                screen.display.preset.make_solid();
            }
        }
        let screens = {
            let state = app.state::<State>();
            let registry = state.registry.lock().unwrap();
            screens::without_empty_tabs(screens, &registry.workspaces)
        };
        for Screen {
            display,
            frame,
            visible,
            wing_limit,
            reservation,
            full_screen,
            ..
        } in screens
        {
            let label = label_for(&display);
            if closed.contains(&label) {
                continue;
            }
            let shown = !full_screen;
            let reservation_px = scale_reservation(reservation, scale);
            let (own, others): (Vec<_>, Vec<_>) = backend
                .view
                .areas
                .iter()
                .partition(|area| area.id == display.id);
            let others: Vec<Rect> = others.into_iter().map(|area| area.bounds).collect();
            let strut = own.first().and_then(|area| {
                strut_for(
                    area.bounds,
                    &others,
                    (backend.view.width, backend.view.height),
                    reservation_px,
                )
            });
            let entry: &mut Reservation = reserved.entry(display.id.clone()).or_default();
            *entry = combine(*entry, reservation_px);
            let wing = wing_limit.and_then(|_| {
                let registry = app.state::<State>();
                let registry = registry.registry.lock().unwrap();
                let prior = registry.panels.get(&label);
                let existing = prior.and_then(|panel| panel.wing);
                if !shown || prior.is_some_and(|panel| panel.shown) && existing.is_some() {
                    existing
                } else {
                    Some(Presentation {
                        id: WING_PRESENTATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
                            + 1,
                        appeared: false,
                    })
                }
            });
            let panel_state = PanelState {
                display,
                shown,
                reservation,
                wing,
            };
            let previous_state = app
                .state::<State>()
                .registry
                .lock()
                .unwrap()
                .panels
                .insert(label.clone(), panel_state.clone());
            let bar = previous.remove(&label).or_else(|| backend.create(&label));
            let Some(mut bar) = bar else {
                remove_panel_state(app, &label);
                continue;
            };
            if bar.strut != strut {
                bar.strut = strut;
                with_connection(|x| x.set_strut(bar.xid, strut));
            }
            if wing_limit.is_none() {
                bar.wing_width = None;
            }
            bar.wing_limit = wing_limit;
            bar.layout = layout::Layout::from_name(panel_state.display.layout)
                .unwrap_or(layout::Layout::Full);
            let frame = wing_limit.map_or(frame, |limit| {
                layout::fit_wing(limit, bar.wing_width.unwrap_or(1.0))
            });
            let geometry_changed = bar.closed != Some(frame) || bar.visible != Some(visible);
            bar.closed = Some(frame);
            bar.visible = Some(visible);
            let open = app
                .state::<State>()
                .registry
                .lock()
                .unwrap()
                .details
                .get(&label)
                .is_some();
            if open && (geometry_changed || !shown) {
                forget_detail(app, &label);
                bar.card_start = None;
                bar.drawn = None;
                end_keyboard(app, &bar, &label);
                emit_snapshot(app, &label);
            } else if open {
                next.insert(label, bar);
                continue;
            }
            let frame = resting(&bar).unwrap_or(frame);
            super::window::show_or_hide(&mut backend, &mut bar, shown, frame, false);
            panel_state.notify_after_reconcile(
                previous_state.as_ref(),
                false,
                false,
                false,
                || emit_snapshot(app, &label),
                || {
                    system::send_current(app, &label);
                    ai_usage::send_current(app, &label);
                },
            );
            next.insert(label, bar);
        }
    }
    for (label, mut bar) in previous {
        if forget_detail(app, &label) {
            end_keyboard(app, &bar, &label);
        }
        remove_panel_state(app, &label);
        with_connection(|x| x.set_strut(bar.xid, None));
        backend.hide(&mut bar, false);
        let _ = app.emit_to(&label, PARKED, ());
        backend.destroy(&bar);
    }
    desktop(|desktop| desktop.bars = next);
    update_reservations(app, reserved);
}

pub(super) static FITTED: Mutex<BTreeMap<PanelId, f64>> = Mutex::new(BTreeMap::new());

pub(super) fn on_main<T: Send + 'static>(
    app: &AppHandle,
    run: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    let (sender, receiver) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        let _ = sender.send(run());
    })
    .map_err(|error| error.to_string())?;
    receiver
        .recv_timeout(Duration::from_secs(2))
        .map_err(|_| "The Workspace bar did not answer.".to_owned())
}

fn end_keyboard(app: &AppHandle, bar: &Bar, label: &str) {
    keyboard::end(&bar.window, label);
    let _ = app.emit_to(label, super::RESIGNED_EVENT, ());
}

pub(super) fn workspace_rows(registry: &super::registry::Registry) -> usize {
    registry
        .workspaces
        .rows
        .iter()
        .map(|row| row.display_id.as_deref())
        .collect::<BTreeSet<_>>()
        .len()
}

pub(super) fn open_detail(
    app: &AppHandle,
    label: &str,
    id: PanelId,
    hover: bool,
) -> Result<(), String> {
    let handle = app.clone();
    let label = label.to_owned();
    on_main(app, move || show_detail(&handle, &label, id, hover))?
}

pub(super) fn openable(
    app: &AppHandle,
    label: &str,
    id: PanelId,
) -> Result<(Room, u64, usize, bool), String> {
    let state = app.state::<State>();
    let registry = state.registry.lock().unwrap();
    let panel = registry
        .panels
        .get(label)
        .filter(|panel| panel.interactive())
        .ok_or("This window has no visible Workspace bar.")?;
    if id == PanelId::Overview && !registry.workspaces.managing {
        return Err("Window management is off.".into());
    }
    super::opt_in::check_panel(&panel.display, id)?;
    Ok((
        Room::of(&panel.display),
        registry.revision + 1,
        workspace_rows(&registry),
        registry.details.get(label).is_some(),
    ))
}

pub(super) fn send_readings(app: &AppHandle, label: &str, id: PanelId) {
    refresh_system_detail(app);
    if id.is_system() {
        system::catch_up_panel(app, label);
    }
    if id == PanelId::AiUsage {
        ai_usage::catch_up_panel(app, label);
    }
    emit_snapshot(app, label);
    crate::manager::bar_changed();
}

fn show_detail(app: &AppHandle, label: &str, id: PanelId, hover: bool) -> Result<(), String> {
    let (room, session, rows, switching) = openable(app, label, id)?;
    let state = app.state::<State>();
    let others: BTreeSet<String> = {
        let registry = state.registry.lock().unwrap();
        let open = registry.panels.keys();
        open.filter(|other| *other != label && registry.details.get(other).is_some())
            .cloned()
            .chain(keyboard::holder().filter(|holder| holder != label))
            .collect()
    };
    if !hover {
        let taken = desktop(|desktop| {
            let bar = desktop.bars.get(label)?;
            keyboard::take(&bar.window, label, bar.xid).then_some(())
        });
        taken.ok_or("The Workspace bar could not take the keyboard.")?;
    }
    for other in others {
        close_detail(app, &other);
    }
    let fitted = lock(&FITTED).get(&id).copied();
    let detail = desktop(|desktop| {
        let bar = desktop.bars.get_mut(label)?;
        let (frame, detail) = super::placement::detail_frame(
            bar.closed?,
            bar.visible?,
            room,
            id,
            session,
            rows,
            fitted,
        );
        let frame = match bar.frame {
            Some(current) if room.island && switching => switching_frame(current, frame),
            _ => frame,
        };
        bar.card_start = None;
        bar.island = room.island;
        if !switching {
            bar.drawn = None;
        }
        move_bar(bar, frame, Some(&detail));
        Some(detail)
    })
    .ok_or("This window has no Workspace bar.")?;
    commit_detail(&state.registry, label, detail, |_| {});
    send_readings(app, label, id);
    Ok(())
}

pub(super) fn pin_detail(app: &AppHandle, label: &str) -> Result<(), String> {
    let handle = app.clone();
    let label = label.to_owned();
    on_main(app, move || {
        let open = handle
            .state::<State>()
            .registry
            .lock()
            .unwrap()
            .details
            .get(&label)
            .is_some();
        if !open || keyboard::holder().as_ref() == Some(&label) {
            return;
        }
        desktop(|desktop| {
            if let Some(bar) = desktop.bars.get(&label) {
                keyboard::take(&bar.window, &label, bar.xid);
            }
        });
    })
}

pub(super) fn expand(
    app: &AppHandle,
    label: &str,
    expansion: Expansion,
    expanded: bool,
) -> Result<(), String> {
    change_resting(app, label, move |bar| match expansion {
        Expansion::Bench => bar.bench_expanded = expanded,
        Expansion::Notice => bar.notice_expanded = expanded,
    })
}

pub(super) fn place_tab(app: &AppHandle, label: &str, tab: (f64, f64, f64)) -> Result<(), String> {
    let (left, width, height) = tab;
    if ![left, width, height].iter().all(|value| value.is_finite()) || width <= 0.0 {
        return Err("The tab must have a size.".into());
    }
    change_resting(app, label, move |bar| bar.tab = Some(tab))
}

pub(super) fn place_notice(
    app: &AppHandle,
    label: &str,
    card: super::appbar::NoticeCard,
) -> Result<(), String> {
    change_resting(app, label, move |bar| bar.notice_card = Some(card))
}

pub(super) fn place_parts(
    app: &AppHandle,
    label: &str,
    parts: Vec<(f64, f64)>,
) -> Result<(), String> {
    change_resting(app, label, move |bar| bar.parts = parts)
}

pub(super) fn place_card(
    app: &AppHandle,
    label: &str,
    session: u64,
    start: f64,
) -> Result<(), String> {
    if !start.is_finite() {
        return Err("The panel start must be a number.".into());
    }
    let handle = app.clone();
    let label = label.to_owned();
    on_main(app, move || {
        let state = handle.state::<State>();
        let open = state
            .registry
            .lock()
            .unwrap()
            .details
            .get_session(&label, session)
            .cloned();
        let Some(open) = open else {
            return;
        };
        desktop(|desktop| {
            if let Some(bar) = desktop.bars.get_mut(&label)
                && bar.card_start != Some(start)
                && let Some(frame) = bar.frame
            {
                bar.card_start = Some(start);
                move_bar(bar, frame, Some(&open));
            }
        });
    })
}

pub(super) fn place_drawn(app: &AppHandle, label: &str, drawn: Drawn) -> Result<(), String> {
    let handle = app.clone();
    let label = label.to_owned();
    on_main(app, move || {
        let state = handle.state::<State>();
        let open = state
            .registry
            .lock()
            .unwrap()
            .details
            .get_session(&label, drawn.session)
            .cloned();
        let Some(open) = open else {
            return;
        };
        desktop(|desktop| {
            if let Some(bar) = desktop.bars.get_mut(&label)
                && bar.island
                && let Some(frame) = bar.frame
            {
                bar.drawn = Some(drawn);
                move_bar(bar, frame, Some(&open));
            }
        });
    })
}

fn change_resting(
    app: &AppHandle,
    label: &str,
    change: impl FnOnce(&mut Bar) + Send + 'static,
) -> Result<(), String> {
    let handle = app.clone();
    let label = label.to_owned();
    on_main(app, move || {
        let detail_open = handle
            .state::<State>()
            .registry
            .lock()
            .unwrap()
            .details
            .get(&label)
            .is_some();
        desktop(|desktop| {
            let Some(bar) = desktop.bars.get_mut(&label) else {
                return;
            };
            change(bar);
            if !detail_open
                && bar.shown
                && let Some(frame) = resting(bar)
            {
                move_bar(bar, frame, None);
            }
        });
    })
}

pub(super) fn announce_layout(app: &AppHandle, change: crate::tiling::LayoutChange) {
    let labels = app
        .state::<State>()
        .registry
        .lock()
        .unwrap()
        .layout_notice_targets(&change.display);
    let notice = desktop(|desktop| LayoutNotice::new(change, &desktop.settings.layout_notice));
    let Some(notice) = notice else {
        return;
    };
    for label in labels {
        let _ = app.emit_to(label, LAYOUT_CHANGED, notice.clone());
    }
}

pub(super) fn fit_detail(
    app: &AppHandle,
    label: &str,
    session: u64,
    fit: Fit,
) -> Result<(), String> {
    let height = fit.height;
    if !height.is_finite() {
        return Err("The panel height must be a number.".into());
    }
    let handle = app.clone();
    let label = label.to_owned();
    on_main(app, move || {
        let state = handle.state::<State>();
        let (room, open, rows) = {
            let registry = state.registry.lock().unwrap();
            let (Some(open), Some(panel)) = (
                registry.details.get_session(&label, session).cloned(),
                registry.panels.get(&label),
            ) else {
                return;
            };
            (Room::of(&panel.display), open, workspace_rows(&registry))
        };
        if !fresh_fit(&label, session, fit.seq) {
            return;
        }
        lock(&FITTED).insert(open.id, height);
        let detail = desktop(|desktop| {
            let bar = desktop.bars.get_mut(&label)?;
            let (frame, detail) = super::placement::detail_frame(
                bar.closed?,
                bar.visible?,
                room,
                open.id,
                open.session,
                rows,
                Some(height),
            );
            // A fit changes the size only; the Overview keeps the cards it has.
            let detail = OpenPanel {
                overview: open.overview.clone(),
                ..detail
            };
            let frame = if room.island {
                fitted_island_frame(bar.frame, frame, fit.phase)
            } else {
                frame
            };
            if detail == open {
                if room.island {
                    move_bar(bar, frame, Some(&detail));
                }
                return None;
            }
            move_bar(bar, frame, Some(&detail));
            Some(detail)
        });
        if let Some(detail) = detail {
            commit_detail(&state.registry, &label, detail, |_| {});
            emit_snapshot(&handle, &label);
        }
    })
}

pub(super) fn refresh_system_detail(app: &AppHandle) {
    let open = app
        .state::<State>()
        .registry
        .lock()
        .unwrap()
        .details
        .any_system();
    system::set_detail_open(app, open);
    super::registry::follow_opt_in(app);
}

pub(super) fn forget_detail(app: &AppHandle, label: &str) -> bool {
    let closed = app
        .state::<State>()
        .registry
        .lock()
        .unwrap()
        .details
        .close(label);
    if closed {
        refresh_system_detail(app);
    }
    closed
}

fn close_detail(app: &AppHandle, label: &str) {
    let closed = forget_detail(app, label);
    desktop(|desktop| {
        if let Some(bar) = desktop.bars.get_mut(label) {
            bar.card_start = None;
            bar.drawn = None;
            if closed
                && bar.shown
                && let Some(frame) = resting(bar)
            {
                move_bar(bar, frame, None);
            }
            end_keyboard(app, bar, label);
        }
    });
    if closed {
        emit_snapshot(app, label);
    }
}

pub(super) fn close_detail_command(app: &AppHandle, label: &str) -> Result<(), String> {
    let handle = app.clone();
    let label = label.to_owned();
    on_main(app, move || {
        if super::session::snapshot(&handle, &label).is_none() {
            return Err("This window has no Workspace bar.".to_owned());
        }
        close_detail(&handle, &label);
        Ok(())
    })?
}

pub(super) fn release(app: &AppHandle, label: &str) {
    let handle = app.clone();
    let label = label.to_owned();
    let _ = app.run_on_main_thread(move || close_detail(&handle, &label));
}

fn close_soon(app: &AppHandle, label: String) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || close_detail(&handle, &label));
}

fn pressed(app: &AppHandle, x: &Connected) {
    if !keyboard::awaits_click() {
        return;
    }
    let Some(point) = x.pointer() else {
        return;
    };
    let on_a_bar = desktop(|desktop| {
        desktop
            .bars
            .values()
            .filter(|bar| bar.shown)
            .filter_map(|bar| bar.want.as_ref())
            .any(|(window, hits)| takes_click(*window, hits, point))
    });
    if !on_a_bar && let Some(label) = keyboard::click_away(x) {
        close_soon(app, label);
    }
}

fn settle_keyboard(app: &AppHandle, x: &Connected) {
    if let Some(label) = keyboard::settle(x) {
        close_soon(app, label);
    }
}

pub(super) fn on_blur(app: &AppHandle) {
    if let Some(label) = keyboard::settle_after_blur() {
        close_soon(app, label);
    }
}

pub(super) fn release_keyboard(app: &AppHandle) {
    if let Some(label) = keyboard::release() {
        close_soon(app, label);
    }
}

pub(crate) fn app_behind(window: u32) -> u32 {
    keyboard::app_behind(window)
}

pub(crate) fn focus_behind(window: u32) -> bool {
    keyboard::focus_behind(window)
}

pub(crate) fn hold_for_restore() -> keyboard::RestoreGuard {
    keyboard::hold_for_restore()
}

pub(super) fn pass_keyboard(app: &AppHandle, from: &str, forward: bool) -> Result<bool, String> {
    let Some(to) = keyboard_sibling(from) else {
        return Ok(false);
    };
    let handle = app.clone();
    let from = from.to_owned();
    let passed = on_main(app, move || {
        let shown = handle
            .state::<State>()
            .registry
            .lock()
            .unwrap()
            .panels
            .get(&to)
            .is_some_and(PanelState::interactive);
        if !shown || keyboard::holder() != Some(from.clone()) {
            return None;
        }
        desktop(|desktop| {
            let bar = desktop.bars.get(&to)?;
            if !keyboard::take(&bar.window, &to, bar.xid) {
                return None;
            }
            if let Some(bar) = desktop.bars.get(&from) {
                keyboard::rest(&bar.window);
            }
            Some(())
        })
        .map(|()| to)
    })?;
    let Some(label) = passed else {
        return Ok(false);
    };
    app.emit_to(label, super::FOCUS_EVENT, pass_start(forward))
        .map_err(|error| error.to_string())?;
    Ok(true)
}

pub(super) fn wing_update(
    app: &AppHandle,
    label: &str,
    id: u64,
    width: Option<f64>,
) -> Result<(), String> {
    let Some(width) = width else {
        return Ok(());
    };
    if !width.is_finite() || width <= 0.0 {
        return Err("The Workspace bar width must be positive.".into());
    }
    let handle = app.clone();
    let label = label.to_owned();
    on_main(app, move || {
        let state = handle.state::<State>();
        let detail_open = {
            let registry = state.registry.lock().unwrap();
            let current = registry
                .panels
                .get(&label)
                .is_some_and(|panel| panel.shown && panel.wing.is_some_and(|wing| wing.id == id));
            if !current {
                return;
            }
            registry.details.get(&label).is_some()
        };
        desktop(|desktop| {
            let Some(bar) = desktop.bars.get_mut(&label) else {
                return;
            };
            let Some(limit) = bar.wing_limit else {
                return;
            };
            let frame = layout::fit_wing(limit, width);
            bar.wing_width = Some(frame.width);
            bar.closed = Some(frame);
            if !detail_open && let Some(frame) = resting(bar) {
                move_bar(bar, frame, None);
            }
        });
        let appeared = state
            .registry
            .lock()
            .unwrap()
            .panels
            .get_mut(&label)
            .and_then(|panel| panel.wing.as_mut())
            .is_some_and(|wing| !std::mem::replace(&mut wing.appeared, true));
        if appeared {
            emit_snapshot(&handle, &label);
        }
    })
}

pub(super) fn focus(app: &AppHandle, start: Option<&'static str>) -> Result<(), String> {
    let target = |wanted: Option<&str>| {
        app.state::<State>()
            .registry
            .lock()
            .unwrap()
            .keyboard_target(wanted, start)
    };
    target(None).ok_or("No Workspace bar is showing.")?;
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let display = display_in_use();
        let target = handle
            .state::<State>()
            .registry
            .lock()
            .unwrap()
            .keyboard_target(display.as_deref(), start);
        let taken = target.filter(|label| {
            desktop(|desktop| {
                desktop
                    .bars
                    .get(label)
                    .is_some_and(|bar| keyboard::take(&bar.window, label, bar.xid))
            })
        });
        if let Some(label) = taken {
            let _ = handle.emit_to(label, super::FOCUS_EVENT, start);
        }
    })
    .map_err(|error| error.to_string())
}

fn display_in_use() -> Option<String> {
    let window = with_connection(Connected::active_bounds)?;
    watch::view()?
        .areas
        .into_iter()
        .find(|area| geometry::holds_centre(area.bounds, window))
        .map(|area| area.id)
}

#[cfg(feature = "desktop-tests")]
pub(super) fn probe_panels(app: &AppHandle) -> serde_json::Value {
    type Native = (Option<Strut>, Option<(Rect, Vec<Rect>)>);
    let native: BTreeMap<String, Native> = desktop(|desktop| {
        desktop
            .bars
            .iter()
            .map(|(label, bar)| (label.clone(), (bar.strut, bar.want.clone())))
            .collect()
    });
    let edges = |bounds: Rect| [bounds.x, bounds.y, bounds.right(), bounds.bottom()];
    let state = app.state::<State>();
    let registry = state.registry.lock().unwrap();
    let panels: Vec<_> = registry
        .panels
        .iter()
        .map(|(label, panel)| {
            let (strut, want) = native.get(label).cloned().unwrap_or_default();
            let hits: Vec<_> = want
                .iter()
                .flat_map(|(window, hits)| {
                    hits.iter().map(|hit| {
                        edges(Rect {
                            x: window.x + hit.x,
                            y: window.y + hit.y,
                            ..*hit
                        })
                    })
                })
                .collect();
            serde_json::json!({
                "label": label,
                "displayId": panel.display.id,
                "primary": panel.display.primary,
                "layout": panel.display.layout,
                "shown": panel.shown,
                "panel": registry.details.get(label).map(|detail| detail.id),
                "window": want.as_ref().map(|(window, _)| edges(*window)),
                "hits": hits,
                "overview": registry
                    .details
                    .get(label)
                    .and_then(|detail| detail.overview.as_ref())
                    .map(|overview| overview.displays.len()),
                "strut": strut,
                "tilingTop": reservation(&panel.display.id).and_then(|rest| rest.top),
            })
        })
        .collect();
    serde_json::json!({
        "visible": super::registry::has_visible_panels(),
        "workspaces": registry.workspaces.rows,
        "panels": panels,
        "closeRequests": CLOSE_REQUESTS.load(std::sync::atomic::Ordering::Relaxed),
    })
}

#[cfg(feature = "desktop-tests")]
pub(super) fn primary_label(app: &AppHandle) -> Option<String> {
    let state = app.state::<State>();
    let registry = state.registry.lock().unwrap();
    registry
        .panels
        .iter()
        .find(|(_, panel)| panel.display.primary && panel.shown)
        .or_else(|| registry.panels.iter().find(|(_, panel)| panel.shown))
        .map(|(label, _)| label.clone())
}

pub(super) fn emit_snapshot(app: &AppHandle, label: &str) {
    let state = app.state::<State>();
    let snapshot = {
        let mut registry = state.registry.lock().unwrap();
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

pub(super) fn remove_panel_state(app: &AppHandle, label: &str) -> bool {
    app.state::<State>()
        .registry
        .lock()
        .unwrap()
        .panels
        .remove(label)
        .is_some()
}

fn update_reservations(app: &AppHandle, reserved: BTreeMap<String, Reservation>) {
    let state = app.state::<State>();
    let ((_, visible), ai_widget_visible) = {
        let registry = state.registry.lock().unwrap();
        (
            reservations(&registry.panels),
            registry.has_visible_ai_widget(),
        )
    };
    {
        let mut current = RESERVATIONS.write().unwrap();
        if *current != reserved {
            *current = reserved;
            crate::manager::window_settled();
        }
    }
    if super::registry::follow_visibility(app, visible, ai_widget_visible) {
        crate::manager::bar_changed();
    }
}

pub(super) fn reservation(id: &str) -> Option<Reservation> {
    RESERVATIONS.read().unwrap().get(id).copied()
}

pub(crate) fn showing_bench_progress(app: &AppHandle) -> bool {
    app.state::<State>()
        .registry
        .lock()
        .unwrap()
        .showing_bench_progress()
}

pub(crate) fn publish_bench(app: &AppHandle, progress: super::bench::BenchProgress) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let snapshots = handle
            .state::<State>()
            .registry
            .lock()
            .unwrap()
            .set_bench(progress);
        for (label, snapshot) in snapshots {
            let _ = handle.emit_to(label, STATE_CHANGED, snapshot);
        }
    });
}

pub(super) fn desk(app: &AppHandle) -> Option<super::registry::Desk> {
    if !available() {
        return None;
    }
    let view = watch::view()?;
    let mut backend = X11 {
        app,
        scale: scale(app),
        view,
    };
    let (areas, desktop_top) = BarWindows::displays(&mut backend);
    Some(super::registry::Desk {
        areas,
        desktop_top,
        top_only: false,
    })
}

pub(super) fn connected() -> Vec<(String, String, bool)> {
    if !available() {
        return Vec::new();
    }
    watch::view()
        .unwrap_or_default()
        .areas
        .into_iter()
        .map(|area| (area.id.clone(), area.id, false))
        .collect()
}

#[cfg(feature = "desktop-tests")]
static CLOSE_REQUESTS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub(super) fn on_close_request(api: &tauri::CloseRequestApi) {
    api.prevent_close();
    #[cfg(feature = "desktop-tests")]
    CLOSE_REQUESTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

pub(super) fn on_close(app: &AppHandle, label: &str) {
    if remove_panel_state(app, label) {
        forget_detail(app, label);
        keyboard::remove_bar(label);
        desktop(|desktop| desktop.bars.remove(label));
        redraw(app);
    }
}

pub(super) fn close(app: &AppHandle, label: &str) {
    if !label.starts_with("bar-") {
        return;
    }
    let bar = desktop(|desktop| {
        desktop.closed.insert(label.to_owned());
        desktop.bars.remove(label)
    });
    remove_panel_state(app, label);
    if let Some(bar) = bar {
        if forget_detail(app, label) {
            end_keyboard(app, &bar, label);
        }
        keyboard::remove_bar(label);
        with_connection(|x| x.set_strut(bar.xid, None));
        let _ = bar.window.destroy();
    }
    redraw(app);
}
