use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, PhysicalPosition, Runtime,
    WebviewWindow,
};

use super::{LeaderState, lock};
use crate::bar::menu_theme::{MenuTheme, Spot, menu_theme};

pub const SETTINGS_EVENT: &str = "leader://menu-settings";
pub const LOOK_EVENT: &str = "leader://menu-look";

pub const MAX_SEE_THROUGH: u8 = 80;
pub const MAX_ROUNDNESS: u8 = 28;
/// The window is a clear canvas: the widest panel with 24 points either side,
/// and the tallest with room for a message above or below it.
const CANVAS: (f64, f64) = (424.0, 480.0);

#[derive(
    Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum Place {
    TopLeft,
    Top,
    TopRight,
    Left,
    #[default]
    Center,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
    Pointer,
}

#[derive(
    Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum Screen {
    #[default]
    Pointer,
    Main,
}

#[derive(
    Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum Motion {
    #[default]
    Lively,
    Calm,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", default)]
pub struct MenuSettings {
    pub place: Place,
    pub screen: Screen,
    /// How see-through the menu is, 0 to 80. 30 follows the bar theme.
    pub see_through: u8,
    /// The corner radius, 0 to 28. 16 follows the bar theme.
    pub roundness: u8,
    pub motion: Motion,
    pub toggle_apps: bool,
}

impl Default for MenuSettings {
    fn default() -> Self {
        Self {
            place: Place::Center,
            screen: Screen::Pointer,
            see_through: 30,
            roundness: 16,
            motion: Motion::Lively,
            toggle_apps: true,
        }
    }
}

impl MenuSettings {
    pub fn clamped(self) -> Self {
        Self {
            see_through: self.see_through.min(MAX_SEE_THROUGH),
            roundness: self.roundness.min(MAX_ROUNDNESS),
            ..self
        }
    }
}

#[derive(Default)]
pub struct MenuState {
    settings: MenuSettings,
    look: Option<Look>,
}

/// What the page needs to know about the display a menu opens on.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Look {
    theme: MenuTheme,
    /// Where the panel sits in its window.
    place: Place,
    /// The pointer as fractions of the window.
    anchor: Option<(f64, f64)>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Area {
    fn scaled(self, by: f64) -> Self {
        Self {
            x: self.x * by,
            y: self.y * by,
            width: self.width * by,
            height: self.height * by,
        }
    }

    fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }
}

pub fn pick_screen<T>(choice: Screen, pointer: Option<T>, main: Option<T>) -> Option<T> {
    match choice {
        Screen::Pointer => pointer.or(main),
        Screen::Main => main.or(pointer),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Space {
    Physical,
    Logical,
}

pub const fn space() -> Space {
    if cfg!(target_os = "windows") {
        Space::Physical
    } else {
        Space::Logical
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Display {
    pub area: Area,
    pub bounds: Area,
    pub scale: f64,
    pub main: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub pointer: Option<(f64, f64)>,
    pub screens: Vec<(Area, f64)>,
    pub bounds: Vec<Area>,
    pub main: Option<usize>,
    pub under_pointer: Option<usize>,
}

pub fn layout(space: Space, pointer: Option<(f64, f64)>, displays: &[Display]) -> Layout {
    let main = displays.iter().position(|display| display.main);
    let main_scale = main.map_or(1.0, |index| displays[index].scale);
    let (pointer, screens): (_, Vec<(Area, f64)>) = match space {
        Space::Physical => (
            pointer,
            displays
                .iter()
                .map(|display| (display.area, display.scale))
                .collect(),
        ),
        Space::Logical => (
            pointer.map(|(x, y)| (x / main_scale, y / main_scale)),
            displays
                .iter()
                .map(|display| (display.area.scaled(1.0 / display.scale), 1.0))
                .collect(),
        ),
    };
    let bounds: Vec<Area> = displays
        .iter()
        .map(|display| match space {
            Space::Physical => display.bounds,
            Space::Logical => display.bounds.scaled(1.0 / display.scale),
        })
        .collect();
    let under_pointer =
        pointer.and_then(|(x, y)| bounds.iter().position(|area| area.contains(x, y)));
    Layout {
        pointer,
        screens,
        bounds,
        main,
        under_pointer,
    }
}

pub fn window_size(space: Space, outer: (f64, f64), current: f64, target: f64) -> (f64, f64) {
    let (width, height) = (outer.0 / current, outer.1 / current);
    match space {
        Space::Logical => (width, height),
        Space::Physical => (width * target, height * target),
    }
}

pub fn overlay_size(zoom: f64) -> (f64, f64) {
    let (width, height) = CANVAS;
    let zoom = if zoom.is_finite() && zoom > 0.0 {
        zoom
    } else {
        1.0
    };
    (width * zoom, height * zoom)
}

pub fn fitted_size(space: Space, zoom: f64, target: f64, screen: Area) -> (f64, f64) {
    let (width, height) = window_size(space, overlay_size(zoom), 1.0, target);
    (
        width.min(screen.width).round(),
        height.min(screen.height).round(),
    )
}

impl Layout {
    pub fn pointer_on(&self, index: usize) -> Option<(f64, f64)> {
        self.pointer.filter(|_| self.under_pointer == Some(index))
    }
}

pub fn position(
    place: Place,
    screen: Area,
    size: (f64, f64),
    pointer: Option<(f64, f64)>,
) -> (f64, f64) {
    let (width, height) = size;
    let left = screen.x;
    let centre_x = screen.x + (screen.width - width) / 2.0;
    let right = screen.x + screen.width - width;
    let top = screen.y;
    let centre_y = screen.y + (screen.height - height) / 2.0;
    let bottom = screen.y + screen.height - height;
    let (x, y) = match place {
        Place::TopLeft => (left, top),
        Place::Top => (centre_x, top),
        Place::TopRight => (right, top),
        Place::Left => (left, centre_y),
        Place::Center => (centre_x, centre_y),
        Place::Right => (right, centre_y),
        Place::BottomLeft => (left, bottom),
        Place::Bottom => (centre_x, bottom),
        Place::BottomRight => (right, bottom),
        Place::Pointer => match pointer {
            Some((px, py)) => (px - width / 2.0, py - height / 2.0),
            None => (centre_x, centre_y),
        },
    };
    (
        clamp(x, screen.x, screen.x + screen.width - width),
        clamp(y, screen.y, screen.y + screen.height - height),
    )
}

fn clamp(value: f64, low: f64, high: f64) -> f64 {
    value.min(high).max(low).round()
}

#[cfg_attr(not(target_os = "linux"), allow(clippy::missing_const_for_fn))]
pub fn wayland() -> bool {
    #[cfg(target_os = "linux")]
    {
        std::env::var("XDG_SESSION_TYPE").is_ok_and(|kind| kind == "wayland")
            || std::env::var_os("WAYLAND_DISPLAY").is_some_and(|value| !value.is_empty())
            || std::env::var_os("WAYLAND_SOCKET").is_some()
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

pub fn start<R: Runtime>(app: &AppHandle<R>) {
    let settings = saved(app);
    {
        let state = app.state::<LeaderState>();
        let mut menu = lock(&state.menu);
        menu.settings = settings;
    }
}

pub const SETTING: &str = "menu";

fn saved<R: Runtime>(app: &AppHandle<R>) -> MenuSettings {
    app.try_state::<crate::runtime::RuntimeState>()
        .and_then(|runtime| runtime.setting(SETTING))
        .and_then(|value| serde_json::from_value::<MenuSettings>(value).ok())
        .unwrap_or_default()
        .clamped()
}

pub fn reapply<R: Runtime>(app: &AppHandle<R>) {
    let next = saved(app);
    if settings(app) != next {
        let _ = set(app, next);
    }
}

pub fn settings<R: Runtime>(app: &AppHandle<R>) -> MenuSettings {
    lock(&app.state::<LeaderState>().menu).settings
}

pub fn set<R: Runtime>(app: &AppHandle<R>, next: MenuSettings) -> Result<MenuSettings, String> {
    let next = next.clamped();
    let state = app.state::<LeaderState>();
    let mut menu = lock(&state.menu);
    if let Some(runtime) = app.try_state::<crate::runtime::RuntimeState>()
        && saved(app) != next
    {
        let value = serde_json::to_value(next).map_err(|e| e.to_string())?;
        runtime.set_setting(SETTING, value)?;
    }
    menu.settings = next;
    let _ = app.emit(SETTINGS_EVENT, next);
    Ok(next)
}

pub fn look<R: Runtime>(app: &AppHandle<R>) -> Option<Look> {
    lock(&app.state::<LeaderState>().menu).look.clone()
}

/// Tells the page what the next menu wears and where its panel sits, if that changed.
fn wear<R: Runtime>(app: &AppHandle<R>, look: &Look) {
    let state = app.state::<LeaderState>();
    let mut menu = lock(&state.menu);
    if menu.look.as_ref() != Some(look) {
        let _ = app.emit(LOOK_EVENT, look);
        menu.look = Some(look.clone());
    }
}

/// Where the menu goes, worked out before it shows.
pub struct Placement {
    /// The window's size in points, and its corner unless the compositor places it.
    points: (f64, f64),
    at: Option<(f64, f64)>,
    look: Look,
}

/// Wherever the desktop places the window, its panel goes in the middle.
fn unplaced<R: Runtime>(app: &AppHandle<R>) -> Placement {
    Placement {
        points: overlay_size(crate::appearance::zoom(app)),
        at: None,
        look: Look {
            theme: menu_theme(app, &Spot::InUse),
            place: Place::Center,
            anchor: None,
        },
    }
}

/// The pointer within the window, as fractions of its size.
fn anchor(pointer: (f64, f64), at: (f64, f64), size: (f64, f64)) -> (f64, f64) {
    let fraction = |value: f64, from: f64, length: f64| {
        (((value - from) / length.max(1.0)).clamp(0.0, 1.0) * 1000.0).round() / 1000.0
    };
    (
        fraction(pointer.0, at.0, size.0),
        fraction(pointer.1, at.1, size.1),
    )
}

fn plan<R: Runtime>(app: &AppHandle<R>) -> Placement {
    #[cfg(target_os = "linux")]
    let placed_by_gnome = crate::gnome::ready();
    #[cfg(not(target_os = "linux"))]
    let placed_by_gnome = false;
    if wayland() && !placed_by_gnome {
        return unplaced(app);
    }
    let settings = settings(app);
    let zoom = crate::appearance::zoom(app);
    let main = app.primary_monitor().ok().flatten();
    let displays: Vec<Display> = app
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|monitor| {
            let work = monitor.work_area();
            let (at, size) = (monitor.position(), monitor.size());
            Display {
                bounds: Area {
                    x: f64::from(at.x),
                    y: f64::from(at.y),
                    width: f64::from(size.width),
                    height: f64::from(size.height),
                },
                area: Area {
                    x: f64::from(work.position.x),
                    y: f64::from(work.position.y),
                    width: f64::from(work.size.width),
                    height: f64::from(work.size.height),
                },
                scale: monitor.scale_factor(),
                main: main.as_ref().is_some_and(|main| {
                    main.position() == monitor.position() && main.size() == monitor.size()
                }),
            }
        })
        .collect();
    let space = space();
    let pointer = app.cursor_position().ok().map(|p| (p.x, p.y));
    let layout = layout(space, pointer, &displays);
    let chosen = pick_screen(settings.screen, layout.under_pointer, layout.main)
        .or((!layout.screens.is_empty()).then_some(0));
    let Some(index) = chosen else {
        return unplaced(app);
    };
    let (screen, scale) = layout.screens[index];
    let size = fitted_size(space, zoom, scale, screen);
    let points = match space {
        Space::Physical => (size.0 / scale, size.1 / scale),
        Space::Logical => size,
    };
    let pointer = layout.pointer_on(index);
    let at = position(settings.place, screen, size, pointer);
    let bounds = |area: Area| [area.x, area.y, area.width, area.height];
    let points_of = |display: &Display| bounds(display.bounds.scaled(1.0 / display.scale));
    let here = &displays[index];
    let main = &displays[layout.main.unwrap_or(index)];
    Placement {
        points,
        at: Some(at),
        look: Look {
            theme: menu_theme(
                app,
                &Spot::Display(vec![
                    (bounds(here.bounds), bounds(main.bounds)),
                    (points_of(here), points_of(main)),
                ]),
            ),
            place: settings.place,
            anchor: (settings.place == Place::Pointer)
                .then(|| pointer.map(|pointer| anchor(pointer, at, size)))
                .flatten(),
        },
    }
}

/// Sends the page the look of the menu about to open, so its first frame wears it.
pub fn announce<R: Runtime>(app: &AppHandle<R>) -> Placement {
    let placement = plan(app);
    wear(app, &placement.look);
    placement
}

#[cfg(target_os = "linux")]
pub fn place<R: Runtime>(app: &AppHandle<R>, overlay: &WebviewWindow<R>) {
    let placement = plan(app);
    wear(app, &placement.look);
    place_at(overlay, &placement);
}

pub fn place_at<R: Runtime>(overlay: &WebviewWindow<R>, placement: &Placement) {
    let Placement { points, at, .. } = *placement;
    let _ = overlay.set_size(LogicalSize::new(points.0, points.1));
    let Some((x, y)) = at else {
        // A layer surface with no anchors is centred on the active display by
        // the compositor; an ordinary window is centred as best GTK can.
        if !super::panel::is_layer() {
            let _ = overlay.center();
        }
        return;
    };
    let space = space();
    let _ = match space {
        Space::Physical => overlay.set_position(PhysicalPosition::new(x as i32, y as i32)),
        Space::Logical => overlay.set_position(LogicalPosition::new(x, y)),
    };
    #[cfg(target_os = "linux")]
    {
        let scale = match space {
            Space::Physical => overlay.scale_factor().unwrap_or(1.0),
            Space::Logical => 1.0,
        };
        crate::gnome::place_window(
            overlay,
            crate::tiling::Rect {
                x: (x / scale).round() as i32,
                y: (y / scale).round() as i32,
                width: points.0.round() as i32,
                height: points.1.round() as i32,
            },
            false,
            true,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Area = Area {
        x: 0.0,
        y: 0.0,
        width: 1920.0,
        height: 1080.0,
    };
    const MENU: (f64, f64) = CANVAS;

    #[test]
    fn the_menu_opens_centred_on_the_pointer_s_screen_by_default() {
        let settings = MenuSettings::default();
        assert_eq!(settings.place, Place::Center);
        assert_eq!(settings.screen, Screen::Pointer);
        assert_eq!(settings.motion, Motion::Lively);
    }

    #[test]
    fn a_partial_or_out_of_range_file_keeps_defaults_and_limits() {
        let loaded = serde_json::from_str::<MenuSettings>(
            r#"{"place":"bottom","seeThrough":200,"roundness":99}"#,
        )
        .unwrap()
        .clamped();
        assert_eq!(loaded.place, Place::Bottom);
        assert_eq!(loaded.screen, Screen::Pointer);
        assert_eq!(loaded.see_through, MAX_SEE_THROUGH);
        assert_eq!(loaded.roundness, MAX_ROUNDNESS);
        assert!(loaded.toggle_apps);
    }

    #[test]
    fn settings_cross_the_bridge_in_camel_case() {
        let value = serde_json::to_value(MenuSettings {
            place: Place::BottomLeft,
            ..MenuSettings::default()
        })
        .unwrap();
        assert_eq!(
            value,
            serde_json::json!({ "place": "bottomLeft", "screen": "pointer", "seeThrough": 30, "roundness": 16, "motion": "lively", "toggleApps": true })
        );
        assert!(
            serde_json::from_value::<MenuSettings>(serde_json::json!({ "place": "nowhere" }))
                .is_err()
        );
    }

    #[test]
    fn the_chosen_screen_falls_back_to_the_other() {
        let main = Some(SCREEN);
        let side = Some(Area {
            x: 1920.0,
            ..SCREEN
        });
        assert_eq!(pick_screen(Screen::Pointer, side, main), side);
        assert_eq!(pick_screen(Screen::Main, side, main), main);
        assert_eq!(pick_screen(Screen::Pointer, None, main), main);
        assert_eq!(pick_screen(Screen::Main, side, None), side);
        assert_eq!(pick_screen::<Area>(Screen::Main, None, None), None);
    }

    fn display(x: f64, y: f64, width: f64, height: f64, scale: f64, main: bool) -> Display {
        let area = Area {
            x,
            y,
            width,
            height,
        };
        Display {
            area,
            bounds: area,
            scale,
            main,
        }
    }

    #[test]
    fn a_saved_style_is_ignored_and_dropped_while_the_rest_is_kept() {
        for style in ["glassList", "keyGrid", "dock", "ring"] {
            let loaded: MenuSettings = serde_json::from_value(serde_json::json!({
                "style": style, "place": "topLeft", "screen": "main", "seeThrough": 55, "roundness": 4, "motion": "calm", "toggleApps": false
            }))
            .unwrap();
            assert_eq!(
                serde_json::to_value(loaded).unwrap(),
                serde_json::json!({ "place": "topLeft", "screen": "main", "seeThrough": 55, "roundness": 4, "motion": "calm", "toggleApps": false })
            );
        }
    }

    #[test]
    fn the_nine_spots_reach_the_edges_because_the_panel_keeps_its_own_margin() {
        let at = |place| position(place, SCREEN, MENU, None);
        assert_eq!(at(Place::TopLeft), (0.0, 0.0));
        assert_eq!(at(Place::Top), (748.0, 0.0));
        assert_eq!(at(Place::TopRight), (1496.0, 0.0));
        assert_eq!(at(Place::Left), (0.0, 300.0));
        assert_eq!(at(Place::Center), (748.0, 300.0));
        assert_eq!(at(Place::Right), (1496.0, 300.0));
        assert_eq!(at(Place::BottomLeft), (0.0, 600.0));
        assert_eq!(at(Place::Bottom), (748.0, 600.0));
        assert_eq!(at(Place::BottomRight), (1496.0, 600.0));
    }

    #[test]
    fn the_pointer_spot_stays_on_screen_and_says_where_the_pointer_is() {
        let at = |pointer| position(Place::Pointer, SCREEN, MENU, Some(pointer));
        assert_eq!(at((1000.0, 500.0)), (788.0, 260.0));
        assert_eq!(
            anchor((1000.0, 500.0), at((1000.0, 500.0)), MENU),
            (0.5, 0.5)
        );
        assert_eq!(at((1910.0, 5.0)), (1496.0, 0.0));
        assert_eq!(
            anchor((1910.0, 5.0), at((1910.0, 5.0)), MENU),
            (0.976, 0.01)
        );
        assert_eq!(position(Place::Pointer, SCREEN, MENU, None), (748.0, 300.0));
    }

    #[test]
    fn the_window_follows_the_text_size_and_scale_and_fits_the_screen() {
        assert_eq!(overlay_size(2.0), (848.0, 960.0));
        assert_eq!(overlay_size(0.0), CANVAS);
        assert_eq!(
            fitted_size(Space::Logical, 1.1, 2.0, SCREEN),
            (466.0, 528.0)
        );
        assert_eq!(
            fitted_size(Space::Physical, 1.0, 1.5, SCREEN),
            (636.0, 720.0)
        );
        let tiny = Area {
            x: 10.0,
            y: 10.0,
            width: 300.0,
            height: 200.0,
        };
        let size = fitted_size(Space::Logical, 1.0, 1.0, tiny);
        assert_eq!(size, (300.0, 200.0));
        assert_eq!(position(Place::BottomRight, tiny, size, None), (10.0, 10.0));
        assert_eq!(position(Place::BottomRight, tiny, MENU, None), (10.0, 10.0));
    }

    #[test]
    fn a_pointer_over_the_menu_bar_or_dock_opens_the_menu_beside_it() {
        let mac = Display {
            area: Area {
                x: 0.0,
                y: 76.0,
                width: 4112.0,
                height: 2462.0,
            },
            bounds: Area {
                x: 0.0,
                y: 0.0,
                width: 4112.0,
                height: 2658.0,
            },
            scale: 2.0,
            main: true,
        };
        let at = |pointer| {
            let placed = layout(Space::Logical, Some(pointer), &[mac]);
            assert_eq!(placed.under_pointer, Some(0));
            let (area, _) = placed.screens[0];
            position(Place::Pointer, area, MENU, placed.pointer_on(0))
        };
        assert_eq!(at((2000.0, 60.0)), (788.0, 38.0));
        assert_eq!(at((20.0, 20.0)), (0.0, 38.0));
        assert_eq!(at((2000.0, 2620.0)), (788.0, 38.0 + 1231.0 - 480.0));
        let nowhere = layout(Space::Logical, Some((-500.0, 0.0)), &[mac]);
        assert_eq!(nowhere.pointer_on(0), None);
    }

    #[test]
    fn mixed_scale_screens_are_compared_in_logical_points() {
        let displays = [
            display(0.0, 0.0, 3024.0, 1964.0, 2.0, true),
            display(1512.0, 0.0, 1920.0, 1080.0, 1.0, false),
        ];
        let on_laptop = layout(Space::Logical, Some((2000.0, 1000.0)), &displays);
        assert_eq!(on_laptop.pointer, Some((1000.0, 500.0)));
        assert_eq!(on_laptop.under_pointer, Some(0));
        assert_eq!(on_laptop.main, Some(0));
        let (area, _) = on_laptop.screens[0];
        assert_eq!((area.width, area.height), (1512.0, 982.0));
        assert_eq!(position(Place::TopRight, area, MENU, None), (1088.0, 0.0));
        let on_external = layout(Space::Logical, Some((4000.0, 400.0)), &displays);
        assert_eq!(on_external.under_pointer, Some(1));
        let (area, _) = on_external.screens[1];
        assert_eq!(
            position(Place::Pointer, area, MENU, on_external.pointer_on(1)),
            (1788.0, 0.0)
        );
    }

    #[test]
    fn a_windows_menu_is_sized_in_the_pixels_of_the_screen_it_opens_on() {
        let displays = [
            display(0.0, 0.0, 1920.0, 1040.0, 1.0, true),
            display(1920.0, 0.0, 3840.0, 2080.0, 2.0, false),
        ];
        let placed = layout(Space::Physical, Some((3000.0, 500.0)), &displays);
        assert_eq!(placed.pointer, Some((3000.0, 500.0)));
        assert_eq!(placed.under_pointer, Some(1));
        let (area, scale) = placed.screens[1];
        let size = fitted_size(Space::Physical, 1.0, scale, area);
        assert_eq!(size, (848.0, 960.0));
        assert_eq!(
            position(Place::BottomRight, area, size, None),
            (1920.0 + 3840.0 - 848.0, 2080.0 - 960.0)
        );
        let lost = layout(Space::Physical, Some((-50.0, -50.0)), &displays);
        assert_eq!(lost.under_pointer, None);
        assert_eq!(layout(Space::Logical, None, &[]).main, None);
    }
}
