use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    f64::consts::FRAC_PI_2,
    ffi::c_void,
    rc::Rc,
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use gtk::glib::object::ObjectType;
use gtk::prelude::*;
use tauri::{AppHandle, Runtime};

use super::{HighlightState, Mark, Motion, OVERLAY_TITLE, Rect, paint, wayland, x11};

const GLIDE_DURATION: Duration = Duration::from_millis(140);
const GLIDE_FRAME: Duration = Duration::from_millis(16);

struct Surface {
    window: gtk::Window,
    state: Rc<RefCell<RenderState>>,
    wayland: bool,
    xid: Option<u32>,
    cut: bool,
    dark: Rc<RefCell<bool>>,
    closed: Rc<Cell<bool>>,
}

/// Set when the compositor closes a surface, as Sway does when its display
/// is unplugged.
static LOST: AtomicBool = AtomicBool::new(false);

pub(super) fn lost_surface() -> bool {
    LOST.swap(false, Ordering::Relaxed)
}

#[derive(Default)]
struct RenderState {
    state: Option<HighlightState>,
    shown_rect: Option<Rect>,
    glide_from: Option<Rect>,
    glide_to: Option<Rect>,
    glide_started: Option<Instant>,
    glide_gen: u64,
    drawn: Option<paint::Drawn>,
}

thread_local! {
    static SURFACES: RefCell<BTreeMap<String, Surface>> = const { RefCell::new(BTreeMap::new()) };
}

fn gtk_xid(window: &gtk::Window) -> Option<u32> {
    static GET: OnceLock<Option<unsafe extern "C" fn(*mut c_void) -> std::ffi::c_ulong>> =
        OnceLock::new();
    let get = (*GET.get_or_init(|| {
        let sym = unsafe { libc::dlsym(libc::RTLD_DEFAULT, c"gdk_x11_window_get_xid".as_ptr()) };
        (!sym.is_null()).then(|| unsafe {
                std::mem::transmute::<
                    *mut c_void,
                    unsafe extern "C" fn(*mut c_void) -> std::ffi::c_ulong,
                >(sym)
            })
    }))?;
    let gdk = window.window()?;
    let id = unsafe { get(gdk.as_ptr().cast()) };
    u32::try_from(id).ok().filter(|&id| id != 0)
}

fn rounded_rect(cr: &gtk::cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    if r <= 0.0 {
        cr.rectangle(x, y, w, h);
        return;
    }
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -FRAC_PI_2, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, FRAC_PI_2);
    cr.arc(x + r, y + h - r, r, FRAC_PI_2, std::f64::consts::PI);
    cr.arc(x + r, y + r, r, std::f64::consts::PI, 3.0 * FRAC_PI_2);
    cr.close_path();
}

fn system_accent(widget: &gtk::Window) -> Option<paint::Rgb> {
    let color = widget
        .style_context()
        .lookup_color("theme_selected_bg_color")?;
    Some(paint::Rgb::new(
        (color.red() * 255.0).round().clamp(0.0, 255.0) as u8,
        (color.green() * 255.0).round().clamp(0.0, 255.0) as u8,
        (color.blue() * 255.0).round().clamp(0.0, 255.0) as u8,
    ))
}

fn animations_enabled() -> bool {
    gtk::Settings::default().is_none_or(|settings| settings.is_gtk_enable_animations())
}

fn drawn(window: &gtk::Window, rect: Option<Rect>, dark: bool) -> paint::Drawn {
    paint::Drawn {
        rect,
        dark,
        scale: window.scale_factor(),
        width: window.allocated_width(),
        height: window.allocated_height(),
    }
}

fn redraw(window: &gtk::Window, damage: paint::Damage) {
    match damage {
        paint::Damage::Everything => window.queue_draw(),
        paint::Damage::Areas(areas) => {
            for area in areas {
                window.queue_draw_area(area.x, area.y, area.width, area.height);
            }
        }
    }
}

fn draw_surface(widget: &gtk::Window, cr: &gtk::cairo::Context, render: &RenderState, dark: bool) {
    cr.set_operator(gtk::cairo::Operator::Source);
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.0);
    let _ = cr.paint();
    cr.set_operator(gtk::cairo::Operator::Over);
    let Some(state) = render.state.as_ref() else {
        return;
    };
    if !state.visible || !state.settings.enabled {
        return;
    }
    let width = f64::from(widget.allocated_width().max(1));
    let height = f64::from(widget.allocated_height().max(1));
    let Some(rect) = render.shown_rect.or(state.rect).filter(|_| state.mark) else {
        return;
    };
    let out = paint::offset(&state.settings);
    let frame = paint::framed(rect, out, Some((width, height)));
    if frame.width <= 0.0 || frame.height <= 0.0 {
        return;
    }
    let (r, g, b) = paint::resolve_color(
        &state.settings,
        state.desk_color.as_deref(),
        state.signal,
        dark,
        (state.settings.color == "system")
            .then(|| system_accent(widget))
            .flatten(),
    )
    .floats();
    if state.solid {
        let stroke = f64::from(state.settings.width);
        let inset = stroke / 2.0;
        cr.set_source_rgba(r, g, b, 1.0);
        cr.set_line_width(stroke);
        cr.set_dash(&[], 0.0);
        cr.rectangle(
            frame.x + inset,
            frame.y + inset,
            (frame.width - stroke).max(0.0),
            (frame.height - stroke).max(0.0),
        );
        let _ = cr.stroke();
        return;
    }
    let stroke = f64::from(state.settings.width);
    let opacity = f64::from(state.settings.opacity) / 100.0;
    let outer_r = paint::radius(&state.settings) + out;
    let paused = state.settings.signals && state.signal == Some("paused");
    let aura = state.settings.mark == Mark::Aura;
    let glow = if aura {
        stroke * 3.0
    } else {
        stroke * (f64::from(state.settings.blend) / 100.0) * 4.0
    };
    if glow > 0.0 {
        let rings = 4;
        for step in (1..=rings).rev() {
            let frac = f64::from(step) / f64::from(rings);
            let spread = glow * frac;
            let ring_alpha = opacity * (1.0 - frac * 0.8) * if aura { 0.35 } else { 0.22 };
            cr.set_source_rgba(r, g, b, ring_alpha);
            cr.set_line_width(stroke + spread);
            let inset = stroke / 2.0;
            rounded_rect(
                cr,
                frame.x + inset,
                frame.y + inset,
                (frame.width - stroke).max(0.0),
                (frame.height - stroke).max(0.0),
                (outer_r - inset).max(0.0),
            );
            let _ = cr.stroke();
        }
    }
    let line_width = if aura { 1.0 } else { stroke };
    let inset = line_width / 2.0;
    cr.set_source_rgba(r, g, b, opacity);
    cr.set_line_width(line_width);
    if paused {
        let dash = (stroke * 3.0).max(5.0);
        let gap = (stroke * 2.0).max(3.0);
        cr.set_dash(&[dash, gap], 0.0);
    } else {
        cr.set_dash(&[], 0.0);
    }
    rounded_rect(
        cr,
        frame.x + inset,
        frame.y + inset,
        (frame.width - line_width).max(0.0),
        (frame.height - line_width).max(0.0),
        (outer_r - inset).max(0.0),
    );
    let _ = cr.stroke();
}

pub(super) struct MonitorSpec {
    pub label: String,
    pub index: usize,
    pub position: tauri::PhysicalPosition<i32>,
    pub size: tauri::PhysicalSize<u32>,
    pub scale: f64,
}

pub(super) fn sync<R: Runtime>(app: &AppHandle<R>, displays: &[MonitorSpec], dark: bool) {
    let is_wayland = wayland();
    SURFACES.with_borrow_mut(|surfaces| {
        let keep: Vec<&str> = displays.iter().map(|spec| spec.label.as_str()).collect();
        surfaces.retain(|label, surface| {
            let closed = surface.closed.get();
            if !closed && keep.contains(&label.as_str()) {
                return true;
            }
            surface.state.borrow_mut().glide_gen += 1;
            if !closed {
                surface.closed.set(true);
                unsafe { surface.window.destroy() };
            }
            false
        });
        for spec in displays {
            let label = &spec.label;
            let index = spec.index;
            let pos = spec.position;
            let size = spec.size;
            let scale = spec.scale;
            if let Some(surface) = surfaces.get_mut(label) {
                *surface.dark.borrow_mut() = dark;
                if surface.wayland && crate::layer_shell::is_layer_window(&surface.window) {
                    crate::layer_shell::set_window_monitor(&surface.window, Some(index));
                } else if !surface.wayland {
                    let scale = if scale.is_finite() && scale > 0.0 {
                        scale
                    } else {
                        1.0
                    };
                    let lx = (f64::from(pos.x) / scale).round() as i32;
                    let ly = (f64::from(pos.y) / scale).round() as i32;
                    let lw = (f64::from(size.width) / scale).round().max(1.0) as i32;
                    let lh = (f64::from(size.height) / scale).round().max(1.0) as i32;
                    surface.window.move_(lx, ly);
                    surface.window.resize(lw, lh);
                }
                continue;
            }
            let window = gtk::Window::new(gtk::WindowType::Toplevel);
            window.set_title(OVERLAY_TITLE);
            window.set_decorated(false);
            window.set_app_paintable(true);
            window.set_skip_taskbar_hint(true);
            window.set_skip_pager_hint(true);
            window.set_accept_focus(false);
            window.set_focus_on_map(false);
            window.set_resizable(false);
            if let Some(visual) = WidgetExt::screen(&window).and_then(|screen| screen.rgba_visual())
            {
                window.set_visual(Some(&visual));
            }
            let state = Rc::new(RefCell::new(RenderState::default()));
            let dark_cell = Rc::new(RefCell::new(dark));
            let draw_state = Rc::clone(&state);
            let draw_dark = Rc::clone(&dark_cell);
            window.connect_draw(move |widget, cr| {
                draw_surface(widget, cr, &draw_state.borrow(), *draw_dark.borrow());
                gtk::glib::Propagation::Stop
            });
            let closed = Rc::new(Cell::new(false));
            let now_closed = Rc::clone(&closed);
            window.connect_destroy(move |_| {
                if !now_closed.replace(true) {
                    LOST.store(true, Ordering::Relaxed);
                }
            });
            let mut xid = None;
            if is_wayland {
                use crate::layer_shell::{Role, plan, set_window_input_region, setup_window};
                setup_window(&window, plan(Role::Highlight), Some(index));
                set_window_input_region(&window, &[]);
                window.show_all();
            } else {
                window.set_keep_above(true);
                window.stick();
                let scale = if scale.is_finite() && scale > 0.0 {
                    scale
                } else {
                    1.0
                };
                let lx = (f64::from(pos.x) / scale).round() as i32;
                let ly = (f64::from(pos.y) / scale).round() as i32;
                let lw = (f64::from(size.width) / scale).round().max(1.0) as i32;
                let lh = (f64::from(size.height) / scale).round().max(1.0) as i32;
                window.set_default_size(lw, lh);
                let landed_app = app.clone();
                let landed_label = label.clone();
                let landed_scale = scale;
                window.connect_configure_event(move |_, event| {
                    let (x, y) = event.position();
                    super::report_landed(
                        &landed_app,
                        &landed_label,
                        (f64::from(x) * landed_scale, f64::from(y) * landed_scale),
                    );
                    false
                });
                window.realize();
                x11::sync();
                xid = gtk_xid(&window);
                if let Some(id) = xid {
                    x11::cut_xid(id, Some(&[]));
                    window.connect_map_event(move |_, _| {
                        x11::take_no_clicks_once_managed(id);
                        gtk::glib::Propagation::Proceed
                    });
                }
                window.move_(lx, ly);
                window.resize(lw, lh);
                window.show_all();
                x11::sync();
                if let Some(id) = xid {
                    x11::cut_xid(id, Some(&[]));
                }
            }
            surfaces.insert(
                label.clone(),
                Surface {
                    window,
                    state,
                    wayland: is_wayland,
                    xid,
                    cut: !is_wayland,
                    dark: dark_cell,
                    closed,
                },
            );
        }
    });
}

pub(super) fn render(states: Vec<(String, HighlightState)>, dark: bool) {
    SURFACES.with_borrow_mut(|surfaces| {
        for (label, state) in states {
            let Some(surface) = surfaces.get_mut(&label) else {
                continue;
            };
            *surface.dark.borrow_mut() = dark;
            if !surface.wayland
                && let Some(xid) = surface.xid
            {
                if state.solid {
                    surface.cut = true;
                    let scale = f64::from(surface.window.scale_factor().max(1));
                    let rectangles = state
                        .rect
                        .filter(|_| state.visible)
                        .map(|rect| x11::mark_rectangles(rect, &state.settings, scale))
                        .unwrap_or_default();
                    x11::cut_xid(xid, Some(&rectangles));
                } else if surface.cut {
                    surface.cut = false;
                    x11::cut_xid(xid, None);
                }
            }
            let (glide_gen, damage) = {
                let mut guard = surface.state.borrow_mut();
                let render = &mut *guard;
                render.glide_gen += 1;
                let previous = render.shown_rect;
                let next = state.rect.filter(|_| state.visible);
                let glide = !state.solid
                    && !state.moving
                    && state.settings.motion == Motion::Glide
                    && animations_enabled()
                    && previous.is_some()
                    && next.is_some()
                    && previous != next;
                if glide {
                    render.glide_from = previous;
                    render.glide_to = next;
                    render.glide_started = Some(Instant::now());
                } else {
                    render.glide_from = None;
                    render.glide_to = None;
                    render.glide_started = None;
                    render.shown_rect = next;
                }
                let same_look = render
                    .state
                    .as_ref()
                    .is_some_and(|before| paint::same_look(before, &state));
                let after = drawn(&surface.window, render.shown_rect, dark);
                let damage =
                    paint::damage(render.drawn.filter(|_| same_look), after, &state.settings);
                render.drawn = Some(after);
                render.state = Some(state);
                (glide.then_some(render.glide_gen), damage)
            };
            redraw(&surface.window, damage);
            if let Some(expected_gen) = glide_gen {
                let window = surface.window.clone();
                let state_cell = Rc::clone(&surface.state);
                let dark_cell = Rc::clone(&surface.dark);
                gtk::glib::timeout_add_local(GLIDE_FRAME, move || {
                    let (done, damage) = {
                        let mut guard = state_cell.borrow_mut();
                        let render = &mut *guard;
                        if render.glide_gen != expected_gen {
                            return gtk::glib::ControlFlow::Break;
                        }
                        let (Some(from), Some(to), Some(started)) =
                            (render.glide_from, render.glide_to, render.glide_started)
                        else {
                            return gtk::glib::ControlFlow::Break;
                        };
                        let t = started.elapsed().as_secs_f64() / GLIDE_DURATION.as_secs_f64();
                        let done = t >= 1.0;
                        if done {
                            render.shown_rect = Some(to);
                            render.glide_from = None;
                            render.glide_to = None;
                            render.glide_started = None;
                        } else {
                            render.shown_rect = Some(paint::lerp_rect(from, to, t));
                        }
                        let damage = match render.state.as_ref() {
                            Some(state) => {
                                let after = drawn(&window, render.shown_rect, *dark_cell.borrow());
                                let damage = paint::damage(render.drawn, after, &state.settings);
                                render.drawn = Some(after);
                                damage
                            }
                            None => paint::Damage::Everything,
                        };
                        (done, damage)
                    };
                    redraw(&window, damage);
                    if done {
                        gtk::glib::ControlFlow::Break
                    } else {
                        gtk::glib::ControlFlow::Continue
                    }
                });
            }
        }
    });
}
