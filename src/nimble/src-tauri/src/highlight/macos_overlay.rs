use std::{
    cell::RefCell,
    ffi::c_void,
    time::{Duration, Instant},
};

use core_foundation::{
    base::TCFType,
    date::CFAbsoluteTimeGetCurrent,
    runloop::{
        CFRunLoop, CFRunLoopTimer, CFRunLoopTimerContext, CFRunLoopTimerRef, kCFRunLoopCommonModes,
    },
};
use core_graphics::{color::CGColor, geometry::CGRect};
use objc2::{
    MainThreadMarker, msg_send,
    rc::Retained,
    runtime::{AnyClass, AnyObject, Bool},
};
use objc2_app_kit::{NSScreen, NSSystemColorsDidChangeNotification, NSWindow, NSWorkspace};
use objc2_foundation::{NSNotification, NSNotificationCenter, NSPoint, NSRect, NSSize};

use super::{HighlightState, MARK_MARGIN, Mark, Rect, macos, paint, skylight};

const GLIDE_DURATION: Duration = Duration::from_millis(140);
const GLIDE_FRAME_SECS: f64 = 1.0 / 60.0;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGPathCreateWithRoundedRect(
        rect: CGRect,
        corner_width: f64,
        corner_height: f64,
        transform: *const c_void,
    ) -> *const c_void;
    fn CGPathRelease(path: *const c_void);
}

struct Glide {
    from: Rect,
    to: Rect,
    started: Instant,
    state: HighlightState,
    dark: bool,
    timer: CFRunLoopTimer,
}

impl Drop for Glide {
    fn drop(&mut self) {
        unsafe {
            CFRunLoop::get_main().remove_timer(&self.timer, kCFRunLoopCommonModes);
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
struct LookStyle {
    rgb: paint::Rgb,
    paused: bool,
    aura: bool,
    stroke: f64,
    radius: f64,
    opacity: u8,
    blend: u8,
}

struct MarkOverlay {
    window: Retained<NSWindow>,
    solid_layer: Retained<AnyObject>,
    dashed_layer: Retained<AnyObject>,
    shown_rect: Option<Rect>,
    look: Option<LookStyle>,
    dashed_size: Option<(u64, u64)>,
    glide: Option<Glide>,
}

thread_local! {
    static OVERLAY: RefCell<Option<MarkOverlay>> = const { RefCell::new(None) };
}

fn disable_implicit_actions(body: impl FnOnce()) {
    if let Some(tx) = AnyClass::get(c"CATransaction") {
        unsafe {
            let _: () = msg_send![tx, begin];
            let _: () = msg_send![tx, setDisableActions: Bool::YES];
        }
        body();
        unsafe {
            let _: () = msg_send![tx, commit];
        }
    } else {
        body();
    }
}

fn flush_layers() {
    if let Some(tx) = AnyClass::get(c"CATransaction") {
        unsafe {
            let _: () = msg_send![tx, flush];
        }
    }
}

fn root_layer(window: &NSWindow) -> Option<*mut AnyObject> {
    unsafe {
        let content: *mut AnyObject = msg_send![window, contentView];
        if content.is_null() {
            return None;
        }
        let _: () = msg_send![content, setWantsLayer: Bool::YES];
        let layer: *mut AnyObject = msg_send![content, layer];
        (!layer.is_null()).then_some(layer)
    }
}

fn ensure_mark(mtm: MainThreadMarker) -> Option<()> {
    OVERLAY.with_borrow_mut(|slot| {
        if slot.is_some() {
            return Some(());
        }
        let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(100.0, 100.0));
        let window = crate::leader::panel::create_highlight_panel(mtm, frame);
        let root = root_layer(&window)?;
        let layer_cls = AnyClass::get(c"CALayer")?;
        let shape_cls = AnyClass::get(c"CAShapeLayer")?;
        let solid_layer: Retained<AnyObject> = unsafe { msg_send![layer_cls, new] };
        let dashed_layer: Retained<AnyObject> = unsafe { msg_send![shape_cls, new] };
        unsafe {
            let _: () = msg_send![&*dashed_layer, setFillColor: std::ptr::null::<c_void>()];
            let _: () = msg_send![&*dashed_layer, setHidden: Bool::YES];
            let _: () = msg_send![root, addSublayer: &*solid_layer];
            let _: () = msg_send![root, addSublayer: &*dashed_layer];
        }
        *slot = Some(MarkOverlay {
            window,
            solid_layer,
            dashed_layer,
            shown_rect: None,
            look: None,
            dashed_size: None,
            glide: None,
        });
        Some(())
    })
}

fn primary_height(mtm: MainThreadMarker) -> Option<f64> {
    NSScreen::screens(mtm)
        .firstObject()
        .map(|screen| screen.frame().size.height)
}

fn animations_enabled() -> bool {
    !NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

pub(super) fn sync(enabled: bool) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    if !enabled {
        OVERLAY.with_borrow_mut(|slot| {
            if let Some(mark) = slot.as_mut() {
                mark.glide = None;
                mark.shown_rect = None;
                mark.window.orderOut(None);
            }
        });
        return;
    }
    let _ = ensure_mark(mtm);
}

fn dash_pattern(stroke: f64) -> Option<Retained<AnyObject>> {
    let number_cls = AnyClass::get(c"NSNumber")?;
    let array_cls = AnyClass::get(c"NSArray")?;
    let on = (stroke * 3.0).max(5.0);
    let off = (stroke * 2.0).max(3.0);
    unsafe {
        let a: Retained<AnyObject> = msg_send![number_cls, numberWithDouble: on];
        let b: Retained<AnyObject> = msg_send![number_cls, numberWithDouble: off];
        let ptrs: [*const AnyObject; 2] = [&*a, &*b];
        let array: Retained<AnyObject> =
            msg_send![array_cls, arrayWithObjects: ptrs.as_ptr(), count: 2usize];
        Some(array)
    }
}

fn system_accent() -> Option<paint::Rgb> {
    let color_cls = AnyClass::get(c"NSColor")?;
    let space_cls = AnyClass::get(c"NSColorSpace")?;
    unsafe {
        let accent: *mut AnyObject = msg_send![color_cls, controlAccentColor];
        if accent.is_null() {
            return None;
        }
        let srgb: *mut AnyObject = msg_send![space_cls, sRGBColorSpace];
        if srgb.is_null() {
            return None;
        }
        let converted: *mut AnyObject = msg_send![accent, colorUsingColorSpace: srgb];
        if converted.is_null() {
            return None;
        }
        let r: f64 = msg_send![converted, redComponent];
        let g: f64 = msg_send![converted, greenComponent];
        let b: f64 = msg_send![converted, blueComponent];
        Some(paint::Rgb::new(
            (r * 255.0).round().clamp(0.0, 255.0) as u8,
            (g * 255.0).round().clamp(0.0, 255.0) as u8,
            (b * 255.0).round().clamp(0.0, 255.0) as u8,
        ))
    }
}

pub(super) fn on_system_colours(changed: impl Fn() + 'static) {
    let block = block2::RcBlock::new(move |_: std::ptr::NonNull<NSNotification>| changed());
    unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(NSSystemColorsDidChangeNotification),
            None,
            None,
            &block,
        );
    }
}

fn apply_frame(
    mark: &mut MarkOverlay,
    panel_rect: Rect,
    state: &HighlightState,
    dark: bool,
    height: f64,
) {
    let appkit = macos::appkit_frame(panel_rect, height);
    let out = paint::offset(&state.settings);
    let stroke = f64::from(state.settings.width);
    let radius = paint::mark_radius(state) + out;
    let opacity = f64::from(state.settings.opacity) / 100.0;
    let rgb = paint::resolve_color(
        &state.settings,
        state.desk_color.as_deref(),
        state.signal,
        dark,
        (state.settings.color == "system")
            .then(system_accent)
            .flatten(),
    );
    let paused = state.settings.signals && state.signal == Some("paused");
    let aura = state.settings.mark == Mark::Aura;
    let look = LookStyle {
        rgb,
        paused,
        aura,
        stroke,
        radius,
        opacity: state.settings.opacity,
        blend: state.settings.blend,
    };
    let look_changed = mark.look != Some(look);
    let inset = MARK_MARGIN - out;
    let layer_rect = NSRect::new(
        NSPoint::new(inset, inset),
        NSSize::new(
            (panel_rect.width - inset * 2.0).max(0.0),
            (panel_rect.height - inset * 2.0).max(0.0),
        ),
    );
    let size_key = (
        layer_rect.size.width.to_bits(),
        layer_rect.size.height.to_bits(),
    );
    let glow = if aura {
        stroke * 3.0
    } else {
        stroke * (f64::from(state.settings.blend) / 100.0) * 4.0
    };
    skylight::without_updates(|| {
        mark.window.setFrame_display_animate(appkit, false, false);
        disable_implicit_actions(|| unsafe {
            let solid = &*mark.solid_layer;
            let dashed = &*mark.dashed_layer;
            if paused {
                let _: () = msg_send![dashed, setFrame: layer_rect];
                if look_changed || mark.dashed_size != Some(size_key) {
                    let line_w = if aura { 1.0 } else { stroke };
                    let half = line_w / 2.0;
                    let path_rect = CGRect::new(
                        &core_graphics::geometry::CGPoint::new(half, half),
                        &core_graphics::geometry::CGSize::new(
                            (layer_rect.size.width - line_w).max(0.0),
                            (layer_rect.size.height - line_w).max(0.0),
                        ),
                    );
                    let cr = (radius - half)
                        .min(path_rect.size.width / 2.0)
                        .min(path_rect.size.height / 2.0)
                        .max(0.0);
                    let path = CGPathCreateWithRoundedRect(path_rect, cr, cr, std::ptr::null());
                    let _: () = msg_send![dashed, setPath: path];
                    CGPathRelease(path);
                    mark.dashed_size = Some(size_key);
                }
                if look_changed {
                    let (r, g, b) = rgb.floats();
                    let cg_color = CGColor::rgb(r, g, b, 1.0);
                    let color_ptr = cg_color.as_concrete_TypeRef() as *const c_void;
                    let line_w = if aura { 1.0 } else { stroke };
                    let _: () = msg_send![solid, setHidden: Bool::YES];
                    let _: () = msg_send![dashed, setHidden: Bool::NO];
                    let _: () = msg_send![dashed, setStrokeColor: color_ptr];
                    let _: () = msg_send![dashed, setLineWidth: line_w];
                    let _: () = msg_send![dashed, setOpacity: opacity as f32];
                    if let Some(pattern) = dash_pattern(stroke) {
                        let _: () = msg_send![dashed, setLineDashPattern: &*pattern];
                    }
                }
            } else {
                let _: () = msg_send![solid, setFrame: layer_rect];
                if look_changed {
                    let (r, g, b) = rgb.floats();
                    let cg_color = CGColor::rgb(r, g, b, 1.0);
                    let color_ptr = cg_color.as_concrete_TypeRef() as *const c_void;
                    let _: () = msg_send![dashed, setHidden: Bool::YES];
                    let _: () = msg_send![solid, setHidden: Bool::NO];
                    let border_w = if aura { 1.0 } else { stroke };
                    let _: () = msg_send![solid, setBorderWidth: border_w];
                    let _: () = msg_send![solid, setBorderColor: color_ptr];
                    let _: () = msg_send![solid, setCornerRadius: radius];
                    let _: () = msg_send![solid, setOpacity: opacity as f32];
                    let zero = NSSize::new(0.0, 0.0);
                    let _: () = msg_send![solid, setShadowOffset: zero];
                    if glow > 0.0 {
                        let _: () = msg_send![solid, setShadowColor: color_ptr];
                        let _: () = msg_send![solid, setShadowRadius: glow];
                        let shadow_a: f32 = if aura { 0.85 } else { 0.65 };
                        let _: () = msg_send![solid, setShadowOpacity: shadow_a];
                    } else {
                        let _: () = msg_send![solid, setShadowOpacity: 0.0f32];
                    }
                }
            }
        });
        flush_layers();
        if !mark.window.isVisible() {
            mark.window.orderFrontRegardless();
        }
    });
    mark.look = Some(look);
}

extern "C" fn tick_glide(_timer: CFRunLoopTimerRef, _: *mut c_void) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let Some(height) = primary_height(mtm) else {
        return;
    };
    OVERLAY.with_borrow_mut(|slot| {
        let Some(mark) = slot.as_mut() else {
            return;
        };
        let Some(glide) = mark.glide.take() else {
            return;
        };
        let t = glide.started.elapsed().as_secs_f64() / GLIDE_DURATION.as_secs_f64();
        let rect = if t >= 1.0 {
            glide.to
        } else {
            paint::lerp_rect(glide.from, glide.to, t)
        };
        apply_frame(mark, rect, &glide.state, glide.dark, height);
        mark.shown_rect = Some(rect);
        if t < 1.0 {
            mark.glide = Some(glide);
        }
    });
}

fn start_glide(from: Rect, to: Rect, state: HighlightState, dark: bool) -> Glide {
    let mut context = CFRunLoopTimerContext {
        version: 0,
        info: std::ptr::null_mut(),
        retain: None,
        release: None,
        copyDescription: None,
    };
    let fire = unsafe { CFAbsoluteTimeGetCurrent() } + GLIDE_FRAME_SECS;
    let timer = CFRunLoopTimer::new(fire, GLIDE_FRAME_SECS, 0, 0, tick_glide, &mut context);
    unsafe {
        CFRunLoop::get_main().add_timer(&timer, kCFRunLoopCommonModes);
    }
    Glide {
        from,
        to,
        started: Instant::now(),
        state,
        dark,
        timer,
    }
}

pub(super) fn place_and_render(
    frame: Option<Rect>,
    glide: bool,
    mark_state: Option<&HighlightState>,
    dark: bool,
) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let Some(height) = primary_height(mtm) else {
        return;
    };
    let _ = ensure_mark(mtm);
    OVERLAY.with_borrow_mut(|slot| {
        let Some(mark) = slot.as_mut() else {
            return;
        };
        mark.glide = None;
        match (frame, mark_state) {
            (Some(panel_rect), Some(state)) if state.visible && state.settings.enabled => {
                if glide
                    && animations_enabled()
                    && let Some(from) = mark.shown_rect.filter(|&before| before != panel_rect)
                {
                    apply_frame(mark, from, state, dark, height);
                    mark.shown_rect = Some(from);
                    mark.glide = Some(start_glide(from, panel_rect, state.clone(), dark));
                } else {
                    apply_frame(mark, panel_rect, state, dark, height);
                    mark.shown_rect = Some(panel_rect);
                }
            }
            _ => {
                mark.shown_rect = None;
                mark.window.orderOut(None);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, rc::Rc};

    #[test]
    fn a_change_of_the_system_colours_is_heard_each_time() {
        let heard = Rc::new(Cell::new(0));
        let count = Rc::clone(&heard);
        on_system_colours(move || count.set(count.get() + 1));
        for _ in 0..2 {
            unsafe {
                NSNotificationCenter::defaultCenter()
                    .postNotificationName_object(NSSystemColorsDidChangeNotification, None);
            }
        }
        assert_eq!(heard.get(), 2);
    }
}
