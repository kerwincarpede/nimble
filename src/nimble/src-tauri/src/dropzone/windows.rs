use tauri::{AppHandle, WebviewWindow};

use super::{Preview, ZoneState};
use crate::tiling::dropzone::OverlayOrder;

pub(super) struct System;

impl Preview for System {
    fn create(app: &AppHandle, label: &str) -> Option<WebviewWindow> {
        crate::highlight::create_panel(app, label, "dropzone")
    }

    fn order(window: &WebviewWindow, state: &ZoneState, _: OverlayOrder) {
        let _ = if state.visible() {
            window.show()
        } else {
            window.hide()
        };
    }
}
