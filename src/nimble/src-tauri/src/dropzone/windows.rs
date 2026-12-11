//! The preview on Windows: click-through windows stacked directly beside the
//! dragged window, shown without ever becoming the window in front.

use tauri::{AppHandle, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use windows::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{
        GW_HWNDPREV, GWL_EXSTYLE, GetWindow, GetWindowLongW, HWND_NOTOPMOST, HWND_TOP,
        HWND_TOPMOST, SET_WINDOW_POS_FLAGS, SW_HIDE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER,
        SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SetWindowPos, ShowWindow, WS_EX_TOPMOST,
    },
};

use super::{Preview, ZoneState};
use crate::tiling::dropzone::OverlayOrder;

pub(super) struct System;

impl Preview for System {
    fn create(app: &AppHandle, label: &str) -> Option<WebviewWindow> {
        // It stays hidden until a drag shows it. A window takes clicks for a
        // moment after it opens, before it can be made to let them through.
        let window = WebviewWindowBuilder::new(
            app,
            label,
            WebviewUrl::App(format!("index.html?window=dropzone&label={label}").into()),
        )
        .title("Nimble drop preview")
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .visible_on_all_workspaces(true)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        .visible(false)
        .build()
        .ok()?;
        let _ = window.set_ignore_cursor_events(true);
        Some(window)
    }

    fn order(window: &WebviewWindow, state: &ZoneState, order: OverlayOrder) {
        let Ok(overlay) = window.hwnd() else {
            return;
        };
        if !state.visible() {
            let _ = unsafe { ShowWindow(overlay, SW_HIDE) };
            return;
        }
        match order {
            OverlayOrder::Front => show(overlay, Some(HWND_TOPMOST)),
            OverlayOrder::Below(dragged) => show(overlay, Some(hwnd(dragged))),
            OverlayOrder::Above(target) => show_above(overlay, hwnd(target)),
        }
    }
}

fn show_above(overlay: HWND, target: HWND) {
    let before = unsafe { GetWindow(target, GW_HWNDPREV) }.unwrap_or_default();
    if before == overlay {
        show(overlay, None);
    } else if !before.is_invalid() && topmost(before) == topmost(target) {
        show(overlay, Some(before));
    } else if topmost(target) {
        show(overlay, Some(HWND_TOPMOST));
    } else {
        show(overlay, Some(HWND_NOTOPMOST));
        show(overlay, Some(HWND_TOP));
    }
}

/// Shows the overlay right behind `after`, or where it is already.
fn show(overlay: HWND, after: Option<HWND>) {
    let keep = after.map_or(SWP_NOZORDER, |_| SET_WINDOW_POS_FLAGS(0));
    let _ = unsafe {
        SetWindowPos(
            overlay,
            after,
            0,
            0,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER | SWP_SHOWWINDOW | keep,
        )
    };
}

fn hwnd(number: u32) -> HWND {
    HWND(number as usize as *mut _)
}

fn topmost(window: HWND) -> bool {
    let style = unsafe { GetWindowLongW(window, GWL_EXSTYLE) } as u32;
    style & WS_EX_TOPMOST.0 != 0
}
