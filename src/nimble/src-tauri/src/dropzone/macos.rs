use objc2::MainThreadMarker;
use objc2_app_kit::{NSWindow, NSWindowOrderingMode};
use tauri::{AppHandle, WebviewWindow};

use super::{Preview, ZoneState};
use crate::tiling::dropzone::OverlayOrder;

pub(super) struct System;

impl Preview for System {
    fn create(app: &AppHandle, label: &str) -> Option<WebviewWindow> {
        crate::highlight::create_panel(app, label, "dropzone")
    }

    fn order(window: &WebviewWindow, state: &ZoneState, order: OverlayOrder) {
        if MainThreadMarker::new().is_none() {
            return;
        }
        let Ok(pointer) = window.ns_window() else {
            return;
        };
        if pointer.is_null() {
            return;
        }
        let ns: &NSWindow = unsafe { &*pointer.cast::<NSWindow>() };
        if !state.visible() {
            ns.orderOut(None);
            return;
        }
        ns.setLevel(0);
        match order {
            OverlayOrder::Above(number) => {
                ns.orderWindow_relativeTo(NSWindowOrderingMode::Above, number as isize)
            }
            OverlayOrder::Below(number) => {
                ns.orderWindow_relativeTo(NSWindowOrderingMode::Below, number as isize)
            }
            OverlayOrder::Front => ns.orderFrontRegardless(),
        }
    }
}
