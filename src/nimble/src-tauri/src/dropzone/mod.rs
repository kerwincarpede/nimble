//! The preview of where a dragged window would land.
//!
//! `follow` asks the manager for the preview, and this module turns it into
//! click-through overlay windows, one for each display and one for zones.
//! The page in `src/dropzone` draws what each is told to show. A system
//! implements [`Preview`] for its `System`, which creates and stacks them.
//! Everything else is shared.

use std::sync::{Mutex, OnceLock};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use crate::tiling::Rect;
use crate::tiling::dropzone::{OverlayOrder, Zone};
use crate::tiling::placement::ZonePreview;
use crate::tiling::zones::Modifiers;

#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod system;
#[cfg(target_os = "linux")]
#[path = "x11.rs"]
mod system;
#[cfg(windows)]
#[path = "windows.rs"]
mod system;

pub const LABEL_PREFIX: &str = "dropzone-";

const ZONES_LABEL: &str = "dropzone-zones";

pub const STATE_EVENT: &str = "dropzone://state";

#[derive(Clone, Debug, PartialEq)]
pub enum DropPreview {
    Tile(Rect, Zone, OverlayOrder),
    Zones(Rect, ZonePreview, Option<u32>),
}

impl DropPreview {
    fn window(&self) -> Option<u32> {
        match self {
            Self::Tile(_, _, OverlayOrder::Above(window) | OverlayOrder::Below(window)) => {
                Some(*window)
            }
            Self::Tile(_, _, OverlayOrder::Front) => None,
            Self::Zones(_, _, dragged) => *dragged,
        }
    }
}

/// What each system does with an overlay window. All of it runs on the main
/// thread.
pub(crate) trait Preview {
    /// A hidden, transparent window showing `index.html?window=dropzone`
    /// with its label. It never takes focus, clicks or a place on the
    /// taskbar.
    fn create(app: &AppHandle, label: &str) -> Option<WebviewWindow>;

    /// Shows or hides the window and stacks it. A swap or an insert sits
    /// under the dragged window (`Below` its `Desktop::window_number`), or
    /// over the target where that is in front (`Above`). Zones go in front
    /// of everything.
    fn order(window: &WebviewWindow, state: &ZoneState, order: OverlayOrder);

    /// Transparent windows are drawn solid here, so only the outlines in
    /// `state` may be left visible.
    fn solid() -> bool {
        false
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ZoneState {
    pub label: String,
    pub rect: Option<Rect>,
    pub swap: bool,
    pub(crate) radius: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) zones: Option<ZonePreview>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) solid: bool,
}

impl ZoneState {
    fn hidden(label: String) -> Self {
        Self {
            label,
            rect: None,
            swap: false,
            radius: 0.0,
            zones: None,
            solid: false,
        }
    }

    pub(crate) fn visible(&self) -> bool {
        self.rect.is_some() || self.zones.is_some()
    }

    /// Turns frames measured from the overlay's corner into the page's own
    /// pixels.
    fn scaled(mut self, css: f64) -> Self {
        let scale = |rect: &mut Rect| {
            let by = |value: i32| (f64::from(value) * css).round() as i32;
            *rect = Rect {
                x: by(rect.x),
                y: by(rect.y),
                width: by(rect.width),
                height: by(rect.height),
            };
        };
        if css != 1.0 {
            self.rect.iter_mut().for_each(scale);
            self.zones
                .iter_mut()
                .flat_map(|preview| &mut preview.zones)
                .for_each(|zone| scale(&mut zone.rect));
        }
        self
    }
}

/// A display's area in the desktop's own units, and the page pixels in each.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Display {
    area: Rect,
    css: f64,
}

impl Display {
    fn new((x, y, width, height): (i32, i32, u32, u32), scale: f64) -> Self {
        let scale = scale.max(f64::MIN_POSITIVE);
        if !cfg!(target_os = "macos") {
            return Self {
                area: Rect {
                    x,
                    y,
                    width: width as i32,
                    height: height as i32,
                },
                css: 1.0 / scale,
            };
        }
        let points = |value: f64| (value / scale).round() as i32;
        Self {
            area: Rect {
                x: points(f64::from(x)),
                y: points(f64::from(y)),
                width: points(f64::from(width)),
                height: points(f64::from(height)),
            },
            css: 1.0,
        }
    }
}

pub fn states_for(displays: &[(String, Rect)], zone: Option<(Rect, Zone)>) -> Vec<ZoneState> {
    let home = zone.and_then(|(rect, _)| {
        let (x, y) = rect.centre();
        displays.iter().position(|(_, area)| area.contains(x, y))
    });
    displays
        .iter()
        .enumerate()
        .map(|(index, (label, area))| {
            let shown = zone.filter(|_| home == Some(index));
            ZoneState {
                rect: shown.map(|(rect, _)| Rect {
                    x: rect.x - area.x,
                    y: rect.y - area.y,
                    ..rect
                }),
                swap: shown.is_some_and(|(_, zone)| zone == Zone::Swap),
                ..ZoneState::hidden(label.clone())
            }
        })
        .collect()
}

fn zones_state(label: String, area: Rect, mut zones: ZonePreview) -> ZoneState {
    for zone in &mut zones.zones {
        zone.rect.x -= area.x;
        zone.rect.y -= area.y;
    }
    ZoneState {
        zones: Some(zones),
        ..ZoneState::hidden(label)
    }
}

static CURRENT: Mutex<Vec<ZoneState>> = Mutex::new(Vec::new());
static SHOWN: Mutex<Option<DropPreview>> = Mutex::new(None);
static APP: OnceLock<AppHandle> = OnceLock::new();

#[tauri::command]
pub fn dropzone_state(label: String) -> ZoneState {
    CURRENT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .find(|state| state.label == label)
        .cloned()
        .unwrap_or_else(|| ZoneState {
            solid: system::System::solid(),
            ..ZoneState::hidden(label)
        })
}

#[cfg(feature = "desktop-tests")]
pub(crate) fn current_states() -> Vec<ZoneState> {
    CURRENT.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn install(app: AppHandle) {
    let _ = APP.set(app);
}

/// Shows where the dragged window would land with these keys held, or hides
/// the preview.
pub(crate) fn follow(modifiers: Option<Modifiers>) {
    let Some(app) = APP.get() else {
        return;
    };
    let zone = if let Some(modifiers) = modifiers {
        match crate::manager::drag_preview(modifiers) {
            Ok(zone) => zone,
            Err(crate::manager::Busy) => return,
        }
    } else {
        None
    };
    {
        let mut shown = SHOWN.lock().unwrap_or_else(|e| e.into_inner());
        if *shown == zone {
            return;
        }
        *shown = zone.clone();
    }
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || show::<system::System>(&handle, zone));
}

/// Creates the hidden windows ahead of the first drag, where a page takes
/// longer to load than a drag takes.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(crate) fn prepare() {
    let Some(app) = APP.get() else {
        return;
    };
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let displays = displays(&handle);
        for (index, display) in displays.iter().enumerate() {
            overlay::<system::System>(&handle, &format!("{LABEL_PREFIX}{index}"), display.area);
        }
        if let Some(display) = displays.first() {
            overlay::<system::System>(&handle, ZONES_LABEL, display.area);
        }
    });
}

fn displays(app: &AppHandle) -> Vec<Display> {
    app.available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|monitor| {
            let (position, size) = (monitor.position(), monitor.size());
            Display::new(
                (position.x, position.y, size.width, size.height),
                monitor.scale_factor(),
            )
        })
        .collect()
}

fn overlay<P: Preview>(app: &AppHandle, label: &str, area: Rect) -> Option<WebviewWindow> {
    let window = app
        .get_webview_window(label)
        .or_else(|| P::create(app, label))?;
    if cfg!(target_os = "macos") {
        let _ = window.set_size(tauri::LogicalSize::new(area.width, area.height));
        let _ = window.set_position(tauri::LogicalPosition::new(area.x, area.y));
    } else {
        let _ = window.set_position(tauri::PhysicalPosition::new(area.x, area.y));
        let _ = window.set_size(tauri::PhysicalSize::new(area.width, area.height));
    }
    Some(window)
}

fn show<P: Preview>(app: &AppHandle, preview: Option<DropPreview>) {
    let order = match &preview {
        Some(DropPreview::Tile(_, _, order)) => *order,
        _ => OverlayOrder::Front,
    };
    let radius = preview.as_ref().map_or(0.0, |preview| {
        crate::highlight::window_radius(preview.window())
    });
    let mut states = match preview {
        Some(DropPreview::Tile(rect, zone, _)) => {
            let mut areas = Vec::new();
            let mut scales = Vec::new();
            for (index, display) in displays(app).into_iter().enumerate() {
                let label = format!("{LABEL_PREFIX}{index}");
                if overlay::<P>(app, &label, display.area).is_some() {
                    areas.push((label, display.area));
                    scales.push(display.css);
                }
            }
            states_for(&areas, Some((rect, zone)))
                .into_iter()
                .zip(scales)
                .map(|(state, css)| state.scaled(css))
                .collect()
        }
        Some(DropPreview::Zones(area, zones, _)) => {
            let label = ZONES_LABEL.to_owned();
            let (x, y) = area.centre();
            let css = if cfg!(target_os = "macos") {
                1.0
            } else {
                displays(app)
                    .iter()
                    .find(|display| display.area.contains(x, y))
                    .map_or(1.0, |display| display.css)
            };
            overlay::<P>(app, &label, area)
                .map(|_| zones_state(label, area, zones).scaled(css))
                .into_iter()
                .collect()
        }
        None => Vec::new(),
    };
    let solid = P::solid();
    for state in &mut states {
        state.solid = solid;
        state.radius = radius;
    }
    *CURRENT.lock().unwrap_or_else(|e| e.into_inner()) = states.clone();
    for (label, window) in app.webview_windows() {
        if !label.starts_with(LABEL_PREFIX) {
            continue;
        }
        let state = states
            .iter()
            .find(|state| state.label == label)
            .cloned()
            .unwrap_or_else(|| ZoneState {
                solid,
                ..ZoneState::hidden(label.clone())
            });
        let _ = window.emit_to(label.as_str(), STATE_EVENT, &state);
        P::order(&window, &state, order);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tiling::dropzone::Edge;

    fn area(x: i32) -> Rect {
        Rect {
            x,
            y: 0,
            width: 1000,
            height: 800,
        }
    }

    fn displays() -> Vec<(String, Rect)> {
        vec![("a".into(), area(0)), ("b".into(), area(1000))]
    }

    #[test]
    fn the_zone_shows_only_on_its_display_and_relative_to_it() {
        let tile = Rect {
            x: 1100,
            y: 50,
            width: 400,
            height: 300,
        };
        let states = states_for(&displays(), Some((tile, Zone::Insert(Edge::Left))));
        assert_eq!(states[0].rect, None);
        assert_eq!(
            states[1].rect,
            Some(Rect {
                x: 100,
                y: 50,
                width: 400,
                height: 300
            })
        );
        assert!(!states[1].swap);
    }

    #[test]
    fn a_swap_is_marked_and_no_zone_clears_every_display() {
        let tile = area(0);
        let states = states_for(&displays(), Some((tile, Zone::Swap)));
        assert!(states[0].swap && states[0].rect.is_some());
        let none = states_for(&displays(), None);
        assert!(none.iter().all(|s| s.rect.is_none() && !s.swap));
    }

    #[test]
    fn frames_are_drawn_in_the_page_s_pixels_on_a_scaled_display() {
        let tile = Rect {
            x: 1100,
            y: 50,
            width: 401,
            height: 300,
        };
        let halved = |x| Rect {
            x,
            y: 25,
            width: 201,
            height: 150,
        };
        let states = states_for(&displays(), Some((tile, Zone::Swap)));
        assert_eq!(states[1].clone().scaled(0.5).rect, Some(halved(50)));
        assert_eq!(states[1].clone().scaled(1.0), states[1]);
        let preview = ZonePreview {
            layout: "Halves".into(),
            workspace: None,
            switches_layout: false,
            zones: vec![crate::tiling::placement::ZoneTarget {
                rect: tile,
                number: 1,
                occupants: 0,
            }],
            selected: Some(0),
        };
        let state = zones_state("z".into(), area(1000), preview).scaled(0.5);
        assert_eq!(state.zones.unwrap().zones[0].rect, halved(50));
    }

    #[test]
    fn a_display_is_measured_in_the_desktop_s_own_units() {
        let display = Display::new((200, 100, 2000, 1600), 2.0);
        if cfg!(target_os = "macos") {
            assert_eq!((display.area.x, display.area.width), (100, 1000));
            assert_eq!(display.css, 1.0);
        } else {
            assert_eq!((display.area.x, display.area.width), (200, 2000));
            assert_eq!(display.css, 0.5);
        }
    }

    #[test]
    fn a_preview_takes_its_corners_from_the_window_it_sits_beside() {
        let tile = |order| DropPreview::Tile(area(0), Zone::Swap, order).window();
        assert_eq!(tile(OverlayOrder::Below(7)), Some(7));
        assert_eq!(tile(OverlayOrder::Above(9)), Some(9));
        assert_eq!(tile(OverlayOrder::Front), None);
        let zones = ZonePreview {
            layout: "Halves".into(),
            workspace: None,
            switches_layout: false,
            zones: Vec::new(),
            selected: None,
        };
        assert_eq!(
            DropPreview::Zones(area(0), zones, Some(5)).window(),
            Some(5)
        );
        let state = ZoneState {
            radius: 8.0,
            ..ZoneState::hidden("a".into())
        };
        let sent = serde_json::to_value(state.scaled(0.5)).unwrap();
        assert_eq!(sent["radius"], 8.0, "the page's own pixels already");
    }

    #[test]
    fn the_page_hears_about_solid_windows_only_where_they_are() {
        let state = ZoneState::hidden("a".into());
        let sent = serde_json::to_value(&state).unwrap();
        assert!(sent.get("solid").is_none() && sent.get("zones").is_none());
        assert!(!state.visible());
        let solid = ZoneState {
            solid: true,
            ..state
        };
        assert_eq!(serde_json::to_value(&solid).unwrap()["solid"], true);
    }
}
