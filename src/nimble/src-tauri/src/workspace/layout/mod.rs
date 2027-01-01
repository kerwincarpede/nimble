use std::cell::OnceCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::runtime::action::{AppId, Platform, Target};

use super::{apps, profiles::Profile};

#[cfg(any(target_os = "windows", test))]
mod display_names;
#[cfg(any(target_os = "linux", target_os = "windows"))]
pub(super) mod leader;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
mod managed;
#[cfg(target_os = "macos")]
pub(crate) use macos::{display_uuid, screen_number};
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "linux")]
mod x11;

#[cfg(target_os = "macos")]
pub(super) use macos::{Desktop, focused_app, last_app, window_manager_conflict};
#[cfg(target_os = "windows")]
pub(crate) use windows::cached_display_names;
#[cfg(target_os = "windows")]
pub(super) use windows::{Desktop, display_dpi, frame_app_id};
#[cfg(target_os = "linux")]
pub(super) mod linux;
#[cfg(target_os = "linux")]
pub(super) use linux::Desktop;
#[cfg(target_os = "linux")]
mod wayland;
#[cfg(target_os = "linux")]
pub(crate) use x11::desktop_entry_named;

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
mod unsupported;
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
pub(super) use unsupported::Desktop;

pub(super) const WINDOW_WAIT: Duration = Duration::from_secs(4);
pub(super) const NO_WINDOW: &str =
    "No matching window was found. Check the application ID and exact window title.";
pub(super) const NO_TITLED_WINDOW: &str = "No window is titled";
pub(super) const NO_FOLDER_WINDOW: &str = "No open window shows the folder";
pub(super) const WINDOW_CHANGED: &str = "The window changed before it could be moved.";
pub(super) const POLL: Duration = Duration::from_millis(125);

pub(super) const WAYLAND_GUIDANCE: &str = "Native window placement is unavailable on Wayland. Configure a compositor command to arrange windows.";

pub(super) const WAYLAND_CAPTURE: &str =
    "Wayland doesn't let Nimble see other apps' windows. Start blank instead.";

pub(super) const EXCLUDED_PLACEMENT: &str = "Excluded · not positioned";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct WindowIdentity {
    pub(super) app: Option<AppId>,
    pub(super) app_name: Option<String>,
    pub(super) wm_class: Option<String>,
}

pub(super) fn is_app_excluded(
    tiling: &crate::tiling::TilingConfig,
    platform: Platform,
    app: &AppId,
    identity: &WindowIdentity,
) -> bool {
    if tiling.excludes_app(
        platform,
        app,
        identity.app_name.as_deref(),
        identity.wm_class.as_deref(),
    ) {
        return true;
    }
    identity.app.as_ref().is_some_and(|resolved| {
        tiling.excludes_app(
            platform,
            resolved,
            identity.app_name.as_deref(),
            identity.wm_class.as_deref(),
        )
    })
}

pub(super) fn excluded_apps(apps: &[AppId], tiling: &crate::tiling::TilingConfig) -> Vec<bool> {
    let platform = Platform::current();
    apps.iter()
        .map(|app| is_app_excluded(tiling, platform, app, &resolve_identity(app)))
        .collect()
}

#[cfg(target_os = "macos")]
fn resolve_identity(app: &AppId) -> WindowIdentity {
    macos::app_identity(app)
}

#[cfg(target_os = "linux")]
fn resolve_identity(app: &AppId) -> WindowIdentity {
    x11::app_identity(app)
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn resolve_identity(_app: &AppId) -> WindowIdentity {
    WindowIdentity::default()
}

const CAPTURE_TIME: Duration = Duration::from_secs(5);
const MAX_CAPTURED_APPS: usize = 100;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SavedLayout {
    pub(super) platform: Platform,
    pub(super) displays: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) display_names: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) display_work_areas: BTreeMap<String, Rect>,
    pub(super) placements: Vec<Placement>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct Placement {
    pub(super) id: String,
    pub(super) item_id: String,
    pub(super) title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(super) display_id: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) preferred_displays: Vec<PreferredDisplay>,
    pub(super) rect: RelativeRect,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "workspace")]
    #[schemars(rename = "workspace")]
    pub(super) desk: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
pub(super) struct PreferredDisplay {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) id: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
pub(super) struct RelativeRect {
    pub(super) x: u8,
    pub(super) y: u8,
    pub(super) width: u8,
    pub(super) height: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct Rect {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) width: i32,
    pub(crate) height: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Display {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) work_area: Rect,
    pub(super) primary: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) former_name: Option<String>,
    #[serde(flatten)]
    pub(super) screen: Screen,
    #[cfg(target_os = "macos")]
    #[serde(skip)]
    pub(super) app_kit: Option<AppKitDisplay>,
}

#[cfg(any(target_os = "windows", test))]
const MONITOR_MAKERS: [(&str, &str); 15] = [
    ("ACR", "Acer"),
    ("AOC", "AOC"),
    ("APP", "Apple"),
    ("AUS", "ASUS"),
    ("BNQ", "BenQ"),
    ("DEL", "Dell"),
    ("GBT", "Gigabyte"),
    ("GSM", "LG"),
    ("HWP", "HP"),
    ("LEN", "Lenovo"),
    ("MSI", "MSI"),
    ("PHL", "Philips"),
    ("SAM", "Samsung"),
    ("SNY", "Sony"),
    ("VSC", "ViewSonic"),
];

#[cfg(any(target_os = "windows", test))]
pub(super) fn plug_and_play_name(device_path: &str) -> Option<String> {
    let mut parts = device_path.split('#');
    let class = parts.next()?;
    let hardware = parts.next()?;
    let (maker, product) = hardware.split_at_checked(3)?;
    let usable = class.to_ascii_lowercase().ends_with("display")
        && maker.bytes().all(|byte| byte.is_ascii_uppercase())
        && product.len() == 4
        && product.bytes().all(|byte| byte.is_ascii_hexdigit());
    if !usable {
        return None;
    }
    let maker = MONITOR_MAKERS
        .iter()
        .find_map(|(code, name)| (*code == maker).then_some(*name))
        .unwrap_or(maker);
    Some(format!("{maker} {}", product.to_ascii_uppercase()))
}

pub(super) fn real_display_name(name: &str) -> Option<&str> {
    let name = name.trim();
    let lower = name.to_ascii_lowercase();
    let numbered = |stem: &str| {
        lower.strip_prefix(stem).is_some_and(|suffix| {
            let suffix = suffix.strip_prefix(['-', ' ']).unwrap_or(suffix);
            !suffix.is_empty()
                && suffix
                    .split('-')
                    .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
        })
    };
    let connectors = [
        "displayport",
        "hdmi-a",
        "hdmi-b",
        "hdmi",
        "dvi-d",
        "dvi-i",
        "dvi-a",
        "dvi",
        "edp",
        "dp",
        "vga",
        "lvds",
        "dsi",
        "usb-c",
        "virtual",
        "display",
        "monitor",
        "unknown",
        "screen",
        "default",
        "xwayland",
        "none",
        "dummy",
        "svideo",
        "composite",
        "component",
        "tv",
        "vbox",
    ];
    let generic = matches!(
        lower.as_str(),
        "" | "unknown display"
            | "unknown monitor"
            | "generic pnp monitor"
            | "generic non-pnp monitor"
            | "generic monitor"
            | "plug and play monitor"
            | "built-in display"
            | "built-in retina display"
            | "color lcd"
            | "colour lcd"
            | "generic display"
            | "virtual display"
            | "digital display"
            | "internal display"
    );
    (!generic
        && !lower.starts_with(r"\\.\display")
        && !lower.starts_with(r"\\?\")
        && !connectors
            .iter()
            .any(|stem| lower == *stem || numbered(stem)))
    .then_some(name)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Screen {
    pub(super) built_in: bool,
    pub(super) resolution: Option<(i32, i32)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) bounds: Option<Rect>,
}

#[cfg(target_os = "macos")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct AppKitDisplay {
    pub(super) index: usize,
    pub(super) built_in: bool,
    pub(super) system_bottom_inset: i32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Displays {
    pub(super) platform: Platform,
    pub(super) displays: Vec<Display>,
    pub(super) wayland: bool,
    pub(super) wayland_session: bool,
    pub(super) compositor: Option<crate::wayland::Support>,
    pub(super) unavailable: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct RunningApp {
    pub(super) app: AppId,
    pub(super) name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct OpenWindow {
    pub(super) id: String,
    pub(super) app: AppId,
    pub(super) app_name: String,
    pub(super) title: String,
    pub(super) display_id: String,
    pub(super) rect: RelativeRect,
    pub(super) assignment: CapturedAssignment,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) excluded: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub(super) enum CapturedAssignment {
    Managed { desk: String, order: usize },
    Skipped { reason: String },
}

impl CapturedAssignment {
    fn unsupported() -> Self {
        Self::Skipped {
            reason: "Workspace and order capture isn't available here.".into(),
        }
    }
}

#[derive(Debug, Serialize)]
pub(super) struct OpenWindows {
    pub(super) available: bool,
    pub(super) reason: Option<String>,
    pub(super) displays: Vec<Display>,
    pub(super) windows: Vec<OpenWindow>,
}

impl OpenWindows {
    fn unavailable(reason: impl Into<String>) -> Self {
        Self {
            available: false,
            reason: Some(reason.into()),
            displays: Vec::new(),
            windows: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub(super) enum LayoutOutcome {
    Restored { message: String },
    Partial { message: String },
    Unavailable { message: String },
    Failed { message: String },
}

#[cfg_attr(not(target_os = "linux"), allow(clippy::missing_const_for_fn))]
pub(super) fn wayland() -> bool {
    session_wayland() && !compositor_ready()
}

pub(super) fn wayland_for(compositor_command: bool) -> bool {
    session_wayland() && (compositor_command || !compositor_ready())
}

pub(super) fn compositor_ready() -> bool {
    crate::wayland::ready()
}

fn wayland_reason() -> String {
    #[cfg(target_os = "linux")]
    if crate::gnome::in_gnome_wayland() {
        return crate::gnome::EXTENSION_OFF.into();
    }
    crate::wayland::support()
        .and_then(|support| support.reason)
        .unwrap_or_else(|| WAYLAND_GUIDANCE.into())
}

pub(super) fn session_wayland() -> bool {
    crate::wayland::wayland_session()
}

pub(super) fn inspect(app: &AppHandle) -> Displays {
    let wayland = wayland();
    if wayland {
        return Displays {
            platform: Platform::current(),
            displays: Vec::new(),
            wayland,
            wayland_session: true,
            compositor: crate::wayland::support(),
            unavailable: Some(wayland_reason()),
        };
    }
    #[cfg(target_os = "linux")]
    let result = linux::inspect_displays(app);
    #[cfg(not(target_os = "linux"))]
    let result = Desktop::open(app).and_then(|desktop| {
        let displays = desktop.displays()?;
        Ok((displays, desktop.check_access().err()))
    });
    let (displays, unavailable) = match result {
        Ok(result) => result,
        Err(reason) => (Vec::new(), Some(reason)),
    };
    Displays {
        platform: Platform::current(),
        displays,
        wayland,
        wayland_session: session_wayland(),
        compositor: crate::wayland::support(),
        unavailable,
    }
}

pub(super) fn open_windows(app: &AppHandle, tiling: &crate::tiling::TilingConfig) -> OpenWindows {
    if wayland() {
        return OpenWindows::unavailable(WAYLAND_CAPTURE);
    }
    let read = || {
        let desktop = Desktop::open(app)?;
        desktop.check_access()?;
        let displays = desktop.displays()?;
        let running = desktop.running_apps();
        let windows = capture(
            &desktop,
            &displays,
            running,
            |handle| desktop.window_key(handle),
            Instant::now() + CAPTURE_TIME,
            Platform::current(),
            tiling,
        );
        Ok::<_, String>(OpenWindows {
            available: true,
            reason: None,
            displays,
            windows,
        })
    };
    read().unwrap_or_else(OpenWindows::unavailable)
}

pub(super) fn capture<D: WindowAccess>(
    desktop: &D,
    displays: &[Display],
    mut running: Vec<RunningApp>,
    key: impl Fn(&D::Handle) -> Option<String>,
    deadline: Instant,
    platform: Platform,
    tiling: &crate::tiling::TilingConfig,
) -> Vec<OpenWindow> {
    running.sort_by(|left, right| {
        left.name
            .to_lowercase()
            .cmp(&right.name.to_lowercase())
            .then_with(|| left.name.cmp(&right.name))
    });
    let mut apps_seen = HashSet::new();
    running.retain(|running| apps_seen.insert(apps::identity_key(&running.app)));
    let mut windows_seen = HashSet::new();
    let mut kept = Vec::new();
    let mut found = Vec::new();
    for running in running.iter().take(MAX_CAPTURED_APPS) {
        if Instant::now() >= deadline {
            break;
        }
        let Ok(windows) = desktop.windows(&running.app) else {
            continue;
        };
        for window in windows {
            if window.frame.width <= 0 || window.frame.height <= 0 {
                continue;
            }
            let Some(key) = key(&window.handle) else {
                continue;
            };
            if !windows_seen.insert(key) {
                continue;
            }
            let mut identity = desktop.window_identity(&window.handle, &running.app);
            if identity.app_name.is_none() && platform == Platform::Macos {
                identity.app_name = Some(running.name.clone());
            }
            let excluded = is_app_excluded(tiling, platform, &running.app, &identity);
            let (assignment, logical) = if excluded {
                (
                    CapturedAssignment::Skipped {
                        reason: EXCLUDED_PLACEMENT.into(),
                    },
                    None,
                )
            } else {
                desktop.capture_assignment(&window.handle)
            };
            let frame = logical.unwrap_or(window.frame);
            kept.push(window.handle);
            let Some(display) = current_display(displays, frame) else {
                continue;
            };
            found.push(OpenWindow {
                id: format!("window-{}", found.len() + 1),
                app: running.app.clone(),
                app_name: running.name.clone(),
                title: window.title,
                display_id: display.id.clone(),
                rect: relative_rect(display.work_area, frame),
                assignment,
                excluded,
            });
        }
    }
    found
}

pub(super) fn relative_rect(area: Rect, frame: Rect) -> RelativeRect {
    let percent = |part: i64, whole: i32| -> i64 {
        let whole = i64::from(whole.max(1));
        let scaled = part * 100;
        if scaled >= 0 {
            (scaled + whole / 2) / whole
        } else {
            (scaled - whole / 2) / whole
        }
    };
    let width = percent(i64::from(frame.width), area.width).clamp(1, 100);
    let height = percent(i64::from(frame.height), area.height).clamp(1, 100);
    let x = percent(i64::from(frame.x) - i64::from(area.x), area.width).clamp(0, 100 - width);
    let y = percent(i64::from(frame.y) - i64::from(area.y), area.height).clamp(0, 100 - height);
    RelativeRect {
        x: x as u8,
        y: y as u8,
        width: width as u8,
        height: height as u8,
    }
}

fn plain_name(text: &str) -> String {
    icu_normalizer::ComposingNormalizer::new_nfc()
        .normalize(text)
        .to_lowercase()
}

fn folder_name(folder: &str) -> String {
    crate::runtime::executor::in_home(folder)
        .to_string_lossy()
        .trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .to_owned()
}

pub(super) fn names_folder(title: &str, folder: &str) -> bool {
    let plain = |text: &str| {
        plain_name(text)
            .replace(" \u{2014} ", " - ")
            .replace(" \u{2013} ", " - ")
    };
    let name = plain(&folder_name(folder));
    if name.is_empty() {
        return false;
    }
    let shown = plain(title.trim());
    let title = format!(" - {shown} - ");
    [" - ", "/", "\\"]
        .iter()
        .any(|before| title.contains(&format!("{before}{name} - ")))
        || lists_folder(&shown, &name)
}

/// Sublime Text lists a window's folders in brackets before its own name:
/// `main.rs (site, docs) - Sublime Text`.
fn lists_folder(title: &str, name: &str) -> bool {
    let Some((head, _)) = title.rsplit_once(" - ") else {
        return false;
    };
    let Some(inner) = head.strip_suffix(')') else {
        return false;
    };
    let mut depth = 1;
    for (at, letter) in inner.char_indices().rev() {
        match letter {
            ')' => depth += 1,
            '(' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            let before = &inner[..at];
            return (before.is_empty() || before.ends_with(' '))
                && format!(", {}, ", &inner[at + 1..]).contains(&format!(", {name}, "));
        }
    }
    false
}

fn slots_clash(left: (&str, Option<&str>), right: (&str, Option<&str>)) -> bool {
    match (left, right) {
        (("", None), _) | (_, ("", None)) => true,
        (("", Some(left)), ("", Some(right))) => {
            plain_name(&folder_name(left)) == plain_name(&folder_name(right))
        }
        (("", Some(folder)), (title, _)) | ((title, _), ("", Some(folder))) => {
            names_folder(title, folder)
        }
        ((left, _), (right, _)) => left == right,
    }
}

pub(super) fn ambiguous_placements(profile: &Profile, layout: &SavedLayout) -> HashSet<String> {
    let mut seen: Vec<(&Placement, &AppId, Option<&str>)> = Vec::new();
    let mut ambiguous = HashSet::new();
    for placement in &layout.placements {
        let Some(Target::App { app, folder, .. }) = profile
            .items
            .iter()
            .find(|item| item.id == placement.item_id)
            .map(|item| item.targets.for_platform(layout.platform))
        else {
            continue;
        };
        let folder = folder.as_deref();
        for (other, other_app, other_folder) in &seen {
            if apps::same_identity(other_app, app)
                && slots_clash(
                    (placement.title.trim(), folder),
                    (other.title.trim(), *other_folder),
                )
            {
                ambiguous.insert(other.id.clone());
                ambiguous.insert(placement.id.clone());
            }
        }
        seen.push((placement, app, folder));
    }
    ambiguous
}

pub(super) fn lone_placements(profile: &Profile, layout: &SavedLayout) -> HashSet<String> {
    let placed: Vec<(&Placement, &AppId)> = layout
        .placements
        .iter()
        .filter_map(|placement| {
            let item = profile
                .items
                .iter()
                .find(|item| item.id == placement.item_id)?;
            match item.targets.for_platform(layout.platform) {
                Target::App { app, .. } => Some((placement, app)),
                _ => None,
            }
        })
        .collect();
    placed
        .iter()
        .filter(|(_, app)| {
            placed
                .iter()
                .filter(|(_, other)| apps::same_identity(app, other))
                .count()
                == 1
        })
        .map(|(placement, _)| placement.id.clone())
        .collect()
}

pub(super) fn validate(profile: &Profile) -> Result<(), String> {
    if let Some(command) = &profile.wayland_command {
        Target::Command {
            command: command.clone(),
        }
        .validate(Platform::Linux)
        .map_err(|error| format!("Wayland command. {error}"))?;
    }
    let mut topologies: Vec<(&SavedLayout, HashSet<&str>)> = Vec::new();
    for layout in &profile.layouts {
        if layout
            .displays
            .iter()
            .any(|id| id.is_empty() || id.trim() != id)
        {
            return Err("Each display setup needs a distinct set of displays.".into());
        }
        let topology = display_set(layout.displays.iter().map(String::as_str));
        if topology.is_empty() || topology.len() != layout.displays.len() {
            return Err("Each display setup needs a distinct set of displays.".into());
        }
        let areas = &layout.display_work_areas;
        if !areas.is_empty()
            && (areas.len() != topology.len()
                || areas
                    .iter()
                    .any(|(id, area)| !topology.contains(id.as_str()) || !area.usable()))
        {
            return Err("Save a valid work area for each display in the setup.".into());
        }
        if topologies.iter().any(|(other, saved)| {
            other.platform == layout.platform
                && *saved == topology
                && same_display_areas(&other.display_work_areas, areas)
        }) {
            return Err(
                "Each display setup needs a distinct set of displays or work areas.".into(),
            );
        }
        topologies.push((layout, topology));
        let mut ids = HashSet::new();
        for placement in &layout.placements {
            if placement.id.trim().is_empty() || !ids.insert(&placement.id) {
                return Err("Each window placement needs a unique ID.".into());
            }
            if !profile.items.iter().any(|item| {
                item.id == placement.item_id
                    && matches!(
                        item.targets.for_platform(layout.platform),
                        Target::App { .. }
                    )
            }) {
                return Err("Each placement needs a Bench application on its platform.".into());
            }
            if placement.preferred_displays.is_empty()
                && !layout.displays.contains(&placement.display_id)
            {
                return Err("Choose a display from this setup for each placement.".into());
            }
            if placement.preferred_displays.iter().any(|display| {
                (display.name.is_none() && display.id.is_none())
                    || [display.name.as_deref(), display.id.as_deref()]
                        .into_iter()
                        .flatten()
                        .any(|field| field.is_empty() || field.trim() != field)
            }) {
                return Err("Each preferred display needs a display name or ID.".into());
            }
            if placement
                .desk
                .as_deref()
                .is_some_and(|desk| desk.trim().is_empty())
            {
                return Err("Enter a Workspace name for the placement, or omit it.".into());
            }
            let rect = placement.rect;
            if rect.width == 0
                || rect.height == 0
                || [rect.x, rect.y, rect.width, rect.height]
                    .iter()
                    .any(|value| *value > 100)
            {
                return Err("Placement offsets must be 0–100% and sizes must be 1–100%.".into());
            }
        }
    }
    Ok(())
}

fn display_set<'a>(ids: impl Iterator<Item = &'a str>) -> HashSet<&'a str> {
    ids.collect()
}

fn match_setup_displays<'saved, 'live>(
    saved: &HashSet<&'saved str>,
    names: &BTreeMap<String, String>,
    displays: &'live [Display],
) -> HashMap<&'saved str, &'live Display> {
    saved
        .iter()
        .copied()
        .filter_map(|id| {
            if let Some(display) = displays.iter().find(|display| display.id == id) {
                return Some((id, display));
            }
            let name = real_display_name(names.get(id)?)?;
            let same_name = |candidate: &str| {
                real_display_name(candidate)
                    .is_some_and(|candidate| candidate.eq_ignore_ascii_case(name))
            };
            if saved
                .iter()
                .filter(|other| names.get(**other).is_some_and(|label| same_name(label)))
                .count()
                != 1
            {
                return None;
            }
            let mut matching = displays.iter().filter(|display| same_name(&display.name));
            let display = matching.next()?;
            (!saved.contains(display.id.as_str()) && matching.next().is_none())
                .then_some((id, display))
        })
        .collect()
}

fn same_mapped_geometry(mut areas: impl Iterator<Item = (Rect, Rect)>) -> bool {
    let Some((left, right)) = areas.next() else {
        return true;
    };
    let shift = (
        i64::from(left.x) - i64::from(right.x),
        i64::from(left.y) - i64::from(right.y),
    );
    std::iter::once((left, right))
        .chain(areas)
        .all(|(left, right)| {
            left.width == right.width
                && left.height == right.height
                && (
                    i64::from(left.x) - i64::from(right.x),
                    i64::from(left.y) - i64::from(right.y),
                ) == shift
        })
}

pub(crate) fn same_display_areas(
    left: &BTreeMap<String, Rect>,
    right: &BTreeMap<String, Rect>,
) -> bool {
    left.keys().eq(right.keys())
        && same_mapped_geometry(left.values().copied().zip(right.values().copied()))
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum SetupGeometry {
    Same,
    Unknown,
    Different,
}

fn setup_geometry(
    layout: &SavedLayout,
    matched: &HashMap<&str, &Display>,
    connected: usize,
) -> SetupGeometry {
    if matched.len() != connected || layout.display_work_areas.len() != connected || connected == 0
    {
        return SetupGeometry::Unknown;
    }
    let areas = matched
        .iter()
        .map(|(id, display)| {
            let saved = *layout.display_work_areas.get(*id)?;
            (saved.usable() && display.work_area.usable()).then_some((saved, display.work_area))
        })
        .collect::<Option<Vec<_>>>();
    match areas {
        Some(areas) if same_mapped_geometry(areas.iter().copied()) => SetupGeometry::Same,
        Some(_) => SetupGeometry::Different,
        None => SetupGeometry::Unknown,
    }
}

pub(super) fn select<'a>(
    layouts: &'a [SavedLayout],
    platform: Platform,
    displays: &[Display],
) -> Result<Option<(&'a SavedLayout, bool)>, String> {
    let current = display_set(displays.iter().map(|display| display.id.as_str()));
    let mut ranked = layouts
        .iter()
        .filter(|layout| layout.platform == platform)
        .map(|layout| {
            let saved = display_set(layout.displays.iter().map(String::as_str));
            let exact_ids = saved.intersection(&current).count();
            let matched = match_setup_displays(&saved, &layout.display_names, displays);
            let distance = current.len() + saved.len() - 2 * matched.len();
            let geometry = setup_geometry(layout, &matched, current.len());
            ((distance, std::cmp::Reverse(exact_ids), geometry), layout)
        })
        .collect::<Vec<_>>();
    ranked.sort_by_key(|(rank, _)| *rank);
    match ranked.as_slice() {
        [(first, _), (second, _), ..] if first == second => Err(
            "Multiple saved layouts match this display setup equally. Add a layout for the connected displays."
                .into(),
        ),
        [((distance, _, geometry), layout), ..] => Ok(Some((*layout, *distance == 0 && *geometry != SetupGeometry::Different))),
        [] => Ok(None),
    }
}

impl Rect {
    fn usable(self) -> bool {
        self.width > 0 && self.height > 0
    }

    #[cfg_attr(not(any(target_os = "windows", target_os = "macos")), allow(dead_code))]
    pub(super) fn from_edges(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            x: left,
            y: top,
            width: right.saturating_sub(left),
            height: bottom.saturating_sub(top),
        }
    }

    pub(super) fn intersection(self, other: Self) -> Option<Self> {
        let right = i64::from(self.x) + i64::from(self.width);
        let bottom = i64::from(self.y) + i64::from(self.height);
        let other_right = i64::from(other.x) + i64::from(other.width);
        let other_bottom = i64::from(other.y) + i64::from(other.height);
        let left = i64::from(self.x).max(i64::from(other.x));
        let top = i64::from(self.y).max(i64::from(other.y));
        let width = right.min(other_right) - left;
        let height = bottom.min(other_bottom) - top;
        if width > 0 && height > 0 {
            Some(Self {
                x: left as i32,
                y: top as i32,
                width: width.min(i64::from(i32::MAX)) as i32,
                height: height.min(i64::from(i32::MAX)) as i32,
            })
        } else {
            None
        }
    }

    fn area(self) -> i64 {
        i64::from(self.width.max(0)) * i64::from(self.height.max(0))
    }

    pub(super) fn scaled(self, fraction: RelativeRect) -> Self {
        let available_w = self.width.max(1);
        let available_h = self.height.max(1);
        let percent = |available: i32, portion: u8| {
            ((i64::from(available) * i64::from(portion) + 50) / 100) as i32
        };
        let width = percent(available_w, fraction.width).clamp(1, available_w);
        let height = percent(available_h, fraction.height).clamp(1, available_h);
        Self {
            x: self
                .x
                .saturating_add(percent(available_w, fraction.x).clamp(0, available_w - width)),
            y: self
                .y
                .saturating_add(percent(available_h, fraction.y).clamp(0, available_h - height)),
            width,
            height,
        }
    }

    pub(super) fn near(self, other: Self, tolerance: u32) -> bool {
        self.x.abs_diff(other.x) <= tolerance
            && self.y.abs_diff(other.y) <= tolerance
            && self.width.abs_diff(other.width) <= tolerance
            && self.height.abs_diff(other.height) <= tolerance
    }
}

#[cfg(any(target_os = "macos", target_os = "windows", test))]
const LARGEST_RESIZE_STEP: i32 = 32;

#[cfg(any(target_os = "macos", target_os = "windows", test))]
fn settled_near(frame: Rect, asked: Rect) -> bool {
    let fits = |got: i32, asked: i32| (asked - LARGEST_RESIZE_STEP..=asked + 2).contains(&got);
    let moved = Rect {
        x: frame.x,
        y: frame.y,
        ..asked
    };
    moved.near(asked, 2) && fits(frame.width, asked.width) && fits(frame.height, asked.height)
}

#[cfg(any(target_os = "macos", test))]
fn one_step_smaller(frame: Rect, asked: Rect) -> Option<Rect> {
    const HALF: i32 = LARGEST_RESIZE_STEP / 2;
    let over = |got: i32, asked: i32| (3..=HALF).contains(&(got - asked));
    let less = |got: i32, asked: i32| {
        if over(got, asked) {
            (got - HALF - 1).max(1)
        } else {
            asked
        }
    };
    (over(frame.width, asked.width) || over(frame.height, asked.height)).then(|| Rect {
        width: less(frame.width, asked.width),
        height: less(frame.height, asked.height),
        ..asked
    })
}

pub(super) struct Window<T> {
    pub(super) handle: T,
    pub(super) title: String,
    pub(super) frame: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(super) enum WindowKind {
    Main,
    Fixed,
    Minimised,
    Other,
}

impl WindowKind {
    const fn may_precede_the_main_window(self) -> bool {
        matches!(self, Self::Fixed | Self::Other)
    }
}

pub(super) fn in_view<D: WindowAccess>(desktop: &D, window: &D::Handle) -> bool {
    !desktop.hidden_by_nimble(window) && desktop.kind(window) != WindowKind::Minimised
}

pub(super) trait WindowAccess {
    fn capture_assignment(&self, _: &Self::Handle) -> (CapturedAssignment, Option<Rect>) {
        (CapturedAssignment::unsupported(), None)
    }
    type Handle: Clone;
    fn windows(&self, app: &AppId) -> Result<Vec<Window<Self::Handle>>, String>;
    fn place(&self, window: &Self::Handle, app: &AppId, rect: Rect) -> Result<(), String>;
    fn focus(&self, _window: &Self::Handle, _app: &AppId) -> Result<(), String> {
        Ok(())
    }
    fn send_to_desk(&self, _window: &Self::Handle, desk: &str) -> Result<(), String> {
        Err(unsupported_desk_note(Some(desk)).unwrap())
    }
    fn place_bench_frame(
        &self,
        window: &Self::Handle,
        app: &AppId,
        rect: Rect,
    ) -> Result<(), String> {
        self.place(window, app, rect)
    }
    /// Moves focus to a visible window when the focused one sits in a hidden Workspace.
    fn focus_visible(&self) {}
    fn select_desk(&self, desk: &str) -> Result<(), String> {
        Err(format!(
            "Landing Workspace '{desk}' is not supported on this platform."
        ))
    }
    fn set_desk_layout(&self, _desk: &str, _mode: crate::tiling::tree::Mode) -> Result<(), String> {
        Err("Workspaces are not managed on this platform.".into())
    }
    /// Puts windows that are in a Workspace in this order.
    fn order_desk(&self, _desk: &str, _windows: &[Self::Handle]) -> Result<(), String> {
        Ok(())
    }
    /// Notes that a slot's window is in the slot's Workspace.
    fn joined_desk(&self, _slot: &Placement, _window: &Self::Handle) {}
    /// Puts the windows this run sent to each Workspace in the order of their slots.
    fn order_joined(&self, _slots: &[Placement]) -> Option<String> {
        None
    }
    fn manages_desks(&self) -> bool {
        false
    }
    fn desk_id(&self, desk: &str) -> String {
        crate::manager::workspace_id(desk)
    }
    fn restore(&self, _window: &Self::Handle, _app: &AppId) -> Result<(), String> {
        Ok(())
    }
    fn place_slot(
        &self,
        window: &Self::Handle,
        app: &AppId,
        rect: Rect,
        desk: Option<&str>,
    ) -> Result<Option<String>, String> {
        self.place(window, app, rect)?;
        Ok(self.desk_note(desk))
    }
    fn desk_note(&self, desk: Option<&str>) -> Option<String> {
        unsupported_desk_note(desk)
    }
    fn routes_desks(&self) -> bool {
        false
    }
    fn hidden_by_nimble(&self, _window: &Self::Handle) -> bool {
        false
    }
    fn kind(&self, _window: &Self::Handle) -> WindowKind {
        WindowKind::Main
    }
    fn unhide_app(&self, _app: &AppId) {}
    fn connected_displays(&self) -> Option<Vec<Display>> {
        None
    }
    fn app_identity(&self, _app: &AppId) -> WindowIdentity {
        WindowIdentity::default()
    }
    fn window_identity(&self, _window: &Self::Handle, _app: &AppId) -> WindowIdentity {
        WindowIdentity::default()
    }
}

pub(super) struct BenchDesktop<D: WindowAccess> {
    pub desktop: D,
    pub routing: std::cell::Cell<bool>,
    /// The window each slot sent to its Workspace, by slot ID.
    pub joined: std::cell::RefCell<HashMap<String, D::Handle>>,
}

impl<D: WindowAccess> WindowAccess for BenchDesktop<D> {
    type Handle = D::Handle;
    fn windows(&self, app: &AppId) -> Result<Vec<Window<Self::Handle>>, String> {
        self.desktop.windows(app)
    }
    fn place(&self, window: &Self::Handle, app: &AppId, rect: Rect) -> Result<(), String> {
        self.desktop.place(window, app, rect)
    }
    fn focus(&self, window: &Self::Handle, app: &AppId) -> Result<(), String> {
        if self.desktop.hidden_by_nimble(window) {
            return Ok(());
        }
        self.desktop.focus(window, app)
    }
    fn hidden_by_nimble(&self, window: &Self::Handle) -> bool {
        self.desktop.hidden_by_nimble(window)
    }
    fn kind(&self, window: &Self::Handle) -> WindowKind {
        self.desktop.kind(window)
    }
    fn unhide_app(&self, app: &AppId) {
        self.desktop.unhide_app(app);
    }
    fn connected_displays(&self) -> Option<Vec<Display>> {
        self.desktop.connected_displays()
    }
    fn select_desk(&self, desk: &str) -> Result<(), String> {
        self.desktop.select_desk(desk)
    }
    fn focus_visible(&self) {
        self.desktop.focus_visible();
    }
    fn set_desk_layout(&self, desk: &str, mode: crate::tiling::tree::Mode) -> Result<(), String> {
        self.desktop.set_desk_layout(desk, mode)
    }
    fn joined_desk(&self, slot: &Placement, window: &Self::Handle) {
        self.joined
            .borrow_mut()
            .insert(slot.id.clone(), window.clone());
    }
    fn order_joined(&self, slots: &[Placement]) -> Option<String> {
        let joined = self.joined.borrow();
        let mut desks: Vec<(String, &str, Vec<D::Handle>)> = Vec::new();
        for slot in slots {
            let (Some(window), Some(desk)) = (joined.get(&slot.id), slot.desk.as_deref()) else {
                continue;
            };
            let id = self.desk_id(desk.trim());
            match desks.iter_mut().find(|(seen, ..)| *seen == id) {
                Some((_, _, windows)) => windows.push(window.clone()),
                None => desks.push((id, desk.trim(), vec![window.clone()])),
            }
        }
        let failed: Vec<String> = desks
            .iter()
            .filter(|(_, _, windows)| windows.len() > 1)
            .filter_map(|(_, desk, windows)| {
                let reason = self.desktop.order_desk(desk, windows).err()?;
                Some(format!(
                    "Workspace '{}' order unchanged: {reason}",
                    crate::manager::desk_config::live_name(desk)
                ))
            })
            .collect();
        (!failed.is_empty()).then(|| failed.join(" "))
    }
    fn manages_desks(&self) -> bool {
        self.desktop.manages_desks()
    }
    fn desk_id(&self, desk: &str) -> String {
        self.desktop.desk_id(desk)
    }
    fn app_identity(&self, app: &AppId) -> WindowIdentity {
        self.desktop.app_identity(app)
    }
    fn window_identity(&self, window: &Self::Handle, app: &AppId) -> WindowIdentity {
        self.desktop.window_identity(window, app)
    }
    fn desk_note(&self, desk: Option<&str>) -> Option<String> {
        if self.routing.get() && self.desktop.routes_desks() {
            None
        } else {
            self.desktop.desk_note(desk)
        }
    }
    fn place_slot(
        &self,
        window: &Self::Handle,
        app: &AppId,
        rect: Rect,
        desk: Option<&str>,
    ) -> Result<Option<String>, String> {
        if self.routing.get()
            && let Some(desk) = desk.map(str::trim).filter(|d| !d.is_empty())
        {
            let restored = self.desktop.restore(window, app);
            match restored.and_then(|()| self.desktop.send_to_desk(window, desk)) {
                Ok(()) => return Ok(None),
                Err(reason) if reason == crate::manager::WINDOW_MOVING => return Err(reason),
                Err(reason) => {
                    let note = format!(
                        "Workspace '{}' unchanged: {reason}",
                        crate::manager::desk_config::live_name(desk)
                    );
                    return match self.desktop.place_bench_frame(window, app, rect) {
                        Ok(()) => Ok(Some(note)),
                        Err(_) => Err(note),
                    };
                }
            }
        }
        if self.routing.get() && self.desktop.routes_desks() {
            self.desktop.place_bench_frame(window, app, rect)?;
            return Ok(None);
        }
        self.desktop.place_slot(window, app, rect, desk)
    }
}

fn usable_displays(displays: &[Display]) -> impl Iterator<Item = &Display> {
    displays.iter().filter(|display| display.work_area.usable())
}

fn preferred_display<'a>(
    displays: &'a [Display],
    name: Option<&str>,
    id: Option<&str>,
) -> Option<&'a Display> {
    let by_id = usable_displays(displays).find(|display| Some(display.id.as_str()) == id);
    let Some(name) = name.and_then(real_display_name) else {
        return by_id;
    };
    let same_name = |display: &Display| {
        real_display_name(&display.name).is_some_and(|model| model.eq_ignore_ascii_case(name))
    };
    let mut matching = usable_displays(displays).filter(|display| same_name(display));
    if let (Some(display), None) = (matching.next(), matching.next()) {
        return Some(display);
    }
    by_id.filter(|display| same_name(display) || real_display_name(&display.name).is_none())
}

fn target_display<'a>(
    displays: &'a [Display],
    placement: &Placement,
    window: Rect,
) -> Option<(&'a Display, bool)> {
    let preferred = if placement.preferred_displays.is_empty() {
        preferred_display(displays, None, Some(&placement.display_id))
            .map(|display| (display, false))
    } else {
        placement
            .preferred_displays
            .iter()
            .enumerate()
            .find_map(|(index, preference)| {
                preferred_display(
                    displays,
                    preference.name.as_deref(),
                    preference.id.as_deref(),
                )
                .map(|display| (display, index != 0))
            })
    };
    preferred.or_else(|| current_display(displays, window).map(|display| (display, true)))
}

fn current_display(displays: &[Display], window: Rect) -> Option<&Display> {
    let usable = || usable_displays(displays);
    let centre_x = i64::from(window.x) + i64::from(window.width) / 2;
    let centre_y = i64::from(window.y) + i64::from(window.height) / 2;
    usable()
        .find(|display| {
            let area = display.work_area;
            let x = i64::from(area.x);
            let y = i64::from(area.y);
            (x..x + i64::from(area.width)).contains(&centre_x)
                && (y..y + i64::from(area.height)).contains(&centre_y)
        })
        .or_else(|| {
            usable()
                .filter_map(|display| {
                    display
                        .work_area
                        .intersection(window)
                        .map(|overlap| (overlap.area(), display))
                })
                .max_by_key(|(area, _)| *area)
                .map(|(_, display)| display)
        })
        .or_else(|| usable().find(|display| display.primary))
        .or_else(|| usable().next())
}

fn match_window<D: WindowAccess>(
    desktop: &D,
    windows: &[Window<D::Handle>],
    title: &str,
    folder: Option<&str>,
) -> Result<Option<(usize, WindowKind)>, String> {
    let matches: Vec<(usize, WindowKind)> = windows
        .iter()
        .enumerate()
        .filter(|(_, window)| match folder {
            _ if !title.is_empty() => window.title.trim() == title,
            Some(folder) => names_folder(&window.title, folder),
            None => true,
        })
        .map(|(index, window)| (index, desktop.kind(&window.handle)))
        .collect();
    let best = matches.iter().copied().min_by_key(|(_, kind)| *kind);
    let Some((_, kind)) = best else {
        return Ok(None);
    };
    if matches.iter().filter(|(_, other)| *other == kind).count() > 1 {
        return Err(match folder {
            Some(folder) if title.is_empty() => format!(
                "Several windows show the folder '{}'. Set a unique, exact window title in the Bench.",
                folder_name(folder)
            ),
            _ => "Several windows match. Set a unique, exact window title in the Bench.".into(),
        });
    }
    Ok(best)
}

fn only_main_window<D: WindowAccess>(
    desktop: &D,
    windows: &[Window<D::Handle>],
    folder: Option<&str>,
) -> Option<usize> {
    let mut main = windows
        .iter()
        .enumerate()
        .filter(|(_, window)| desktop.kind(&window.handle) == WindowKind::Main);
    let (index, window) = main.next()?;
    (main.next().is_none() && folder.is_none_or(|folder| names_folder(&window.title, folder)))
        .then_some(index)
}

#[derive(Default)]
pub(super) struct Seeking {
    pub(super) lone: HashSet<String>,
    pub(super) title_grace: Duration,
    pub(super) stopgaps: HashMap<String, Instant>,
    other_title_since: HashMap<String, Instant>,
}

impl Seeking {
    pub(super) fn once(lone: &HashSet<String>) -> Self {
        Self::patient(lone, Duration::ZERO)
    }

    pub(super) fn patient(lone: &HashSet<String>, title_grace: Duration) -> Self {
        Self {
            lone: lone.clone(),
            title_grace,
            ..Self::default()
        }
    }

    fn find<D: WindowAccess>(
        &mut self,
        desktop: &D,
        windows: &[Window<D::Handle>],
        placement: &Placement,
        folder: Option<&str>,
    ) -> Result<Option<usize>, String> {
        let (id, title) = (&placement.id, placement.title.trim());
        let found = match_window(desktop, windows, title, folder)
            .inspect_err(|_| {
                self.stopgaps.remove(id);
            })?
            .or_else(|| {
                let only = self
                    .lone
                    .contains(id)
                    .then(|| only_main_window(desktop, windows, folder))
                    .flatten()?;
                let since = self
                    .other_title_since
                    .entry(id.clone())
                    .or_insert_with(Instant::now);
                (since.elapsed() >= self.title_grace).then_some((only, WindowKind::Main))
            });
        let Some((index, kind)) = found else {
            self.stopgaps.remove(id);
            return Ok(None);
        };
        if !kind.may_precede_the_main_window() {
            self.stopgaps.remove(id);
        } else if self.stopgaps.contains_key(id) {
            return Ok(None);
        }
        Ok(Some(index))
    }
}

fn no_window(title: &str, folder: Option<&str>) -> String {
    match folder {
        _ if !title.is_empty() => format!("{NO_TITLED_WINDOW} '{title}'."),
        Some(folder) => format!("{NO_FOLDER_WINDOW} '{}' in its title.", folder_name(folder)),
        None => NO_WINDOW.into(),
    }
}

pub(super) fn unsupported_desk_note(desk: Option<&str>) -> Option<String> {
    let desk = desk.map(str::trim).filter(|name| !name.is_empty())?;
    Some(format!(
        "Workspace '{desk}' is not supported on this platform."
    ))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub(super) enum PlacementResult {
    Restored { message: String },
    Preserved { message: String },
    Fallback { message: String },
    Unjoined { message: String, note: String },
    Skipped { message: String },
}

impl PlacementResult {
    pub(super) fn preserved(message: impl Into<String>) -> Self {
        Self::Preserved {
            message: message.into(),
        }
    }

    pub(super) fn skipped(message: impl Into<String>) -> Self {
        Self::Skipped {
            message: message.into(),
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn restore_on_with_focus<D: WindowAccess>(
    desktop: &D,
    displays: &[Display],
    app: &AppId,
    folder: Option<&str>,
    placements: &[&Placement],
    waiting: bool,
    platform: Platform,
    tiling: &crate::tiling::TilingConfig,
    lone: &HashSet<String>,
    check: impl Fn() -> Result<(), String>,
) -> (Vec<PlacementResult>, Option<D::Handle>) {
    restore_with_focus(
        desktop,
        app,
        folder,
        placements,
        Ok(displays.to_vec()),
        if waiting { WINDOW_WAIT } else { Duration::ZERO },
        POLL,
        platform,
        tiling,
        &mut Seeking::once(lone),
        check,
    )
}

#[cfg(test)]
pub(super) fn restore_with(
    desktop: &impl WindowAccess,
    app: &AppId,
    placements: &[&Placement],
    displays: Result<Vec<Display>, String>,
    wait: Duration,
    poll: Duration,
    check: impl Fn() -> Result<(), String>,
) -> Vec<PlacementResult> {
    restore_with_focus(
        desktop,
        app,
        None,
        placements,
        displays,
        wait,
        poll,
        Platform::Linux,
        &crate::tiling::TilingConfig::default(),
        &mut Seeking::default(),
        check,
    )
    .0
}

#[allow(clippy::too_many_arguments)]
pub(super) fn restore_with_focus<D: WindowAccess>(
    desktop: &D,
    app: &AppId,
    folder: Option<&str>,
    placements: &[&Placement],
    displays: Result<Vec<Display>, String>,
    wait: Duration,
    poll: Duration,
    platform: Platform,
    tiling: &crate::tiling::TilingConfig,
    seeking: &mut Seeking,
    check: impl Fn() -> Result<(), String>,
) -> (Vec<PlacementResult>, Option<D::Handle>) {
    if let Err(reason) = check() {
        return (
            placements
                .iter()
                .map(|_| PlacementResult::skipped(reason.clone()))
                .collect(),
            None,
        );
    }
    if is_app_excluded(tiling, platform, app, &desktop.app_identity(app)) {
        return (
            placements
                .iter()
                .map(|_| PlacementResult::skipped(EXCLUDED_PLACEMENT))
                .collect(),
            None,
        );
    }
    let mut focus_index = None;
    let mut windows_out: Option<Vec<Window<D::Handle>>> = None;
    let restore_all = || {
        let displays = displays?;
        let deadline = Instant::now() + wait;
        let windows = loop {
            check()?;
            let listing = desktop.windows(app);
            let ready = listing.as_ref().is_ok_and(|windows| {
                !placements.iter().any(|placement| {
                    seeking
                        .find(desktop, windows, placement, folder)
                        .is_ok_and(|window| window.is_none())
                })
            });
            if ready || Instant::now() >= deadline {
                break listing?;
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if !remaining.is_zero() {
                thread::sleep(poll.min(remaining));
            }
        };
        let connected = OnceCell::new();
        let results: Vec<PlacementResult> = placements
            .iter()
            .map(|placement| {
                let mut place = || {
                    let idx = seeking
                        .find(desktop, &windows, placement, folder)?
                        .ok_or_else(|| no_window(placement.title.trim(), folder))?;
                    if desktop
                        .kind(&windows[idx].handle)
                        .may_precede_the_main_window()
                    {
                        seeking
                            .stopgaps
                            .insert(placement.id.clone(), Instant::now());
                    }
                    let window = &windows[idx];
                    if is_app_excluded(
                        tiling,
                        platform,
                        app,
                        &desktop.window_identity(&window.handle, app),
                    ) {
                        return Ok(PlacementResult::skipped(EXCLUDED_PLACEMENT));
                    }
                    let (display, fallback) = target_display(
                        connected.get_or_init(|| {
                            desktop
                                .connected_displays()
                                .unwrap_or_else(|| displays.clone())
                        }),
                        placement,
                        window.frame,
                    )
                    .ok_or("No display work area is available.")?;
                    check()?;
                    let desk_note = desktop.place_slot(
                        &window.handle,
                        app,
                        display.work_area.scaled(placement.rect),
                        placement.desk.as_deref(),
                    )?;
                    if focus_index.is_none() {
                        focus_index = Some(idx);
                    }
                    let routed = placement.desk.is_some() && desk_note.is_none();
                    if routed {
                        desktop.joined_desk(placement, &window.handle);
                    }
                    let mut message = if routed {
                        format!(
                            "Window joined Workspace '{}'.",
                            crate::manager::desk_config::live_name(
                                placement.desk.as_deref().unwrap().trim()
                            )
                        )
                    } else if fallback {
                        format!(
                            "Preferred display unavailable. Window restored on {}.",
                            display.name
                        )
                    } else {
                        format!("Window restored on {}.", display.name)
                    };
                    if let Some(note) = &desk_note {
                        message.push(' ');
                        message.push_str(note);
                    }
                    Ok::<_, String>(if let Some(note) = desk_note {
                        PlacementResult::Unjoined { message, note }
                    } else if !routed && fallback {
                        PlacementResult::Fallback { message }
                    } else {
                        PlacementResult::Restored { message }
                    })
                };
                place().unwrap_or_else(PlacementResult::skipped)
            })
            .collect();
        windows_out = Some(windows);
        Ok::<_, String>(results)
    };
    match restore_all() {
        Ok(results) => {
            let focus = focus_index
                .and_then(|idx| windows_out.map(|mut list| list.swap_remove(idx).handle));
            (results, focus)
        }
        Err(reason) => (
            placements
                .iter()
                .map(|_| PlacementResult::skipped(reason.clone()))
                .collect(),
            None,
        ),
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn inspect_existing_on<D: WindowAccess>(
    desktop: &D,
    app: &AppId,
    folder: Option<&str>,
    placements: &[&Placement],
    platform: Platform,
    tiling: &crate::tiling::TilingConfig,
    lone: &HashSet<String>,
    check: impl Fn() -> Result<(), String>,
) -> (Vec<PlacementResult>, Option<D::Handle>) {
    if let Err(reason) = check() {
        return (
            placements
                .iter()
                .map(|_| PlacementResult::skipped(reason.clone()))
                .collect(),
            None,
        );
    }
    if is_app_excluded(tiling, platform, app, &desktop.app_identity(app)) {
        return (
            placements
                .iter()
                .map(|_| PlacementResult::skipped(EXCLUDED_PLACEMENT))
                .collect(),
            None,
        );
    }
    let mut windows = match desktop.windows(app) {
        Ok(windows) => windows,
        Err(reason) => {
            return (
                placements
                    .iter()
                    .map(|_| PlacementResult::skipped(reason.clone()))
                    .collect(),
                None,
            );
        }
    };
    let mut focus_index = None;
    let mut seeking = Seeking::once(lone);
    let results = placements
        .iter()
        .map(|placement| match seeking.find(desktop, &windows, placement, folder) {
            Ok(Some(idx)) => {
                if is_app_excluded(
                    tiling,
                    platform,
                    app,
                    &desktop.window_identity(&windows[idx].handle, app),
                ) {
                    return PlacementResult::skipped(EXCLUDED_PLACEMENT);
                }
                let shown = |idx: usize| in_view(desktop, &windows[idx].handle);
                if focus_index.is_none_or(|held| !shown(held) && shown(idx)) {
                    focus_index = Some(idx);
                }
                let mut message = "Kept existing window.".to_owned();
                if let Some(note) = desktop.desk_note(placement.desk.as_deref()) {
                    message.push(' ');
                    message.push_str(&note);
                }
                PlacementResult::preserved(message)
            }
            Ok(None) => PlacementResult::skipped(
                "Application is running, but no matching window is open. Open the window or check the exact window title.",
            ),
            Err(reason) => PlacementResult::skipped(reason),
        })
        .collect();
    let focus = focus_index.map(|idx| windows.swap_remove(idx).handle);
    (results, focus)
}

pub(super) fn summarize_placements(
    results: &[PlacementResult],
    exact_topology: bool,
) -> Option<LayoutOutcome> {
    if results.is_empty() {
        return None;
    }
    let windows =
        |count: usize| format!("{count} {}", if count == 1 { "window" } else { "windows" });
    let mut restored = 0usize;
    let mut preserved = 0usize;
    let mut fallback = 0usize;
    let mut skipped = 0usize;
    let mut notes: Vec<&str> = Vec::new();
    for result in results {
        match result {
            PlacementResult::Restored { .. } => restored += 1,
            PlacementResult::Preserved { .. } => preserved += 1,
            PlacementResult::Fallback { .. } => fallback += 1,
            PlacementResult::Unjoined { note, .. } => {
                restored += 1;
                if !notes.contains(&note.as_str()) {
                    notes.push(note);
                }
            }
            PlacementResult::Skipped { .. } => skipped += 1,
        }
    }
    let placed = restored + preserved + fallback;
    if placed == 0 {
        return Some(LayoutOutcome::Unavailable {
            message: "No windows were placed.".into(),
        });
    }
    let complete = skipped == 0 && notes.is_empty();
    let mut message = if skipped > 0 {
        format!("{placed} of {} placed.", windows(results.len()))
    } else if preserved == 0 {
        format!("Placed {}.", windows(placed))
    } else if preserved == placed {
        format!("Kept {} in place.", windows(preserved))
    } else {
        format!(
            "Placed {} and kept {preserved} in place.",
            windows(restored + fallback)
        )
    };
    if fallback > 0 {
        message.push_str(&format!(
            " {fallback} went to another display because the first preference was unavailable."
        ));
    }
    if !exact_topology {
        message.push_str(" Used the closest saved display setup.");
    }
    for note in notes {
        message.push(' ');
        message.push_str(note);
    }
    Some(if complete {
        LayoutOutcome::Restored { message }
    } else {
        LayoutOutcome::Partial { message }
    })
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;

    #[test]
    fn a_monitor_without_a_model_name_is_named_from_its_plug_and_play_id() {
        let path = |hardware: &str| {
            format!(r"\\?\DISPLAY#{hardware}#5&2a1b3c4d&0&UID4352#{{e6f07b5f-ee97-4a90-b076}}")
        };
        assert_eq!(
            plug_and_play_name(&path("HKM2700")).as_deref(),
            Some("HKM 2700")
        );
        assert_eq!(
            plug_and_play_name(&path("DEL40f1")).as_deref(),
            Some("Dell 40F1")
        );
        assert_eq!(
            real_display_name(&plug_and_play_name(&path("HKM2700")).unwrap()),
            Some("HKM 2700")
        );
        assert_eq!(plug_and_play_name(&path("Default_Monitor")), None);
        assert_eq!(plug_and_play_name(r"\\.\DISPLAY1"), None);
        assert_eq!(plug_and_play_name(""), None);
    }

    #[test]
    fn excluded_apps_mark_only_apps_this_computer_excludes() {
        let (excluded, other, rule) = match Platform::current() {
            Platform::Macos => (
                AppId::BundleId {
                    id: "org.nimble.FakeExcluded".into(),
                },
                AppId::BundleId {
                    id: "org.nimble.FakeManaged".into(),
                },
                serde_json::json!({"bundleId": "org.nimble.FakeExcluded"}),
            ),
            Platform::Windows => (
                AppId::Exe {
                    path: "C:\\Tools\\FakeExcluded.exe".into(),
                },
                AppId::Exe {
                    path: "C:\\Tools\\FakeManaged.exe".into(),
                },
                serde_json::json!({"exe": "FakeExcluded.exe"}),
            ),
            Platform::Linux => (
                AppId::DesktopId {
                    id: "org.nimble.FakeExcluded".into(),
                },
                AppId::DesktopId {
                    id: "org.nimble.FakeManaged".into(),
                },
                serde_json::json!({"desktopId": "org.nimble.FakeExcluded"}),
            ),
        };
        let tiling = crate::tiling::TilingConfig::from_namespace(Some(&serde_json::json!({
            "exclude": [rule]
        })))
        .unwrap();
        assert_eq!(
            excluded_apps(&[excluded.clone(), other.clone()], &tiling),
            [true, false]
        );
        assert_eq!(
            excluded_apps(&[excluded, other], &crate::tiling::TilingConfig::default()),
            [false, false]
        );
    }

    use crate::runtime::action::{Action, CommandMode, CommandSpec, PlatformTargets};

    fn display(
        id: &str,
        name: &str,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        primary: bool,
    ) -> Display {
        Display {
            id: id.into(),
            name: name.into(),
            work_area: Rect {
                x,
                y,
                width,
                height,
            },
            primary,
            former_name: None,
            screen: Default::default(),
            #[cfg(target_os = "macos")]
            app_kit: None,
        }
    }

    fn rect(x: u8, y: u8, width: u8, height: u8) -> RelativeRect {
        RelativeRect {
            x,
            y,
            width,
            height,
        }
    }

    fn placement(
        id: &str,
        item_id: &str,
        title: &str,
        display_id: &str,
        area: RelativeRect,
    ) -> Placement {
        Placement {
            id: id.into(),
            item_id: item_id.into(),
            title: title.into(),
            preferred_displays: Vec::new(),
            display_id: display_id.into(),
            rect: area,
            desk: None,
        }
    }

    fn sample_profile() -> Profile {
        Profile {
            id: "work".into(),
            name: "Work".into(),
            workspace_layout: None,
            workspace_layouts: Default::default(),
            items: vec![
                Action {
                    id: "editor".into(),
                    label: "Editor".into(),
                    targets: PlatformTargets {
                        linux: Target::App {
                            app: AppId::DesktopId {
                                id: "org.example.Editor".into(),
                            },
                            folder: None,
                            args: Vec::new(),
                        },
                        macos: Target::App {
                            app: AppId::BundleId {
                                id: "com.example.Editor".into(),
                            },
                            folder: None,
                            args: Vec::new(),
                        },
                        windows: Target::Unavailable,
                    },
                },
                Action {
                    id: "docs".into(),
                    label: "Docs".into(),
                    targets: PlatformTargets {
                        linux: Target::Url {
                            url: "https://example.com".into(),
                        },
                        ..PlatformTargets::default()
                    },
                },
            ],
            layouts: vec![SavedLayout {
                platform: Platform::Linux,
                displays: vec!["DP-1".into(), "HDMI-1".into()],
                display_names: BTreeMap::from([
                    ("DP-1".into(), "Desk Monitor".into()),
                    ("HDMI-1".into(), "Side Monitor".into()),
                ]),
                display_work_areas: Default::default(),
                placements: vec![placement("p1", "editor", "", "DP-1", rect(0, 0, 50, 100))],
            }],
            wayland_command: None,
            color: None,
            glyph: None,
            landing_desk: None,
            rerun_on_switch: Vec::new(),
            disabled_items: Vec::new(),
        }
    }

    struct FakeDesktop {
        snapshots: RefCell<Vec<Result<Vec<Window<u32>>, String>>>,
        placed: RefCell<Vec<(u32, Rect)>>,
        place_error: RefCell<Option<String>>,
    }

    impl FakeDesktop {
        fn new(snapshots: Vec<Result<Vec<Window<u32>>, String>>) -> Self {
            Self {
                snapshots: RefCell::new(snapshots),
                placed: RefCell::new(Vec::new()),
                place_error: RefCell::new(None),
            }
        }
    }

    impl WindowAccess for FakeDesktop {
        type Handle = u32;

        fn windows(&self, _: &AppId) -> Result<Vec<Window<Self::Handle>>, String> {
            let mut queue = self.snapshots.borrow_mut();
            if queue.len() > 1 {
                queue.remove(0)
            } else {
                queue.first().cloned().unwrap_or_else(|| Ok(Vec::new()))
            }
        }

        fn place(&self, window: &Self::Handle, _: &AppId, rect: Rect) -> Result<(), String> {
            if let Some(error) = self.place_error.borrow().clone() {
                return Err(error);
            }
            self.placed.borrow_mut().push((*window, rect));
            Ok(())
        }
    }

    impl<T: Clone> Clone for Window<T> {
        fn clone(&self) -> Self {
            Self {
                handle: self.handle.clone(),
                title: self.title.clone(),
                frame: self.frame,
            }
        }
    }

    #[test]
    fn validates_topologies_selectors_rects_and_wayland_command() {
        let valid = sample_profile();
        assert!(validate(&valid).is_ok());

        let mut dup_topology = valid.clone();
        dup_topology.layouts.push(SavedLayout {
            platform: Platform::Linux,
            displays: vec!["HDMI-1".into(), "DP-1".into()],
            display_names: BTreeMap::new(),
            display_work_areas: Default::default(),
            placements: Vec::new(),
        });
        assert!(
            validate(&dup_topology)
                .unwrap_err()
                .contains("distinct set")
        );

        let mut other_platform = valid.clone();
        other_platform.layouts.push(SavedLayout {
            platform: Platform::Macos,
            displays: vec!["DP-1".into(), "HDMI-1".into()],
            display_names: BTreeMap::new(),
            display_work_areas: Default::default(),
            placements: vec![placement("p1", "editor", "", "DP-1", rect(0, 0, 100, 100))],
        });
        assert!(validate(&other_platform).is_ok());

        let mut non_app = valid.clone();
        non_app.layouts[0].placements[0].item_id = "docs".into();
        assert!(validate(&non_app).unwrap_err().contains("Bench app"));

        let mut ambiguous_selectors = valid.clone();
        ambiguous_selectors.layouts[0].placements.push(placement(
            "p2",
            "editor",
            "Notes",
            "HDMI-1",
            rect(50, 0, 50, 100),
        ));
        assert!(validate(&ambiguous_selectors).is_ok());
        assert_eq!(
            ambiguous_placements(&ambiguous_selectors, &ambiguous_selectors.layouts[0]).len(),
            2
        );

        ambiguous_selectors.layouts[0].placements[0].title = "Code".into();
        assert!(validate(&ambiguous_selectors).is_ok());
        assert!(
            ambiguous_placements(&ambiguous_selectors, &ambiguous_selectors.layouts[0]).is_empty()
        );
        ambiguous_selectors.layouts[0].placements[0].title = " Notes ".into();
        assert_eq!(
            ambiguous_placements(&ambiguous_selectors, &ambiguous_selectors.layouts[0]).len(),
            2
        );

        let mut missing_display = valid.clone();
        missing_display.layouts[0].placements[0].display_id = "eDP-1".into();
        assert!(
            validate(&missing_display)
                .unwrap_err()
                .contains("from this setup")
        );

        let mut bad_rect = valid.clone();
        bad_rect.layouts[0].placements[0].rect = rect(0, 0, 0, 100);
        assert!(validate(&bad_rect).unwrap_err().contains("1–100%"));

        let mut padded_display = valid.clone();
        padded_display.layouts[0].displays[0] = " DP-1 ".into();
        assert!(
            validate(&padded_display)
                .unwrap_err()
                .contains("distinct set")
        );

        let mut bad_wayland = valid;
        bad_wayland.wayland_command = Some(CommandSpec {
            mode: CommandMode::Shell {
                script: "   ".into(),
            },
            cwd: None,
            env: Vec::new(),
            timeout_ms: 1000,
            max_output_bytes: 1024,
        });
        assert!(
            validate(&bad_wayland)
                .unwrap_err()
                .contains("Wayland command")
        );
    }

    #[test]
    fn selects_exact_then_closest_topology_and_rejects_ties() {
        let single = SavedLayout {
            platform: Platform::Linux,
            displays: vec!["eDP-1".into()],
            display_names: BTreeMap::new(),
            display_work_areas: Default::default(),
            placements: Vec::new(),
        };
        let dual = SavedLayout {
            platform: Platform::Linux,
            displays: vec!["eDP-1".into(), "DP-1".into()],
            display_names: BTreeMap::new(),
            display_work_areas: Default::default(),
            placements: Vec::new(),
        };
        let triple = SavedLayout {
            platform: Platform::Linux,
            displays: vec!["eDP-1".into(), "DP-1".into(), "HDMI-1".into()],
            display_names: BTreeMap::new(),
            display_work_areas: Default::default(),
            placements: Vec::new(),
        };
        let layouts = vec![single, dual, triple];

        let exact = select(
            &layouts,
            Platform::Linux,
            &[
                display("eDP-1", "Laptop", 0, 0, 1440, 900, true),
                display("DP-1", "Desk", 1440, 0, 2560, 1440, false),
            ],
        )
        .unwrap()
        .unwrap();
        assert_eq!(exact.0.displays.len(), 2);
        assert!(exact.1);

        let closest = select(
            &layouts[1..],
            Platform::Linux,
            &[display("eDP-1", "Laptop", 0, 0, 1440, 900, true)],
        )
        .unwrap()
        .unwrap();
        assert_eq!(closest.0.displays.len(), 2);
        assert!(!closest.1);

        let live = [
            display("eDP-1", "Laptop", 0, 0, 1440, 900, true),
            display("DP-1", "Desk", 1440, 0, 2560, 1440, false),
        ];
        let pair = [layouts[0].clone(), layouts[2].clone()];
        assert_eq!(
            select(&pair, Platform::Linux, &live).unwrap(),
            Some((&layouts[2], false))
        );
        let mut other_triple = layouts[2].clone();
        other_triple.displays[2] = "DP-2".into();
        let tied = [layouts[2].clone(), other_triple];
        assert!(
            select(&tied, Platform::Linux, &live)
                .unwrap_err()
                .contains("equally")
        );

        assert!(
            select(
                &layouts,
                Platform::Macos,
                &[display("eDP-1", "Laptop", 0, 0, 1440, 900, true)]
            )
            .unwrap()
            .is_none()
        );
    }

    #[test]
    fn recovers_unique_setup_names_after_id_churn_and_prefers_exact_ids_at_equal_distance() {
        let setup = |ids: &[&str], names: &[(&str, &str)]| SavedLayout {
            platform: Platform::Linux,
            displays: ids.iter().map(|id| (*id).into()).collect(),
            display_names: names
                .iter()
                .map(|(id, name)| ((*id).into(), (*name).into()))
                .collect(),
            display_work_areas: Default::default(),
            placements: Vec::new(),
        };
        let live = [
            display("eDP-1", "Laptop", 0, 0, 1440, 900, true),
            display("DP-1", "Desk Monitor", 1440, 0, 2560, 1440, false),
        ];
        let by_name = setup(&["eDP-1", "HDMI-1"], &[("HDMI-1", "desk monitor")]);
        let exact = setup(&["eDP-1", "DP-1"], &[]);
        let named_first = [by_name.clone(), exact.clone()];
        assert_eq!(
            select(&named_first, Platform::Linux, &live).unwrap(),
            Some((&exact, true))
        );
        assert_eq!(
            select(&named_first[..1], Platform::Linux, &live).unwrap(),
            Some((&by_name, true))
        );

        let tied_by_name = [
            by_name.clone(),
            setup(&["eDP-1", "DP-3"], &[("DP-3", "Desk Monitor")]),
        ];
        assert!(select(&tied_by_name, Platform::Linux, &live).is_err());
        let duplicate = [
            live[0].clone(),
            live[1].clone(),
            display("DP-3", "Desk Monitor", 4000, 0, 1280, 720, false),
        ];
        assert_eq!(
            select(&tied_by_name[..1], Platform::Linux, &duplicate).unwrap(),
            Some((&by_name, false))
        );

        let duplicated_saved_label = setup(
            &["old-left", "old-right"],
            &[("old-left", "Desk Monitor"), ("old-right", "Desk Monitor")],
        );
        assert_eq!(
            select(
                std::slice::from_ref(&duplicated_saved_label),
                Platform::Linux,
                &live
            )
            .unwrap(),
            Some((&duplicated_saved_label, false))
        );
        for generic in [
            "DP-1",
            "Generic PnP Monitor",
            "Display 1",
            "Built-in Retina Display",
            "XWAYLAND-1",
        ] {
            let generic_setup = setup(&["eDP-1", "HDMI-1"], &[("HDMI-1", generic)]);
            let mut generic_live = live.clone();
            generic_live[1].name = generic.into();
            assert_eq!(
                select(
                    std::slice::from_ref(&generic_setup),
                    Platform::Linux,
                    &generic_live
                )
                .unwrap(),
                Some((&generic_setup, false))
            );
        }
        let distant_exact = setup(&["DP-1", "eDP-1", "DP-3"], &[]);
        let distant_named = setup(&["HDMI-1"], &[("HDMI-1", "Desk Monitor")]);
        assert_eq!(
            select(
                &[distant_named, distant_exact.clone()],
                Platform::Linux,
                &live
            )
            .unwrap(),
            Some((&distant_exact, false))
        );
    }

    #[test]
    fn setup_ranking_uses_relative_geometry_after_display_ids() {
        let live = [
            display("left", "Laptop", -1440, 20, 1440, 900, false),
            display("right", "Desk Monitor", 0, 0, 2560, 1440, true),
        ];
        let layout = SavedLayout {
            platform: Platform::Linux,
            displays: ["left".into(), "right".into()].into(),
            display_names: BTreeMap::from([
                ("left".into(), "Laptop".into()),
                ("right".into(), "Desk Monitor".into()),
            ]),
            display_work_areas: live
                .iter()
                .map(|display| {
                    (
                        display.id.clone(),
                        Rect {
                            x: display.work_area.x + 300,
                            y: display.work_area.y - 90,
                            ..display.work_area
                        },
                    )
                })
                .collect(),
            placements: Vec::new(),
        };
        let mut different = layout.clone();
        different.display_work_areas.get_mut("left").unwrap().y += 200;
        let legacy = SavedLayout {
            display_work_areas: BTreeMap::new(),
            ..layout.clone()
        };
        let mut renamed = layout.clone();
        renamed.displays[0] = "old-left".into();
        let name = renamed.display_names.remove("left").unwrap();
        renamed.display_names.insert("old-left".into(), name);
        let area = renamed.display_work_areas.remove("left").unwrap();
        renamed.display_work_areas.insert("old-left".into(), area);

        assert_eq!(
            select(
                &[different.clone(), legacy.clone(), layout.clone()],
                Platform::Linux,
                &live
            )
            .unwrap(),
            Some((&layout, true))
        );
        assert_eq!(
            select(&[different.clone(), legacy.clone()], Platform::Linux, &live).unwrap(),
            Some((&legacy, true))
        );
        assert_eq!(
            select(&[renamed, different.clone()], Platform::Linux, &live).unwrap(),
            Some((&different, false))
        );

        let mut profile = sample_profile();
        profile.layouts = vec![layout.clone(), different, legacy];
        assert!(validate(&profile).is_ok());
        profile.layouts.push(layout.clone());
        for area in profile
            .layouts
            .last_mut()
            .unwrap()
            .display_work_areas
            .values_mut()
        {
            area.x += 1000;
        }
        assert!(validate(&profile).unwrap_err().contains("distinct set"));
        profile
            .layouts
            .last_mut()
            .unwrap()
            .display_work_areas
            .remove("left");
        assert!(validate(&profile).unwrap_err().contains("valid work area"));
    }

    #[test]
    fn restores_to_ordered_preferred_displays_without_mistaking_reused_connectors() {
        let side = display("new", "HISENSE", -1600, 0, 1600, 900, false);
        let main = display("old", "Laptop", 0, 0, 1440, 900, true);
        let mut slot = placement("one", "editor", "Notes", "old", rect(50, 0, 50, 100));
        slot.preferred_displays = vec![
            PreferredDisplay {
                name: Some("HISENSE".into()),
                id: Some("old".into()),
            },
            PreferredDisplay {
                name: None,
                id: Some("spare".into()),
            },
        ];
        let disconnected = display("spare", "DELL", 1440, 0, 2560, 1440, false);
        let frame = main.work_area.scaled(rect(0, 0, 25, 45));
        let live = [main.clone(), side.clone(), disconnected.clone()];
        assert_eq!(target_display(&live, &slot, frame), Some((&side, false)));
        assert_eq!(
            target_display(&[main.clone(), disconnected.clone()], &slot, frame),
            Some((&disconnected, true))
        );
        assert_eq!(
            target_display(std::slice::from_ref(&main), &slot, frame),
            Some((&main, true))
        );

        let duplicate = display("clone", "HISENSE", 1440, 0, 2560, 1440, false);
        let twin = [main.clone(), side.clone(), duplicate.clone()];
        assert_eq!(target_display(&twin, &slot, frame), Some((&main, true)));
        slot.preferred_displays[0].id = Some("new".into());
        assert_eq!(target_display(&twin, &slot, frame), Some((&side, false)));
        let unnamed = display("new", "DP-1", -1600, 0, 1600, 900, false);
        assert_eq!(
            target_display(&[main.clone(), unnamed.clone()], &slot, frame),
            Some((&unnamed, false))
        );

        let app = AppId::DesktopId {
            id: "org.example.Editor".into(),
        };
        let desktop = FakeDesktop::new(vec![Ok(vec![Window {
            handle: 1,
            title: "Notes".into(),
            frame,
        }])]);
        let outcomes = restore_with(
            &desktop,
            &app,
            &[&slot],
            Ok(live.to_vec()),
            Duration::ZERO,
            Duration::ZERO,
            || Ok(()),
        );
        assert_eq!(
            *desktop.placed.borrow(),
            [(1, side.work_area.scaled(slot.rect))]
        );
        assert!(matches!(
            outcomes.as_slice(),
            [PlacementResult::Restored { .. }]
        ));

        let fallback = PlacementResult::Fallback {
            message: "Preferred display unavailable. Window restored on Laptop.".into(),
        };
        assert!(
            matches!(summarize_placements(&[fallback], true), Some(LayoutOutcome::Restored { message }) if message.contains("first preference was unavailable"))
        );
    }

    #[test]
    fn scales_work_areas_across_negative_origins_and_clamps_overflow() {
        let left_monitor = Rect {
            x: -1920,
            y: 32,
            width: 1920,
            height: 1048,
        };
        assert_eq!(
            left_monitor.scaled(rect(0, 0, 50, 100)),
            Rect {
                x: -1920,
                y: 32,
                width: 960,
                height: 1048,
            }
        );
        let clamped = left_monitor.scaled(rect(80, 90, 50, 40));
        assert_eq!(clamped.x + clamped.width, 0);
        assert_eq!(clamped.y + clamped.height, 32 + 1048);
        assert!(clamped.x >= left_monitor.x);
        assert!(clamped.y >= left_monitor.y);

        let hidpi = Rect {
            x: 0,
            y: 25,
            width: 1512,
            height: 957,
        };
        let right_half = hidpi.scaled(rect(50, 0, 50, 100));
        assert_eq!(
            right_half,
            Rect {
                x: 756,
                y: 25,
                width: 756,
                height: 957
            }
        );
        assert!(right_half.near(
            Rect {
                x: 757,
                y: 24,
                width: 755,
                height: 958
            },
            2
        ));
        assert!(!right_half.near(
            Rect {
                x: 760,
                y: 25,
                width: 756,
                height: 957
            },
            2
        ));
    }

    #[test]
    fn waits_bounded_time_for_launched_windows_and_handles_timeouts() {
        let app = AppId::DesktopId {
            id: "org.example.Editor".into(),
        };
        let p = placement("p1", "editor", "Main", "DP-1", rect(0, 0, 50, 100));
        let displays = vec![display("DP-1", "Desk", 0, 0, 2000, 1000, true)];

        let appearing = FakeDesktop::new(vec![
            Ok(Vec::new()),
            Ok(vec![Window {
                handle: 42,
                title: "Main".into(),
                frame: Rect {
                    x: 10,
                    y: 10,
                    width: 800,
                    height: 600,
                },
            }]),
        ]);
        let results = restore_with(
            &appearing,
            &app,
            &[&p],
            Ok(displays.clone()),
            Duration::from_millis(80),
            Duration::from_millis(5),
            || Ok(()),
        );
        assert_eq!(
            results,
            vec![PlacementResult::Restored {
                message: "Window restored on Desk.".into()
            }]
        );
        assert_eq!(
            *appearing.placed.borrow(),
            vec![(
                42,
                Rect {
                    x: 0,
                    y: 0,
                    width: 1000,
                    height: 1000,
                }
            )]
        );

        let starting = FakeDesktop::new(vec![
            Err("Accessibility could not read the application's windows (-25204).".into()),
            Ok(vec![Window {
                handle: 43,
                title: "Main".into(),
                frame: Rect {
                    x: 10,
                    y: 10,
                    width: 800,
                    height: 600,
                },
            }]),
        ]);
        let results = restore_with(
            &starting,
            &app,
            &[&p],
            Ok(displays.clone()),
            Duration::from_millis(80),
            Duration::from_millis(5),
            || Ok(()),
        );
        assert_eq!(
            results,
            vec![PlacementResult::Restored {
                message: "Window restored on Desk.".into()
            }]
        );
        assert_eq!(starting.placed.borrow().len(), 1);
        assert_eq!(starting.placed.borrow()[0].0, 43);

        let broken = FakeDesktop::new(vec![Err("Window list failed.".into())]);
        let results = restore_with(
            &broken,
            &app,
            &[&p],
            Ok(displays.clone()),
            Duration::from_millis(20),
            Duration::from_millis(5),
            || Ok(()),
        );
        assert_eq!(
            results,
            vec![PlacementResult::Skipped {
                message: "Window list failed.".into()
            }]
        );

        let missing = FakeDesktop::new(vec![Ok(Vec::new())]);
        let start = Instant::now();
        let results = restore_with(
            &missing,
            &app,
            &[&p],
            Ok(displays),
            Duration::from_millis(25),
            Duration::from_millis(5),
            || Ok(()),
        );
        assert!(start.elapsed() < Duration::from_secs(1));
        assert!(matches!(
            results.as_slice(),
            [PlacementResult::Skipped { message }] if message.contains("No window is titled")
        ));
        assert!(missing.placed.borrow().is_empty());
    }

    #[test]
    fn surfaces_ambiguous_matches_and_leaves_unrelated_windows_untouched() {
        let app = AppId::DesktopId {
            id: "org.example.Editor".into(),
        };
        let blank = placement("p1", "editor", "", "DP-1", rect(0, 0, 50, 100));
        let exact = placement("p2", "editor", "Docs", "DP-1", rect(50, 0, 50, 100));
        let displays = vec![display("DP-1", "Desk", 0, 0, 2000, 1000, true)];
        let desktop = FakeDesktop::new(vec![Ok(vec![
            Window {
                handle: 1,
                title: "Docs".into(),
                frame: Rect {
                    x: 0,
                    y: 0,
                    width: 500,
                    height: 500,
                },
            },
            Window {
                handle: 2,
                title: "Unrelated".into(),
                frame: Rect {
                    x: 500,
                    y: 0,
                    width: 500,
                    height: 500,
                },
            },
        ])]);

        let ambiguous = restore_with(
            &desktop,
            &app,
            &[&blank],
            Ok(displays.clone()),
            Duration::ZERO,
            Duration::from_millis(5),
            || Ok(()),
        );
        assert!(matches!(
            ambiguous.as_slice(),
            [PlacementResult::Skipped { message }] if message.contains("Several windows match")
        ));
        assert!(desktop.placed.borrow().is_empty());

        let exact_results = restore_with(
            &desktop,
            &app,
            &[&exact],
            Ok(displays),
            Duration::ZERO,
            Duration::from_millis(5),
            || Ok(()),
        );
        assert!(matches!(
            exact_results.as_slice(),
            [PlacementResult::Restored { .. }]
        ));
        assert_eq!(desktop.placed.borrow().len(), 1);
        assert_eq!(desktop.placed.borrow()[0].0, 1);
    }

    #[test]
    fn applies_current_display_and_primary_fallback_and_handles_adapter_failures() {
        let app = AppId::DesktopId {
            id: "org.example.Editor".into(),
        };
        let p = placement("p1", "editor", "", "MISSING", rect(0, 0, 50, 100));
        let displays = vec![
            display("eDP-1", "Laptop", 0, 0, 1440, 900, true),
            display("HDMI-1", "Side", 1440, 0, 1920, 1080, false),
        ];

        let on_side = FakeDesktop::new(vec![Ok(vec![Window {
            handle: 7,
            title: "Main".into(),
            frame: Rect {
                x: 1600,
                y: 100,
                width: 800,
                height: 600,
            },
        }])]);
        let res = restore_with(
            &on_side,
            &app,
            &[&p],
            Ok(displays.clone()),
            Duration::ZERO,
            Duration::from_millis(5),
            || Ok(()),
        );
        assert_eq!(
            res,
            vec![PlacementResult::Fallback {
                message: "Preferred display unavailable. Window restored on Side.".into()
            }]
        );
        assert_eq!(
            on_side.placed.borrow()[0].1,
            Rect {
                x: 1440,
                y: 0,
                width: 960,
                height: 1080
            }
        );

        let offscreen = FakeDesktop::new(vec![Ok(vec![Window {
            handle: 8,
            title: "Main".into(),
            frame: Rect {
                x: -4000,
                y: -4000,
                width: 400,
                height: 400,
            },
        }])]);
        let res = restore_with(
            &offscreen,
            &app,
            &[&p],
            Ok(displays.clone()),
            Duration::ZERO,
            Duration::from_millis(5),
            || Ok(()),
        );
        assert_eq!(
            res,
            vec![PlacementResult::Fallback {
                message: "Preferred display unavailable. Window restored on Laptop.".into()
            }]
        );

        let denied = restore_with(
            &on_side,
            &app,
            &[&p],
            Err("Allow Nimble in Accessibility.".into()),
            Duration::ZERO,
            Duration::from_millis(5),
            || Ok(()),
        );
        assert_eq!(
            denied,
            vec![PlacementResult::Skipped {
                message: "Allow Nimble in Accessibility.".into()
            }]
        );

        *on_side.place_error.borrow_mut() = Some("Windows denied the window move.".into());
        let rejected = restore_with(
            &on_side,
            &app,
            &[&p],
            Ok(displays.clone()),
            Duration::ZERO,
            Duration::from_millis(5),
            || Ok(()),
        );
        assert_eq!(
            rejected,
            vec![PlacementResult::Skipped {
                message: "Windows denied the window move.".into()
            }]
        );

        let checks = Cell::new(0);
        let aborted = restore_with(
            &FakeDesktop::new(vec![Ok(Vec::new())]),
            &app,
            &[&p],
            Ok(displays),
            Duration::from_secs(4),
            Duration::from_millis(10),
            || {
                checks.set(checks.get() + 1);
                Err("The run was cancelled.".into())
            },
        );
        assert_eq!(checks.get(), 1);
        assert_eq!(
            aborted,
            vec![PlacementResult::Skipped {
                message: "The run was cancelled.".into()
            }]
        );
    }

    #[test]
    fn relative_rects_round_trip_through_scaling_and_clamp_offscreen_windows() {
        let area = Rect {
            x: -1920,
            y: 32,
            width: 1920,
            height: 1048,
        };
        let half = area.scaled(rect(50, 0, 50, 100));
        assert_eq!(relative_rect(area, half), rect(50, 0, 50, 100));
        let inset = area.scaled(rect(10, 20, 30, 40));
        assert_eq!(relative_rect(area, inset), rect(10, 20, 30, 40));
        let overhang = Rect {
            x: -200,
            y: -100,
            width: 960,
            height: 2000,
        };
        assert_eq!(relative_rect(area, overhang), rect(50, 0, 50, 100));
        let left = Rect {
            x: -2500,
            y: 32,
            width: 10,
            height: 10,
        };
        assert_eq!(relative_rect(area, left), rect(0, 0, 1, 1));
        let degenerate = Rect {
            width: 0,
            height: 0,
            ..area
        };
        assert_eq!(relative_rect(degenerate, half), rect(0, 0, 100, 100));
    }

    struct CaptureDesktop {
        windows: BTreeMap<String, Result<Vec<Window<u32>>, String>>,
        asked: RefCell<Vec<String>>,
    }

    impl WindowAccess for CaptureDesktop {
        type Handle = u32;

        fn windows(&self, app: &AppId) -> Result<Vec<Window<Self::Handle>>, String> {
            let AppId::DesktopId { id } = app else {
                return Err("wrong kind".into());
            };
            self.asked.borrow_mut().push(id.clone());
            self.windows
                .get(id)
                .cloned()
                .unwrap_or_else(|| Ok(Vec::new()))
        }

        fn place(&self, _: &Self::Handle, _: &AppId, _: Rect) -> Result<(), String> {
            unreachable!("a capture never moves windows")
        }
    }

    fn window(handle: u32, title: &str, x: i32, y: i32, width: i32, height: i32) -> Window<u32> {
        Window {
            handle,
            title: title.into(),
            frame: Rect {
                x,
                y,
                width,
                height,
            },
        }
    }

    fn running(id: &str, name: &str) -> RunningApp {
        RunningApp {
            app: AppId::DesktopId { id: id.into() },
            name: name.into(),
        }
    }

    #[test]
    fn captures_each_window_once_on_the_display_that_holds_it() {
        let displays = vec![
            display("DP-1", "Desk", 0, 0, 1000, 1000, true),
            display("HDMI-1", "Side", 1000, 0, 1000, 1000, false),
        ];
        let desktop = CaptureDesktop {
            windows: BTreeMap::from([
                (
                    "editor".to_string(),
                    Ok(vec![
                        window(1, "main.rs", 0, 0, 500, 1000),
                        window(2, "Find", 100, 100, 200, 100),
                        window(3, "Empty", 0, 0, 0, 0),
                    ]),
                ),
                ("busy".to_string(), Err("busy".into())),
                (
                    "browser".to_string(),
                    Ok(vec![
                        window(4, "Docs", 1250, 0, 750, 500),
                        window(1, "main.rs", 0, 0, 500, 1000),
                    ]),
                ),
            ]),
            asked: RefCell::new(Vec::new()),
        };
        let windows = capture(
            &desktop,
            &displays,
            vec![
                running("editor", "Editor"),
                running("busy", "Busy"),
                running("browser", "browser"),
                running("editor.desktop", "Editor again"),
            ],
            |handle| (*handle != 2).then(|| handle.to_string()),
            Instant::now() + Duration::from_secs(5),
            Platform::Linux,
            &crate::tiling::TilingConfig::default(),
        );
        assert_eq!(*desktop.asked.borrow(), ["browser", "busy", "editor"]);
        assert_eq!(
            windows,
            [
                OpenWindow {
                    id: "window-1".into(),
                    app: AppId::DesktopId {
                        id: "browser".into()
                    },
                    app_name: "browser".into(),
                    title: "Docs".into(),
                    display_id: "HDMI-1".into(),
                    rect: rect(25, 0, 75, 50),
                    assignment: CapturedAssignment::unsupported(),
                    excluded: false,
                },
                OpenWindow {
                    id: "window-2".into(),
                    app: AppId::DesktopId {
                        id: "browser".into()
                    },
                    app_name: "browser".into(),
                    title: "main.rs".into(),
                    display_id: "DP-1".into(),
                    rect: rect(0, 0, 50, 100),
                    assignment: CapturedAssignment::unsupported(),
                    excluded: false,
                },
            ]
        );
        let late = capture(
            &desktop,
            &displays,
            vec![running("editor", "Editor")],
            |handle| Some(handle.to_string()),
            Instant::now(),
            Platform::Linux,
            &crate::tiling::TilingConfig::default(),
        );
        assert!(late.is_empty());
        let json = serde_json::to_value(&windows[0]).unwrap();
        assert_eq!(json["appName"], "browser");
        assert_eq!(json["displayId"], "HDMI-1");
        assert_eq!(json["app"]["kind"], "desktopId");
    }

    struct ParkedDesktop;

    impl WindowAccess for ParkedDesktop {
        type Handle = u32;

        fn capture_assignment(&self, handle: &Self::Handle) -> (CapturedAssignment, Option<Rect>) {
            let assignment = CapturedAssignment::Managed {
                desk: "Mail".into(),
                order: 0,
            };
            let logical = (*handle == 1).then_some(Rect {
                x: 1500,
                y: 0,
                width: 500,
                height: 500,
            });
            (assignment, logical)
        }

        fn windows(&self, _: &AppId) -> Result<Vec<Window<Self::Handle>>, String> {
            Ok(vec![
                window(1, "Inbox", -2500, 0, 500, 500),
                window(2, "Draft", 250, 250, 500, 500),
            ])
        }

        fn place(&self, _: &Self::Handle, _: &AppId, _: Rect) -> Result<(), String> {
            unreachable!("a capture never moves windows")
        }
    }

    #[test]
    fn captures_a_parked_window_by_its_logical_frame() {
        let displays = vec![
            display("DP-1", "Desk", 0, 0, 1000, 1000, true),
            display("HDMI-1", "Side", 1000, 0, 1000, 1000, false),
        ];
        let windows = capture(
            &ParkedDesktop,
            &displays,
            vec![running("mail", "Mail")],
            |handle| Some(handle.to_string()),
            Instant::now() + Duration::from_secs(5),
            Platform::Linux,
            &crate::tiling::TilingConfig::default(),
        );
        assert_eq!(windows[0].title, "Inbox");
        assert_eq!(windows[0].display_id, "HDMI-1");
        assert_eq!(windows[0].rect, rect(50, 0, 50, 50));
        assert_eq!(windows[1].display_id, "DP-1");
        assert_eq!(windows[1].rect, rect(25, 25, 50, 50));
    }

    fn sized(width: i32, height: i32) -> Rect {
        Rect {
            x: 100,
            y: 50,
            width,
            height,
        }
    }

    #[test]
    fn a_window_counts_as_placed_only_when_a_step_leaves_it_smaller() {
        let asked = sized(503, 407);
        for landed in [asked, sized(505, 402), sized(497, 385), sized(503, 376)] {
            assert!(settled_near(landed, asked), "{landed:?}");
        }
        let moved = Rect { x: 110, ..asked };
        for elsewhere in [moved, sized(510, 407), sized(503, 430), sized(503, 300)] {
            assert!(!settled_near(elsewhere, asked), "{elsewhere:?}");
        }
    }

    #[test]
    fn a_window_macos_rounds_up_steps_down_but_one_at_its_smallest_size_does_not() {
        for step in 1..=32 {
            for asked in 400..440 {
                let round = |size: i32| (size + step / 2) / step * step;
                let asked = sized(asked, asked);
                let first = sized(round(asked.width), round(asked.height));
                let landed = one_step_smaller(first, asked).map_or(first, |smaller| {
                    sized(round(smaller.width), round(smaller.height))
                });
                assert!(settled_near(landed, asked), "{step} {asked:?} {landed:?}");
            }
        }
        for smallest in [410, 420, 460] {
            let asked = sized(400, 400);
            let first = sized(smallest, 400);
            let landed = one_step_smaller(first, asked).map_or(first, |smaller| {
                sized(smaller.width.max(smallest), smaller.height)
            });
            assert!(!settled_near(landed, asked), "{smallest}");
        }
    }

    #[test]
    fn titles_name_a_folder_the_way_editors_write_them() {
        let folder = "/Volumes/data/dev/nimble";
        for title in [
            "mod.rs — nimble",
            "nimble",
            "● mod.rs — nimble",
            "Nimble – Visual Studio Code",
            "~/dev/nimble",
        ] {
            assert!(names_folder(title, folder), "{title}");
            assert!(names_folder(title, "/Volumes/data/dev/nimble/"), "{title}");
        }
        for title in ["nimble-docs", "mod.rs — nimble-docs", "my nimble", ""] {
            assert!(!names_folder(title, folder), "{title}");
        }
        assert!(!names_folder("anything", "/"));
        for title in [
            "main.rs (nimble) - Sublime Text",
            "main.rs \u{2022} (docs, nimble) - Sublime Text (UNREGISTERED)",
            "untitled (nimble, docs) \u{2014} Sublime Text",
        ] {
            assert!(names_folder(title, "/dev/nimble"), "{title}");
        }
        assert!(names_folder(
            "a.rs (site (old)) - Sublime Text",
            "/dev/site (old)"
        ));
        for title in [
            "nimble (docs) - Sublime Text",
            "a.rs (nimble-docs) - Sublime Text",
            "a (nimble).rs (docs) - Sublime Text",
            "a(nimble) - Sublime Text",
            "main.rs (nimble)",
        ] {
            assert!(!names_folder(title, "/dev/nimble"), "{title}");
        }
        assert!(names_folder("main.rs — Caf\u{e9}", "/Users/me/Cafe\u{301}"));
        assert!(names_folder("main.rs — Cafe\u{301}", "/Users/me/Caf\u{e9}"));
        assert!(slots_clash(
            ("", Some("/a/Cafe\u{301}")),
            ("", Some("/b/Caf\u{e9}"))
        ));
        assert!(slots_clash(("", None), ("", Some("/a/one"))));
        assert!(slots_clash(("", Some("/a/one")), ("", Some("/b/One"))));
        assert!(slots_clash(("x — one", None), ("", Some("/a/one"))));
        assert!(slots_clash(("Main", None), ("Main", None)));
        assert!(!slots_clash(("", Some("/a/one")), ("", Some("/a/two"))));
        assert!(!slots_clash(
            ("Main", Some("/a/one")),
            ("Other", Some("/a/one"))
        ));
    }

    #[test]
    fn every_window_placed_is_no_problem_even_with_the_closest_setup() {
        let placed = PlacementResult::Restored {
            message: "ok".into(),
        };
        assert_eq!(
            summarize_placements(&[placed.clone(), placed], false),
            Some(LayoutOutcome::Restored {
                message: "Placed 2 windows. Used the closest saved display setup.".into()
            })
        );
    }

    #[test]
    fn summarizes_restored_partial_and_unavailable_outcomes() {
        assert_eq!(summarize_placements(&[], true), None);
        assert_eq!(
            summarize_placements(
                &[PlacementResult::Restored {
                    message: "ok".into()
                }],
                true
            ),
            Some(LayoutOutcome::Restored {
                message: "Placed 1 window.".into()
            })
        );
        assert_eq!(
            summarize_placements(
                &[
                    PlacementResult::Restored {
                        message: "ok".into()
                    },
                    PlacementResult::Fallback {
                        message: "fb".into()
                    },
                    PlacementResult::Skipped {
                        message: "sk".into()
                    },
                ],
                false
            ),
            Some(LayoutOutcome::Partial {
                message:
                    "2 of 3 windows placed. 1 went to another display because the first preference was unavailable. Used the closest saved display setup."
                        .into()
            })
        );
        assert_eq!(
            summarize_placements(
                &[PlacementResult::Skipped {
                    message: "sk".into()
                }],
                true
            ),
            Some(LayoutOutcome::Unavailable {
                message: "No windows were placed.".into()
            })
        );
    }

    #[test]
    fn placement_desk_validates_and_inspect_preserves_windows_without_guessing() {
        let mut bad = sample_profile();
        bad.layouts[0].placements[0].desk = Some("   ".into());
        assert!(validate(&bad).unwrap_err().contains("Workspace name"));

        let mut with_desk = sample_profile();
        with_desk.layouts[0].placements[0].desk = Some("dev".into());
        assert!(validate(&with_desk).is_ok());

        let app = AppId::DesktopId {
            id: "org.example.Editor".into(),
        };
        let p_matched = placement("p1", "editor", "Docs", "DP-1", rect(0, 0, 50, 100));
        let p_missing = placement("p2", "editor", "Notes", "DP-1", rect(50, 0, 50, 100));
        let p_ambiguous = placement("p3", "editor", "", "DP-1", rect(0, 50, 50, 50));

        let desktop = FakeDesktop {
            snapshots: RefCell::new(vec![Ok(vec![
                Window {
                    handle: 11,
                    title: "Docs".into(),
                    frame: Rect {
                        x: 0,
                        y: 0,
                        width: 400,
                        height: 600,
                    },
                },
                Window {
                    handle: 22,
                    title: "Scratch".into(),
                    frame: Rect {
                        x: 400,
                        y: 0,
                        width: 400,
                        height: 600,
                    },
                },
            ])]),
            placed: RefCell::new(Vec::new()),
            place_error: RefCell::new(None),
        };
        let (inspected, focus_handle) = inspect_existing_on(
            &desktop,
            &app,
            None,
            &[&p_matched, &p_missing, &p_ambiguous],
            Platform::Linux,
            &crate::tiling::TilingConfig::default(),
            &HashSet::new(),
            || Ok(()),
        );
        assert!(desktop.placed.borrow().is_empty());
        assert_eq!(focus_handle, Some(11));
        assert!(matches!(inspected[0], PlacementResult::Preserved { .. }));
        assert!(matches!(inspected[1], PlacementResult::Skipped { .. }));
        assert!(matches!(inspected[2], PlacementResult::Skipped { .. }));

        let displays = vec![display("DP-1", "Main", 0, 0, 1000, 800, true)];
        let (placed_res, placed_focus) = restore_with_focus(
            &desktop,
            &app,
            None,
            &[&p_matched],
            Ok(displays),
            Duration::ZERO,
            Duration::ZERO,
            Platform::Linux,
            &crate::tiling::TilingConfig::default(),
            &mut Seeking::default(),
            || Ok(()),
        );
        assert!(matches!(placed_res[0], PlacementResult::Restored { .. }));
        assert_eq!(placed_focus, Some(11));
        assert_eq!(
            summarize_placements(
                &[
                    PlacementResult::Restored {
                        message: "ok".into()
                    },
                    PlacementResult::Preserved {
                        message: "kept".into()
                    },
                ],
                true
            ),
            Some(LayoutOutcome::Restored {
                message: "Placed 1 window and kept 1 in place.".into()
            })
        );
        assert_eq!(
            summarize_placements(
                &[
                    PlacementResult::Restored {
                        message: "ok".into()
                    },
                    PlacementResult::Restored {
                        message: "ok2".into()
                    },
                    PlacementResult::Preserved {
                        message: "k1".into()
                    },
                    PlacementResult::Preserved {
                        message: "k2".into()
                    },
                    PlacementResult::Preserved {
                        message: "k3".into()
                    },
                ],
                true
            ),
            Some(LayoutOutcome::Restored {
                message: "Placed 2 windows and kept 3 in place.".into()
            })
        );
        assert!(matches!(
            summarize_placements(&inspected, true),
            Some(LayoutOutcome::Partial { message })
                if message == "1 of 3 windows placed."
        ));
        assert!(
            unsupported_desk_note(Some("dev"))
                .unwrap()
                .contains("not supported")
        );
    }
}
