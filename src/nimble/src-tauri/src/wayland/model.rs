use serde::{Deserialize, Serialize};

use crate::runtime::action::AppId;
use crate::tiling::{Observed, Rect, WindowId, WindowTraits};

const MAIN_TITLE: &str = "Nimble";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct Frame {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Frame {
    pub fn centre(self) -> (i32, i32) {
        (self.x + self.width / 2, self.y + self.height / 2)
    }

    pub fn contains(self, (x, y): (i32, i32)) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }
}

pub(super) fn display_of<T>(
    displays: &[T],
    frame: Frame,
    area: impl Fn(&T) -> Frame,
) -> Option<&T> {
    let shared = |display: &T| {
        let area = area(display);
        let across = (frame.x + frame.width).min(area.x + area.width) - frame.x.max(area.x);
        let down = (frame.y + frame.height).min(area.y + area.height) - frame.y.max(area.y);
        i64::from(across.max(0)) * i64::from(down.max(0))
    };
    displays
        .iter()
        .find(|display| area(display).contains(frame.centre()))
        .or_else(|| displays.iter().rev().max_by_key(|display| shared(display)))
}

impl From<Frame> for Rect {
    fn from(frame: Frame) -> Self {
        Rect {
            x: frame.x,
            y: frame.y,
            width: frame.width,
            height: frame.height,
        }
    }
}

impl From<Rect> for Frame {
    fn from(rect: Rect) -> Self {
        Self {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Display {
    pub id: String,
    pub name: String,
    pub index: usize,
    pub frame: Frame,
    pub work_area: Frame,
    /// The work area without the space Nimble's own bar reserves. Missing from
    /// compositors other than GNOME and from older copies of its extension.
    pub clear_area: Option<Frame>,
    /// A window covers the whole display.
    pub fullscreen: bool,
    pub scale: f64,
    pub primary: bool,
}

impl Display {
    #[cfg(test)]
    pub fn screen(&self) -> crate::tiling::Screen {
        crate::tiling::Screen {
            id: self.id.clone(),
            name: self.name.clone(),
            bounds: Some(self.frame.into()),
            work_area: self.work_area.into(),
            primary: self.primary,
            built_in: false,
            app_kit_screen_index: None,
            former_name: None,
            dpi: None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Window {
    pub id: WindowId,
    pub pid: i32,
    pub title: String,
    pub wm_class: String,
    pub app_id: String,
    pub frame: Frame,
    pub monitor: i32,
    pub minimised: bool,
    pub normal: bool,
    pub transient: bool,
    pub resizable: bool,
    pub fullscreen: bool,
    pub maximised: bool,
    pub resized_by_hand: Option<bool>,
    pub fixed_size: bool,
    pub nimble: bool,
    pub current_workspace: Option<bool>,
    pub shown: Option<bool>,
    pub hidden_by_nimble: bool,
    pub everywhere: bool,
}

impl Window {
    pub fn on_current_workspace(&self) -> bool {
        self.current_workspace.unwrap_or(true)
    }

    pub fn left_alone(&self) -> bool {
        !self.on_current_workspace() || (self.everywhere && !self.hidden_by_nimble)
    }

    pub fn shown(&self) -> bool {
        self.shown.unwrap_or(true)
    }

    pub fn main_window_of_nimble(&self) -> bool {
        self.nimble && self.title == MAIN_TITLE
    }

    pub fn manageable(&self) -> bool {
        self.normal && !self.transient && !self.nimble && !self.fullscreen
    }

    /// A dialog: a window that names its owner, or one Sway or Hyprland
    /// floats beside a tile of its app. Nimble leaves it alone unless a float
    /// rule matches it.
    pub fn dialog(&self) -> bool {
        self.transient && !self.nimble && !self.fullscreen
    }

    pub fn desktop_id(&self) -> Option<String> {
        let id = if self.app_id.is_empty() {
            &self.wm_class
        } else {
            &self.app_id
        };
        let id = id.strip_suffix(".desktop").unwrap_or(id);
        (!id.is_empty()).then(|| id.to_string())
    }

    pub fn app_name(&self) -> String {
        if self.wm_class.is_empty() {
            self.app_id
                .rsplit('.')
                .next()
                .unwrap_or_default()
                .to_string()
        } else {
            self.wm_class.clone()
        }
    }

    pub fn observed(&self) -> Observed {
        Observed {
            id: self.id,
            bundle_id: None,
            app_ids: self
                .desktop_id()
                .map(|id| AppId::DesktopId { id })
                .into_iter()
                .collect(),
            app_name: self.app_name().into(),
            traits: WindowTraits {
                class: self.wm_class.clone(),
                title: self.title.clone(),
                fixed_size: self.fixed_size && !self.fullscreen,
                dialog: self.transient,
            },
            frame: self.frame.into(),
        }
    }
}

pub(crate) fn dialogs(windows: impl Iterator<Item = (i32, bool, bool)>) -> Vec<bool> {
    let windows: Vec<(i32, bool, bool)> = windows.collect();
    windows
        .iter()
        .enumerate()
        .map(|(at, &(pid, floating, kept))| {
            floating
                && !kept
                && windows
                    .iter()
                    .enumerate()
                    .any(|(other, &(owner, floats, held))| {
                        other != at && owner == pid && (!floats || held)
                    })
        })
        .collect()
}

pub fn stat_start(stat: &str) -> Option<u64> {
    let after_name = &stat[stat.rfind(')')? + 1..];
    after_name.split_whitespace().nth(19)?.parse().ok()
}

pub fn process_start(pid: i32) -> Option<u64> {
    stat_start(&std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_names_and_ids_fall_back_sensibly() {
        let window = Window {
            app_id: "org.gnome.Nautilus".into(),
            ..Window::default()
        };
        assert_eq!(window.app_name(), "Nautilus");
        assert_eq!(window.desktop_id().as_deref(), Some("org.gnome.Nautilus"));
        let bare = Window::default();
        assert_eq!(bare.desktop_id(), None);
        let desktop = Window {
            wm_class: "firefox.desktop".into(),
            ..Window::default()
        };
        assert_eq!(desktop.desktop_id().as_deref(), Some("firefox"));
    }

    #[test]
    fn rules_see_the_title_and_a_transient_window_as_a_dialog() {
        let dialog = Window {
            title: "Save as".into(),
            transient: true,
            ..Window::default()
        };
        let traits = dialog.observed().traits;
        assert_eq!(traits.title, "Save as");
        assert!(traits.dialog);
        assert!(!Window::default().observed().traits.dialog);
    }

    #[test]
    fn a_fixed_size_window_counts_only_outside_fullscreen() {
        let fixed = Window {
            wm_class: "wizard".into(),
            fixed_size: true,
            ..Window::default()
        };
        assert!(fixed.observed().traits.fixed_size);
        assert_eq!(fixed.observed().traits.class, "wizard");
        let fullscreen = Window {
            fullscreen: true,
            ..fixed
        };
        assert!(!fullscreen.observed().traits.fixed_size);
        let older: Window = serde_json::from_str(r#"{"id":1,"resizable":false}"#).unwrap();
        assert!(!older.observed().traits.fixed_size);
    }

    #[test]
    fn a_window_off_the_edge_belongs_to_the_display_it_shows_on() {
        let area = |x, y, width, height| Frame {
            x,
            y,
            width,
            height,
        };
        let displays = [
            area(0, 0, 1280, 800),
            area(1280, 0, 1000, 700),
            area(1280, 700, 1000, 700),
        ];
        let on = |frame| display_of(&displays, frame, |area| *area).copied();
        assert_eq!(on(area(2100, 10, 800, 680)), Some(displays[1]));
        assert_eq!(on(area(2100, 710, 800, 680)), Some(displays[2]));
        assert_eq!(on(area(1000, 10, 800, 600)), Some(displays[1]));
        assert_eq!(on(area(9000, 9000, 10, 10)), Some(displays[0]));
        assert_eq!(display_of(&[], displays[0], |area: &Frame| *area), None);
    }

    #[test]
    fn reads_the_process_start_time() {
        let stat = "42 (my (odd) app) S 1 1 1 0 -1 4194304 0 0 0 0 5 6 0 0 20 0 1 0 9001 100 200 0";
        assert_eq!(stat_start(stat), Some(9001));
        assert_eq!(stat_start("garbage"), None);
    }
}
