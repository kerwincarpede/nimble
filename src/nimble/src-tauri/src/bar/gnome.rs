use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::Duration;

use tauri::{
    AppHandle, Emitter, Listener, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

use super::island::{Drawn, Fit, fitted_island_frame, fresh_fit};
use super::layout::{self, Frame, Layout, Reservation};
use super::notice::LayoutNotice;
use super::panels::{OpenPanel, PanelId};
use super::registry::{PanelState, State, commit_detail, display_label_is_bar, label_for};
use super::settings::{self, BarSettings};
use super::window::{DisplayArea, Support};
use super::x11::geometry::{Shape, area_for_bar, clamp_to, hits, to_bounds, to_frame, union};
use super::x11::{self, Expansion};
use super::{ai_usage, linux as layer_shell, placement, screens, system};
use crate::gnome::client::{Event, Shell};
use crate::gnome::{places_bars, speaks_protocol};
use crate::tiling::Rect;
use crate::wayland::Compositor;
use crate::wayland::model::{self, Window};

pub(super) const SUPPORT: Support = Support {
    shows_bar: true,
    reserves_space: true,
    notch: false,
    menu_bar: false,
};

const TURN_ON: &str = "Install or turn on Nimble’s GNOME extension in Settings → Permissions, then sign out and in again to show the bar.";
const UPDATE: &str = "Update Nimble’s GNOME extension in Settings → Permissions, then sign out and in again to show the bar.";
const FIRST_LOOK: Duration = Duration::from_secs(3);
const POINTER_LEFT: &str = "bar://pointer-left";

#[derive(Clone, Debug, PartialEq)]
enum Extension {
    Off,
    Old,
    Ready(Vec<model::Display>),
}

#[derive(Clone, Debug, PartialEq)]
struct Placement {
    title: String,
    frame: Rect,
    strip: Option<Rect>,
    keyboard: bool,
}

#[derive(Debug)]
enum Message {
    Changed(Event),
    Place(Placement),
    Release(String),
    ReadFrontApp,
}

#[derive(Default)]
struct Wanted {
    settings: BarSettings,
    enabled: bool,
    ai_configured: bool,
    closed: BTreeSet<String>,
}

struct Bar {
    window: WebviewWindow,
    title: String,
    layout: Layout,
    closed: Frame,
    visible: Frame,
    strip: Option<Rect>,
    desktop_height: i32,
    card_start: Option<f64>,
    island: bool,
    drawn: Option<Drawn>,
    /// The parts of the bar the page drew, `(left, right)` in points; the
    /// row beside them lets clicks through.
    parts: Vec<(f64, f64)>,
    frame: Frame,
    bench: bool,
    notice: bool,
    keyboard: bool,
}

struct Plan {
    display: super::Display,
    title: String,
    closed: Frame,
    visible: Frame,
    strip: Option<Rect>,
    reservation: Reservation,
    full_screen: bool,
    desktop_height: i32,
}

static EXTENSION: Mutex<Option<Extension>> = Mutex::new(None);
static LOOKED: Condvar = Condvar::new();
static WANTED: Mutex<Option<Wanted>> = Mutex::new(None);
static WORKER: OnceLock<Sender<Message>> = OnceLock::new();

thread_local! {
    static BARS: RefCell<BTreeMap<String, Bar>> = const { RefCell::new(BTreeMap::new()) };
}

pub(super) fn available() -> bool {
    crate::gnome::in_gnome_wayland()
}

pub(super) fn support() -> Support {
    match &*x11::lock(&EXTENSION) {
        Some(Extension::Ready(_)) => SUPPORT,
        _ => Support::NONE,
    }
}

pub(super) fn unavailable() -> Option<&'static str> {
    let mut extension = x11::lock(&EXTENSION);
    if extension.is_none() && WORKER.get().is_some() {
        extension = LOOKED
            .wait_timeout_while(extension, FIRST_LOOK, |found| found.is_none())
            .map_or_else(|poison| poison.into_inner().0, |(found, _)| found);
    }
    reason(extension.as_ref())
}

const fn reason(extension: Option<&Extension>) -> Option<&'static str> {
    match extension {
        Some(Extension::Ready(_)) => None,
        Some(Extension::Old) => Some(UPDATE),
        Some(Extension::Off) | None => Some(TURN_ON),
    }
}

fn send(message: Message) {
    if let Some(worker) = WORKER.get() {
        let _ = worker.send(message);
    }
}

pub(crate) fn changed(event: Event) {
    send(Message::Changed(event));
}

fn wanted<T>(run: impl FnOnce(&mut Wanted) -> T) -> T {
    run(x11::lock(&WANTED).get_or_insert_with(Wanted::default))
}

pub(super) fn start(app: &AppHandle) {
    let (sender, receiver) = std::sync::mpsc::channel();
    if WORKER.set(sender).is_err() {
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
    apply(app);
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("nimble-gnome-bar".into())
        .spawn(move || run(&app, &receiver));
}

fn apply(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let saved = settings::load(&app);
        let ai_configured = ai_usage::configured(&app);
        wanted(|wanted| {
            if wanted.enabled != saved.enabled {
                wanted.closed.clear();
            }
            wanted.enabled = saved.enabled;
            wanted.settings = saved;
            wanted.ai_configured = ai_configured;
        });
        redraw(&app);
    });
}

fn redraw(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || reconcile(&handle));
}

struct Hold {
    title: String,
    confirmed: bool,
}

#[derive(Default)]
struct Worker {
    shell: Option<Arc<dyn Compositor>>,
    placed: BTreeMap<String, Placement>,
    hold: Option<Hold>,
}

impl Worker {
    fn look(&self) -> Extension {
        let Some(shell) = &self.shell else {
            return Extension::Off;
        };
        let mut version = None;
        speaks_protocol(
            || {
                let found = shell.extension_version()?;
                version = Some(found);
                Ok(found.0)
            },
            || std::thread::sleep(Duration::from_millis(50)),
        );
        if version.is_none() {
            return Extension::Off;
        }
        if !places_bars(version) {
            return Extension::Old;
        }
        shell.displays().map_or(Extension::Off, |displays| {
            Extension::Ready(places(displays))
        })
    }

    fn place_again(&self) {
        for placement in self.placed.values() {
            let _ = self.request(placement);
        }
    }

    fn request(&self, placement: &Placement) -> Result<(), String> {
        let shell = self.shell.as_ref().ok_or("GNOME can’t be reached.")?;
        let Placement {
            title,
            frame,
            strip,
            keyboard,
        } = placement;
        shell.place_bar(title, *frame, *strip, *keyboard)
    }

    fn place(&mut self, placement: Placement) -> Result<(), String> {
        let before = self.placed.get(&placement.title);
        if before == Some(&placement) {
            return Ok(());
        }
        let took = placement.keyboard && !before.is_some_and(|before| before.keyboard);
        let title = placement.title.clone();
        if took {
            self.hold = Some(Hold {
                title: title.clone(),
                confirmed: false,
            });
        } else if !placement.keyboard {
            self.hold.take_if(|hold| hold.title == title);
        }
        let result = self.request(&placement);
        self.placed.insert(title, placement);
        if took {
            self.focus();
        }
        result
    }

    fn release(&mut self, title: &str) {
        self.hold.take_if(|hold| hold.title == title);
        if self.placed.remove(title).is_some()
            && let Some(shell) = &self.shell
        {
            let _ = shell.release_bar(title);
        }
    }

    fn focus(&mut self) -> (Option<Window>, Option<String>) {
        let Some(Ok(window)) = self.shell.as_ref().map(|shell| shell.focused_window()) else {
            return (None, None);
        };
        let close = match &mut self.hold {
            Some(hold)
                if window
                    .as_ref()
                    .is_some_and(|window| window.nimble && window.title == hold.title) =>
            {
                hold.confirmed = true;
                None
            }
            Some(hold) if hold.confirmed => Some(hold.title.clone()),
            _ => None,
        };
        (window, close)
    }
}

fn places(mut displays: Vec<model::Display>) -> Vec<model::Display> {
    for display in &mut displays {
        let clear = display.clear_area.unwrap_or(display.work_area);
        display.clear_area = Some(clear);
        display.work_area = clear;
    }
    displays
}

fn run(app: &AppHandle, receiver: &Receiver<Message>) {
    let mut worker = Worker::default();
    observe(app, &mut worker);
    while let Ok(message) = receiver.recv() {
        match message {
            Message::Changed(Event::DisplaysChanged | Event::ExtensionChanged) => {
                if observe(app, &mut worker) {
                    worker.place_again();
                }
            }
            Message::Changed(Event::FocusChanged(_)) | Message::ReadFrontApp => {
                let (window, close) = worker.focus();
                super::report_front_app(app, window.as_ref());
                if let Some(title) = close {
                    close_titled(app, title);
                }
            }
            Message::Changed(Event::WindowsChanged | Event::Unlocked) => {}
            Message::Place(placement) => {
                if worker.place(placement).is_err() {
                    observe(app, &mut worker);
                }
            }
            Message::Release(title) => worker.release(&title),
        }
    }
}

fn observe(app: &AppHandle, worker: &mut Worker) -> bool {
    if worker.shell.is_none() {
        worker.shell = Shell::shared()
            .ok()
            .map(|shell| shell as Arc<dyn Compositor>);
    }
    let next = worker.look();
    let ready = matches!(next, Extension::Ready(_));
    let changed = {
        let mut known = x11::lock(&EXTENSION);
        let changed = known.as_ref() != Some(&next);
        *known = Some(next);
        changed
    };
    LOOKED.notify_all();
    if changed {
        redraw(app);
    }
    ready
}

fn clear(display: &model::Display) -> Rect {
    display.clear_area.unwrap_or(display.work_area).into()
}

fn desktop_height(displays: &[model::Display]) -> i32 {
    displays
        .iter()
        .map(|display| Rect::from(display.frame).bottom())
        .max()
        .unwrap_or(0)
}

fn areas(displays: &[model::Display]) -> (Vec<DisplayArea>, f64) {
    let desktop_height = desktop_height(displays);
    let frame = |bounds| to_frame(bounds, desktop_height, 1.0);
    let areas = displays
        .iter()
        .map(|display| DisplayArea {
            id: display.id.clone(),
            name: display.name.clone(),
            full: frame(area_for_bar(display.frame.into(), clear(display))),
            visible: frame(clear(display)),
            notch_height: 0.0,
            notch_left: 0.0,
            notch_right: 0.0,
            primary: display.primary,
            full_screen: display.fullscreen,
            built_in: super::bar_presets::is_built_in_connector(&display.id),
        })
        .collect();
    (areas, f64::from(desktop_height))
}

pub(super) fn desk(app: &AppHandle) -> Option<super::registry::Desk> {
    let extension = x11::lock(&EXTENSION).clone();
    let (areas, desktop_top) = match extension {
        Some(Extension::Ready(displays)) => areas(&displays),
        _ => {
            let fallback = layer_shell::desk(app)?;
            (fallback.areas, fallback.desktop_top)
        }
    };
    Some(super::registry::Desk {
        areas,
        desktop_top,
        top_only: true,
    })
}

fn plan(displays: &[model::Display], saved: &BarSettings, ai_configured: bool) -> Vec<Plan> {
    let (areas, top) = areas(displays);
    let desktop_height = desktop_height(displays);
    let saved = layer_shell::top_only(saved);
    screens::plan(areas, top, &saved, ai_configured, |_, _, _| None)
        .into_iter()
        .filter(|screen| display_label_is_bar(&label_for(&screen.display)))
        .filter_map(|screen| {
            let display = displays.iter().find(|one| one.id == screen.display.id)?;
            let area = clear(display);
            let strip = screen.reservation.top.map(|edge| Rect {
                height: edge - area.y,
                ..area
            });
            Some(Plan {
                title: format!("Workspace bar {}", display.id),
                closed: screen.frame,
                visible: screen.visible,
                strip: strip.filter(|strip| strip.height > 0),
                reservation: screen.reservation,
                full_screen: screen.full_screen,
                display: screen.display,
                desktop_height,
            })
        })
        .collect()
}

impl Bar {
    fn new(window: WebviewWindow, plan: &Plan) -> Self {
        Self {
            window,
            title: plan.title.clone(),
            layout: Layout::from_name(plan.display.layout).unwrap_or(Layout::Full),
            closed: plan.closed,
            visible: plan.visible,
            strip: plan.strip,
            desktop_height: plan.desktop_height,
            card_start: None,
            island: false,
            drawn: None,
            parts: Vec::new(),
            frame: plan.closed,
            bench: false,
            notice: false,
            keyboard: false,
        }
    }

    fn follow(&mut self, plan: &Plan) -> bool {
        let layout = Layout::from_name(plan.display.layout).unwrap_or(Layout::Full);
        let before = (self.closed, self.visible, self.strip, self.desktop_height);
        let now = (plan.closed, plan.visible, plan.strip, plan.desktop_height);
        let moved = before != now || self.layout != layout;
        self.layout = layout;
        (self.closed, self.visible, self.strip, self.desktop_height) = now;
        moved
    }

    fn resting(&self) -> Frame {
        if self.bench || self.notice {
            layout::bench_frame(self.closed, self.layout, None)
        } else {
            self.closed
        }
    }

    fn show(&mut self, frame: Frame, panel: Option<&OpenPanel>) {
        self.frame = frame;
        let (bounds, closed) = place_on(self.desktop_height, frame, self.closed, self.visible);
        let clicks: Vec<_> = hits(
            bounds,
            &Shape {
                layout: self.layout,
                closed,
                scale: 1.0,
                panel,
                card_start: self.card_start,
                island: (self.island && panel.is_some()).then_some(self.drawn.as_ref()),
                bench: self.bench,
                tab: None,
                parts: &self.parts,
            },
        )
        .into_iter()
        .map(|hit| (hit.x, hit.y, hit.width, hit.height))
        .collect();
        if let Ok(window) = self.window.gtk_window() {
            crate::layer_shell::set_input_region(&window, &clicks);
        }
        send(Message::Place(Placement {
            title: self.title.clone(),
            frame: bounds,
            strip: self.strip,
            keyboard: self.keyboard,
        }));
    }
}

fn place_on(desktop_height: i32, frame: Frame, closed: Frame, visible: Frame) -> (Rect, Rect) {
    let place = |frame| to_bounds(frame, desktop_height, 1.0);
    let room = union(place(visible), place(closed));
    (clamp_to(place(frame), Some(room)), place(closed))
}

fn create(app: &AppHandle, label: &str, plan: &Plan) -> Option<Bar> {
    let window =
        WebviewWindowBuilder::new(app, label, WebviewUrl::App("index.html?window=bar".into()))
            .title(&plan.title)
            .transparent(true)
            .decorations(false)
            .shadow(false)
            .resizable(true)
            .theme(crate::appearance::native_theme(app))
            .skip_taskbar(true)
            .focused(false)
            .inner_size(plan.closed.width.max(1.0), plan.closed.height.max(1.0))
            .visible(false)
            .build()
            .ok()?;
    follow_pointer(&window);
    Some(Bar::new(window, plan))
}

fn follow_pointer(window: &WebviewWindow) {
    use gtk::prelude::{WidgetExt, WidgetExtManual};
    let Ok(native) = window.gtk_window() else {
        return;
    };
    native.add_events(gtk::gdk::EventMask::LEAVE_NOTIFY_MASK);
    let page = window.clone();
    native.connect_leave_notify_event(move |_, crossing| {
        if crossing.detail() != gtk::gdk::NotifyType::Inferior {
            let _ = page.emit_to(page.label(), POINTER_LEFT, ());
        }
        gtk::glib::Propagation::Proceed
    });
}

fn reconcile(app: &AppHandle) {
    let extension = x11::lock(&EXTENSION).clone();
    let plans = wanted(|wanted| match &extension {
        Some(Extension::Ready(displays)) if wanted.enabled => {
            let mut plans = plan(displays, &wanted.settings, wanted.ai_configured);
            plans.retain(|plan| !wanted.closed.contains(&label_for(&plan.display)));
            plans
        }
        _ => Vec::new(),
    });
    let mut previous = BARS.with_borrow_mut(std::mem::take);
    let mut next = BTreeMap::new();
    let mut created = false;
    for plan in plans {
        let label = label_for(&plan.display);
        let state = PanelState {
            display: plan.display.clone(),
            shown: !plan.full_screen,
            reservation: plan.reservation,
            wing: None,
        };
        let before = app
            .state::<State>()
            .registry
            .lock()
            .unwrap()
            .panels
            .insert(label.clone(), state.clone());
        let known = previous.remove(&label);
        let fresh = known.is_none();
        let Some(mut bar) = known.or_else(|| create(app, &label, &plan)) else {
            x11::remove_panel_state(app, &label);
            continue;
        };
        let moved = bar.follow(&plan);
        let open = is_open(app, &label);
        if open && !moved && state.shown {
            next.insert(label, bar);
            continue;
        }
        if open {
            x11::forget_detail(app, &label);
            rest(app, &label, &mut bar);
        }
        bar.show(bar.resting(), None);
        if fresh {
            created = true;
            let _ = bar.window.show();
        }
        state.notify_after_reconcile(
            before.as_ref(),
            false,
            moved && !fresh,
            open,
            || x11::emit_snapshot(app, &label),
            || {
                system::send_current(app, &label);
                ai_usage::send_current(app, &label);
            },
        );
        next.insert(label, bar);
    }
    BARS.with_borrow_mut(|bars| *bars = next);
    for (label, bar) in previous {
        x11::forget_detail(app, &label);
        x11::remove_panel_state(app, &label);
        remove(&bar);
    }
    let (shown, ai_shown) = {
        let state = app.state::<State>();
        let registry = state.registry.lock().unwrap();
        (
            registry.panels.values().any(|panel| panel.shown),
            registry.has_visible_ai_widget(),
        )
    };
    if super::registry::follow_visibility(app, shown, ai_shown) {
        crate::manager::bar_changed();
    }
    if created {
        send(Message::ReadFrontApp);
    }
}

fn remove(bar: &Bar) {
    send(Message::Release(bar.title.clone()));
    let _ = bar.window.destroy();
}

fn is_open(app: &AppHandle, label: &str) -> bool {
    app.state::<State>()
        .registry
        .lock()
        .unwrap()
        .details
        .get(label)
        .is_some()
}

fn rest(app: &AppHandle, label: &str, bar: &mut Bar) {
    bar.card_start = None;
    bar.drawn = None;
    if std::mem::take(&mut bar.keyboard) {
        let _ = app.emit_to(label, super::RESIGNED_EVENT, ());
    }
}

pub(super) fn open_detail(
    app: &AppHandle,
    label: &str,
    id: PanelId,
    hover: bool,
) -> Result<(), String> {
    let handle = app.clone();
    let label = label.to_owned();
    x11::on_main(app, move || show_detail(&handle, &label, id, hover))?
}

fn show_detail(app: &AppHandle, label: &str, id: PanelId, hover: bool) -> Result<(), String> {
    let (room, session, rows, switching) = x11::openable(app, label, id)?;
    let others: Vec<String> = BARS.with_borrow(|bars| {
        bars.keys()
            .filter(|other| *other != label)
            .cloned()
            .collect()
    });
    for other in others {
        close_detail(app, &other);
    }
    let fitted = x11::lock(&x11::FITTED).get(&id).copied();
    let detail = BARS
        .with_borrow_mut(|bars| {
            let bar = bars.get_mut(label)?;
            let (frame, detail) =
                placement::detail_frame(bar.closed, bar.visible, room, id, session, rows, fitted);
            let frame = if room.island && switching {
                placement::switching_frame(bar.frame, frame)
            } else {
                frame
            };
            bar.card_start = None;
            bar.island = room.island;
            if !switching {
                bar.drawn = None;
            }
            bar.keyboard |= !hover;
            bar.show(frame, Some(&detail));
            Some(detail)
        })
        .ok_or("This window has no Workspace bar.")?;
    commit_detail(&app.state::<State>().registry, label, detail, |_| {});
    x11::send_readings(app, label, id);
    Ok(())
}

pub(super) fn pin_detail(app: &AppHandle, label: &str) -> Result<(), String> {
    let label = label.to_owned();
    change_open(app, label, None, |bar| {
        !std::mem::replace(&mut bar.keyboard, true)
    })
}

pub(super) fn place_parts(
    app: &AppHandle,
    label: &str,
    parts: Vec<(f64, f64)>,
) -> Result<(), String> {
    let handle = app.clone();
    let label = label.to_owned();
    x11::on_main(app, move || {
        let open = is_open(&handle, &label);
        BARS.with_borrow_mut(|bars| {
            let Some(bar) = bars.get_mut(&label) else {
                return;
            };
            if bar.parts == parts {
                return;
            }
            bar.parts = parts;
            if !open {
                bar.show(bar.resting(), None);
            }
        });
    })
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
    change_open(app, label.to_owned(), Some(session), move |bar| {
        bar.card_start.replace(start) != Some(start)
    })
}

pub(super) fn place_drawn(app: &AppHandle, label: &str, drawn: Drawn) -> Result<(), String> {
    let session = drawn.session;
    change_open(app, label.to_owned(), Some(session), move |bar| {
        bar.island && bar.drawn.replace(drawn.clone()).as_ref() != Some(&drawn)
    })
}

fn change_open(
    app: &AppHandle,
    label: String,
    session: Option<u64>,
    change: impl FnOnce(&mut Bar) -> bool + Send + 'static,
) -> Result<(), String> {
    let handle = app.clone();
    x11::on_main(app, move || {
        let state = handle.state::<State>();
        let open = state.registry.lock().unwrap().details.get(&label).cloned();
        let Some(open) = open.filter(|open| session.is_none_or(|session| open.session == session))
        else {
            return;
        };
        BARS.with_borrow_mut(|bars| {
            if let Some(bar) = bars.get_mut(&label)
                && change(bar)
            {
                bar.show(bar.frame, Some(&open));
            }
        });
    })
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
    x11::on_main(app, move || {
        let state = handle.state::<State>();
        let (open, rows, island) = {
            let registry = state.registry.lock().unwrap();
            (
                registry.details.get_session(&label, session).cloned(),
                x11::workspace_rows(&registry),
                registry
                    .panels
                    .get(&label)
                    .is_some_and(|panel| placement::Room::of(&panel.display).island),
            )
        };
        let Some(open) = open else {
            return;
        };
        if !fresh_fit(&label, session, fit.seq) {
            return;
        }
        x11::lock(&x11::FITTED).insert(open.id, height);
        let detail = BARS.with_borrow_mut(|bars| {
            let bar = bars.get_mut(&label)?;
            let room = placement::Room {
                layout: bar.layout,
                island,
            };
            let (frame, detail) = placement::detail_frame(
                bar.closed,
                bar.visible,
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
            let frame = if island {
                fitted_island_frame(Some(bar.frame), frame, fit.phase)
            } else {
                frame
            };
            if detail == open {
                if island {
                    bar.show(frame, Some(&detail));
                }
                return None;
            }
            bar.show(frame, Some(&detail));
            Some(detail)
        });
        if let Some(detail) = detail {
            commit_detail(&state.registry, &label, detail, |_| {});
            x11::emit_snapshot(&handle, &label);
        }
    })
}

pub(super) fn expand(
    app: &AppHandle,
    label: &str,
    expansion: Expansion,
    expanded: bool,
) -> Result<(), String> {
    let handle = app.clone();
    let label = label.to_owned();
    x11::on_main(app, move || {
        let open = is_open(&handle, &label);
        BARS.with_borrow_mut(|bars| {
            let Some(bar) = bars.get_mut(&label) else {
                return;
            };
            match expansion {
                Expansion::Bench => bar.bench = expanded,
                Expansion::Notice => bar.notice = expanded,
            }
            if !open {
                bar.show(bar.resting(), None);
            }
        });
    })
}

fn close_detail(app: &AppHandle, label: &str) {
    let closed = x11::forget_detail(app, label);
    BARS.with_borrow_mut(|bars| {
        if let Some(bar) = bars.get_mut(label)
            && (closed || bar.keyboard)
        {
            rest(app, label, bar);
            bar.show(bar.resting(), None);
        }
    });
    if closed {
        x11::emit_snapshot(app, label);
        crate::manager::bar_changed();
    }
}

fn display_in_use() -> Option<String> {
    let window = Shell::shared().ok()?.focused_window().ok()??;
    let Some(Extension::Ready(displays)) = x11::lock(&EXTENSION).clone() else {
        return None;
    };
    displays
        .into_iter()
        .find(|display| i32::try_from(display.index) == Ok(window.monitor))
        .map(|display| display.id)
}

pub(super) fn focus(app: &AppHandle, start: Option<&'static str>) -> Result<(), String> {
    let display = display_in_use();
    let handle = app.clone();
    x11::on_main(app, move || {
        let state = handle.state::<State>();
        let (label, open) = {
            let registry = state.registry.lock().unwrap();
            let label = registry
                .keyboard_target(display.as_deref(), start)
                .ok_or("No Workspace bar is showing.")?;
            let open = registry.details.get(&label).cloned();
            (label, open)
        };
        BARS.with_borrow_mut(|bars| {
            let bar = bars.get_mut(&label).ok_or("No Workspace bar is showing.")?;
            if !std::mem::replace(&mut bar.keyboard, true) {
                let frame = if open.is_some() {
                    bar.frame
                } else {
                    bar.resting()
                };
                bar.show(frame, open.as_ref());
            }
            Ok::<_, String>(())
        })?;
        handle
            .emit_to(label, super::FOCUS_EVENT, start)
            .map_err(|error| error.to_string())
    })?
}

pub(super) fn announce_layout(app: &AppHandle, change: crate::tiling::LayoutChange) {
    let labels = app
        .state::<State>()
        .registry
        .lock()
        .unwrap()
        .layout_notice_targets(&change.display);
    let notice = wanted(|wanted| LayoutNotice::new(change, &wanted.settings.layout_notice));
    let Some(notice) = notice else {
        return;
    };
    for label in labels {
        let _ = app.emit_to(label, x11::LAYOUT_CHANGED, notice.clone());
    }
}

fn close_titled(app: &AppHandle, title: String) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let label = BARS.with_borrow(|bars| {
            bars.iter()
                .find(|(_, bar)| bar.title == title)
                .map(|(label, _)| label.clone())
        });
        if let Some(label) = label {
            close_detail(&handle, &label);
        }
    });
}

pub(super) fn close_detail_command(app: &AppHandle, label: &str) -> Result<(), String> {
    if super::session::snapshot(app, label).is_none() {
        return Err("This window has no Workspace bar.".into());
    }
    let handle = app.clone();
    let label = label.to_owned();
    x11::on_main(app, move || close_detail(&handle, &label))
}

pub(super) fn release(app: &AppHandle, label: &str) {
    let handle = app.clone();
    let label = label.to_owned();
    let _ = app.run_on_main_thread(move || close_detail(&handle, &label));
}

pub(super) fn release_keyboard(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let holders: Vec<String> = BARS.with_borrow(|bars| {
            bars.iter()
                .filter(|(_, bar)| bar.keyboard)
                .map(|(label, _)| label.clone())
                .collect()
        });
        for label in holders {
            close_detail(&handle, &label);
        }
    });
}

pub(super) fn on_close(app: &AppHandle, label: &str) {
    if x11::remove_panel_state(app, label) {
        x11::forget_detail(app, label);
        BARS.with_borrow_mut(|bars| bars.remove(label));
        redraw(app);
    }
}

pub(super) fn close(app: &AppHandle, label: &str) {
    if !label.starts_with("bar-") {
        return;
    }
    wanted(|wanted| wanted.closed.insert(label.to_owned()));
    redraw(app);
}

pub(super) fn connected(app: &AppHandle) -> Vec<(String, String, bool)> {
    let extension = x11::lock(&EXTENSION).clone();
    match extension {
        Some(Extension::Ready(displays)) => displays
            .into_iter()
            .map(|display| (display.id, display.name, false))
            .collect(),
        _ => layer_shell::connected(app),
    }
}

#[cfg(feature = "desktop-tests")]
pub(super) fn probe_state(app: &AppHandle) -> serde_json::Value {
    let state = app.state::<State>();
    let registry = state.registry.lock().unwrap();
    let panels: Vec<serde_json::Value> = registry
        .panels
        .iter()
        .map(|(label, panel)| {
            serde_json::json!({
                "label": label,
                "title": format!("Workspace bar {}", panel.display.id),
                "layout": panel.display.layout,
                "shown": panel.shown,
                "panel": registry.details.get(label).map(|open| open.id),
            })
        })
        .collect();
    serde_json::json!({
        "panels": panels,
        "workspaces": registry.workspaces.rows,
        "frontApp": registry.front_app.as_ref().map(|app| &app.name),
    })
}

#[cfg(test)]
mod tests;
