//! The preview on X11: windows the window manager leaves alone, so they
//! never take focus or a place on the taskbar, stacked directly beside the
//! dragged window. GNOME and KDE keep such windows above ordinary ones, so
//! there the preview can cover the dragged window.
//!
//! A hidden one stays open with nothing of it left to see, because a window
//! that opens takes the page a moment to paint.

use std::sync::Mutex;

use gtk::{glib::thread_guard::ThreadGuard, prelude::*};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use x11rb::{
    connection::Connection,
    protocol::xproto::{ConfigureWindowAux, ConnectionExt as _, StackMode},
    rust_connection::RustConnection,
};

use super::{Preview, ZoneState};
use crate::{
    highlight::{Rect, x11},
    tiling::dropzone::OverlayOrder,
};

/// Without a compositor, each outline is this many pixels of the page.
const OUTLINE: f64 = 4.0;
const SELECTED_OUTLINE: f64 = 8.0;

static STACKING: Mutex<Option<(RustConnection, u32)>> = Mutex::new(None);

pub(super) struct System;

impl Preview for System {
    fn create(app: &AppHandle, label: &str) -> Option<WebviewWindow> {
        let builder = WebviewWindowBuilder::new(
            app,
            label,
            WebviewUrl::App(format!("index.html?window=dropzone&label={label}").into()),
        );
        let window = in_menu_process(app, builder)
            .title("Nimble drop preview")
            .transparent(true)
            .decorations(false)
            .shadow(false)
            .skip_taskbar(true)
            .focused(false)
            .focusable(false)
            .visible(false)
            .build()
            .ok()?;
        let gtk = window.gtk_window().ok()?;
        gtk.realize();
        gtk.window()?.set_override_redirect(true);
        x11::sync();
        x11::cut(&window, Some(&[]));
        let _ = window.show();
        Some(window)
    }

    fn order(window: &WebviewWindow, state: &ZoneState, order: OverlayOrder) {
        if !state.visible() {
            x11::cut(window, Some(&[]));
            return;
        }
        x11::sync();
        if let Some(xid) = x11::xid(window) {
            stack(xid, order);
        }
        let scale = window.scale_factor().unwrap_or(1.0);
        let outlines = state.solid.then(|| outlines(state, scale));
        x11::cut(window, outlines.as_deref());
    }

    fn solid() -> bool {
        !x11::composited()
    }
}

fn in_menu_process<'a>(
    app: &'a AppHandle,
    builder: WebviewWindowBuilder<'a, tauri::Wry, AppHandle>,
) -> WebviewWindowBuilder<'a, tauri::Wry, AppHandle> {
    let (send, receive) = std::sync::mpsc::channel();
    if let Some(menu) = app.get_webview_window(crate::leader::OVERLAY) {
        let _ = menu.with_webview(move |menu| {
            let _ = send.send(ThreadGuard::new(menu.inner()));
        });
    }
    match receive.try_recv() {
        Ok(menu) => builder.with_related_view(menu.into_inner()),
        Err(_) => builder,
    }
}

fn stack(window: u32, order: OverlayOrder) {
    let mut stacking = STACKING.lock().unwrap_or_else(|e| e.into_inner());
    if stacking.is_none() {
        *stacking = RustConnection::connect(None).ok().map(|(conn, screen)| {
            let root = conn.setup().roots[screen].root;
            (conn, root)
        });
    }
    let Some((conn, root)) = stacking.as_ref() else {
        return;
    };
    let beside = |sibling: u32, mode: StackMode| {
        ConfigureWindowAux::new()
            .sibling(crate::tiling::x11_desktop::top_level(conn, *root, sibling))
            .stack_mode(mode)
    };
    let change = match order {
        OverlayOrder::Above(target) => beside(target, StackMode::ABOVE),
        OverlayOrder::Below(dragged) => beside(dragged, StackMode::BELOW),
        OverlayOrder::Front => ConfigureWindowAux::new().stack_mode(StackMode::ABOVE),
    };
    let sent = conn
        .configure_window(window, &change)
        .and_then(|_| conn.flush());
    if sent.is_err() {
        *stacking = None;
    }
}

/// The edges of everything the page draws, all that shows where there is no
/// compositor to blend the rest.
fn outlines(state: &ZoneState, scale: f64) -> Vec<(i32, i32, u32, u32)> {
    let ring = |rect: crate::tiling::Rect, width: f64| {
        let pixels = |value: i32| f64::from(value) * scale;
        x11::ring_rectangles(
            Rect {
                x: pixels(rect.x),
                y: pixels(rect.y),
                width: pixels(rect.width),
                height: pixels(rect.height),
            },
            width * scale,
        )
    };
    let zones = state.zones.iter().flat_map(|preview| {
        preview.zones.iter().enumerate().flat_map(|(index, zone)| {
            let selected = preview.selected == Some(index);
            ring(zone.rect, if selected { SELECTED_OUTLINE } else { OUTLINE })
        })
    });
    state
        .rect
        .into_iter()
        .flat_map(|rect| ring(rect, OUTLINE))
        .chain(zones)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tiling::placement::{ZonePreview, ZoneTarget};

    fn rect(x: i32) -> crate::tiling::Rect {
        crate::tiling::Rect {
            x,
            y: 0,
            width: 100,
            height: 200,
        }
    }

    #[test]
    fn a_tile_is_cut_to_its_outline_at_the_display_s_scale() {
        let state = ZoneState {
            rect: Some(rect(10)),
            ..ZoneState::hidden("dropzone-0".into())
        };
        assert_eq!(
            outlines(&state, 2.0),
            [
                (20, 0, 200, 8),
                (20, 392, 200, 8),
                (20, 8, 8, 384),
                (212, 8, 8, 384),
            ]
        );
    }

    #[test]
    fn the_selected_zone_has_the_thicker_outline() {
        let target = |x, number| ZoneTarget {
            rect: rect(x),
            number,
            occupants: 0,
        };
        let state = ZoneState {
            zones: Some(ZonePreview {
                layout: "Halves".into(),
                workspace: None,
                switches_layout: false,
                zones: vec![target(0, 1), target(100, 2)],
                selected: Some(1),
            }),
            ..ZoneState::hidden("dropzone-zones".into())
        };
        let cut = outlines(&state, 1.0);
        assert_eq!(cut.len(), 8);
        assert_eq!(cut[0], (0, 0, 100, 4));
        assert_eq!(cut[4], (100, 0, 100, 8));
    }
}
