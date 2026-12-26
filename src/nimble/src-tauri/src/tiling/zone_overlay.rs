use std::sync::{
    Mutex,
    atomic::{AtomicU64, Ordering},
};

use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent, ipc::Channel,
};

use super::Rect;
use super::zones::{Zone, ZoneLayout};

const LABEL_PREFIX: &str = "zone-overlay-";
static NEXT: AtomicU64 = AtomicU64::new(0);
static SESSION: Mutex<Option<Session>> = Mutex::new(None);

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ZoneOverlayInput {
    display: String,
    title: String,
    layout: ZoneLayout,
    saved: Vec<ZoneLayout>,
    edited: bool,
    gaps: ZoneOverlayGaps,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ZoneOverlayGaps {
    top: i32,
    bottom: i32,
    left: i32,
    right: i32,
    horizontal: i32,
    vertical: i32,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ZoneOverlayState {
    input: ZoneOverlayInput,
    work_area: Rect,
    available_area: Rect,
    windows: Option<Vec<ZoneReferenceWindow>>,
}

#[derive(Clone, Serialize)]
pub(crate) struct ZoneReferenceWindow {
    pub(crate) app: String,
    pub(crate) frame: Rect,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum ZoneOverlayResult {
    Cancelled,
    Done {
        layout_id: String,
        zones: Option<Vec<Zone>>,
    },
}

struct Session {
    label: String,
    state: ZoneOverlayState,
    on_finish: Channel<ZoneOverlayResult>,
    restore_main: bool,
}

fn valid_request(input: &ZoneOverlayInput) -> Result<(), String> {
    if input.display.trim().is_empty() || input.display.len() > 512 || input.title.len() > 2048 {
        return Err("Choose a display for the zone editor.".into());
    }
    let gaps = input.gaps;
    if [
        gaps.top,
        gaps.bottom,
        gaps.left,
        gaps.right,
        gaps.horizontal,
        gaps.vertical,
    ]
    .iter()
    .any(|gap| !(0..=1_000_000).contains(gap))
    {
        return Err("The display’s gaps are out of range.".into());
    }
    input.layout.validate()?;
    ZoneLayout::validate_all(&input.saved)
}

fn require_main(window: &WebviewWindow) -> Result<(), String> {
    if window.label() == crate::background::MAIN {
        Ok(())
    } else {
        Err("Open the zone editor from the Nimble window.".into())
    }
}

#[tauri::command]
pub(crate) async fn zone_overlay_open(
    window: WebviewWindow,
    input: ZoneOverlayInput,
    on_finish: Channel<ZoneOverlayResult>,
) -> Result<(), String> {
    require_main(&window)?;
    valid_request(&input)?;
    let app = window.app_handle().clone();
    let worker = app.clone();
    let work_area = tauri::async_runtime::spawn_blocking({
        let display = input.display.clone();
        move || {
            #[cfg(target_os = "macos")]
            crate::main_window::leave_full_screen(&window);
            crate::workspace::zone_overlay_area(&worker, &display)
        }
    })
    .await
    .map_err(|error| error.to_string())??;
    tauri::async_runtime::spawn_blocking(move || {
        let available_area = crate::bar::available_area(&input.display, work_area);
        #[cfg(target_os = "macos")]
        let windows = Some(super::macos::zone_reference_windows(work_area));
        #[cfg(windows)]
        let windows = Some(super::win32_desktop::zone_reference_windows(work_area));
        #[cfg(target_os = "linux")]
        let windows = Some(if crate::wayland::session().is_some() {
            crate::wayland::zone_reference_windows(work_area)
        } else {
            super::x11_desktop::zone_reference_windows(work_area)
        });
        #[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
        let windows = None;
        create(
            &app,
            ZoneOverlayState {
                input,
                work_area,
                available_area,
                windows,
            },
            on_finish,
        )
    })
    .await
    .map_err(|error| error.to_string())?
}

fn create(
    app: &AppHandle,
    state: ZoneOverlayState,
    on_finish: Channel<ZoneOverlayResult>,
) -> Result<(), String> {
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    let label = format!("{LABEL_PREFIX}{number}");
    let work = state.work_area;
    let builder = WebviewWindowBuilder::new(
        app,
        &label,
        WebviewUrl::App("index.html?window=zone-overlay".into()),
    )
    .title("Zone editor")
    .decorations(false)
    .shadow(false)
    .resizable(false)
    .transparent(true)
    .skip_taskbar(true)
    .always_on_top(true)
    .focused(false)
    .visible(false);
    #[cfg(target_os = "macos")]
    let builder = builder.accept_first_mouse(true);
    let main = app.get_webview_window(crate::background::MAIN);
    let restore_main = main
        .as_ref()
        .is_some_and(|window| window.is_visible().unwrap_or(false));
    {
        let mut session = SESSION.lock().unwrap();
        if session.is_some() {
            return Err("Finish editing on the display first.".into());
        }
        *session = Some(Session {
            label: label.clone(),
            state,
            on_finish,
            restore_main,
        });
    }
    let window = builder.build().map_err(|error| {
        take(&label);
        format!("Couldn’t open the zone editor on this display. {error}")
    })?;
    let placed = (|| {
        size_then_place(&window, work)?;
        if restore_main && let Some(main) = &main {
            main.hide()?;
        }
        window.show()?;
        size_then_place(&window, work)?;
        window.set_focus()
    })();
    if let Err(error) = placed {
        if let Some(session) = take(&label) {
            show_main(app, &session);
        }
        let _ = window.destroy();
        return Err(format!(
            "Couldn’t open the zone editor on this display. {error}"
        ));
    }
    Ok(())
}

fn size_then_place(window: &WebviewWindow, area: Rect) -> tauri::Result<()> {
    #[cfg(target_os = "linux")]
    {
        if crate::wayland::place_own_window(window, area) {
            return window.set_size(tauri::LogicalSize::new(area.width, area.height));
        }
        let scale = window.scale_factor().unwrap_or(1.0);
        let logical = |value: i32| (f64::from(value) / scale).round() as i32;
        crate::gnome::place_window(
            window,
            Rect {
                x: logical(area.x),
                y: logical(area.y),
                width: logical(area.width),
                height: logical(area.height),
            },
            false,
            true,
        );
    }
    if cfg!(target_os = "macos") {
        window.set_size(tauri::LogicalSize::new(area.width, area.height))?;
        window.set_position(tauri::LogicalPosition::new(area.x, area.y))
    } else {
        window.set_size(tauri::PhysicalSize::new(
            area.width as u32,
            area.height as u32,
        ))?;
        window.set_position(tauri::PhysicalPosition::new(area.x, area.y))
    }
}

fn take(label: &str) -> Option<Session> {
    SESSION
        .lock()
        .unwrap()
        .take_if(|session| session.label == label)
}

#[tauri::command]
pub(crate) fn zone_overlay_state(window: WebviewWindow) -> Result<ZoneOverlayState, String> {
    SESSION
        .lock()
        .unwrap()
        .as_ref()
        .filter(|session| session.label == window.label())
        .map(|session| session.state.clone())
        .ok_or_else(|| "The zone editor has closed.".into())
}

fn validate_result(state: &ZoneOverlayState, result: &ZoneOverlayResult) -> Result<(), String> {
    let ZoneOverlayResult::Done { layout_id, zones } = result else {
        return Ok(());
    };
    let layout = if state.input.layout.id == *layout_id {
        Some(state.input.layout.clone())
    } else {
        super::zones::preset(layout_id).or_else(|| {
            state
                .input
                .saved
                .iter()
                .find(|layout| layout.id == *layout_id)
                .cloned()
        })
    };
    let Some(mut layout) = layout else {
        return Err("Choose a zone layout.".into());
    };
    if let Some(zones) = zones {
        layout.zones.clone_from(zones);
        layout.validate()?;
    }
    Ok(())
}

fn show_main(app: &AppHandle, session: &Session) {
    if session.restore_main
        && let Some(window) = app.get_webview_window(crate::background::MAIN)
    {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn return_to_editor(app: &AppHandle, session: Session, result: ZoneOverlayResult) {
    let _ = session.on_finish.send(result);
    show_main(app, &session);
}

#[tauri::command]
pub(crate) async fn zone_overlay_finish(
    window: WebviewWindow,
    result: ZoneOverlayResult,
) -> Result<(), String> {
    validate_result(&zone_overlay_state(window.clone())?, &result)?;
    let session = take(window.label()).ok_or("The zone editor has closed.")?;
    let app = window.app_handle();
    if let Err(error) = window.destroy() {
        let mut active = SESSION.lock().unwrap();
        if active.is_none() {
            *active = Some(session);
        }
        return Err(error.to_string());
    }
    return_to_editor(app, session, result);
    Ok(())
}

#[tauri::command]
pub(crate) async fn zone_overlay_cancel(window: WebviewWindow) -> Result<(), String> {
    require_main(&window)?;
    let label = SESSION
        .lock()
        .unwrap()
        .as_ref()
        .map(|session| session.label.clone());
    if let Some(overlay) = label.and_then(|label| window.app_handle().get_webview_window(&label)) {
        zone_overlay_finish(overlay, ZoneOverlayResult::Cancelled).await?;
    }
    Ok(())
}

pub(crate) fn on_window_event(window: &tauri::Window, event: &WindowEvent) {
    #[cfg(target_os = "linux")]
    if matches!(event, WindowEvent::Destroyed)
        && window.label().starts_with(LABEL_PREFIX)
        && let Ok(title) = window.title()
    {
        crate::gnome::release_window(title);
    }
    if matches!(event, WindowEvent::Destroyed)
        && let Some(session) = take(window.label())
    {
        return_to_editor(window.app_handle(), session, ZoneOverlayResult::Cancelled);
    }
}
