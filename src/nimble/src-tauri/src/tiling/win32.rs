//! Rules for Windows windows that do not need the Win32 API, so they are
//! tested on every system.

use super::tree::Rect;

/// What Windows reports about a top-level window when Nimble decides whether
/// to manage it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Candidate {
    pub visible: bool,
    /// The `DWMWA_CLOAKED` value. Windows on another virtual desktop are
    /// cloaked by the shell; every other cloak means the app hid itself.
    pub cloaked: u32,
    pub on_current_desktop: bool,
    pub owned: bool,
    pub tool_window: bool,
    pub no_activate: bool,
    pub app_window: bool,
    pub child: bool,
    pub titled: bool,
    pub class: String,
    pub own_process: bool,
    /// The window's process runs as administrator while Nimble does not.
    pub elevated: bool,
}

const SHELL_CLASSES: &[&str] = &[
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "Windows.UI.Core.CoreWindow",
    "NotifyIconOverflowWindow",
    "TopLevelWindowForOverflowXamlIsland",
    "XamlExplorerHostIslandWindow",
];

impl Candidate {
    /// A normal window: visible, on this virtual desktop, not a tool, popup
    /// or owned dialog, and not part of the shell or Nimble itself.
    pub(crate) fn normal(&self) -> bool {
        self.visible && self.cloaked == 0 && self.on_current_desktop && self.normal_shape()
    }

    /// A window recovery can still find: a normal window that may be
    /// minimised or on another virtual desktop, where the shell cloaks it.
    pub(crate) fn recoverable(&self) -> bool {
        let elsewhere = !self.on_current_desktop && self.cloaked & !SHELL_CLOAK == 0;
        self.visible && (self.cloaked == 0 || elsewhere) && self.normal_shape()
    }

    fn normal_shape(&self) -> bool {
        !self.own_process
            && !self.elevated
            && !self.child
            && !self.tool_window
            && (self.app_window || (!self.owned && !self.no_activate && self.titled))
            && !SHELL_CLASSES.contains(&self.class.as_str())
    }
}

/// `DWM_CLOAKED_SHELL`: the shell cloaks windows on other virtual desktops.
const SHELL_CLOAK: u32 = 0x2;

/// Why some windows stay floating: Windows does not let an app without
/// administrator rights move or minimise an administrator's windows.
pub(crate) fn elevated_note<'a>(apps: impl IntoIterator<Item = &'a str>) -> Option<String> {
    let apps: Vec<&str> = apps.into_iter().collect();
    (!apps.is_empty()).then(|| {
        format!(
            "{} runs as administrator, so its windows stay floating: Windows doesn't let Nimble move them.",
            apps.join(", ")
        )
    })
}

/// The outer rectangle that makes a window's visible frame land on `target`.
/// Windows 10 and 11 draw invisible resize borders outside the visible frame,
/// and `SetWindowPos` places the outer rectangle.
pub(crate) fn outer_for(target: Rect, outer: Rect, visible: Rect) -> Rect {
    let left = visible.x - outer.x;
    let top = visible.y - outer.y;
    let right = (outer.x + outer.width) - (visible.x + visible.width);
    let bottom = (outer.y + outer.height) - (visible.y + visible.height);
    Rect {
        x: target.x - left,
        y: target.y - top,
        width: (target.width + left + right).max(1),
        height: (target.height + top + bottom).max(1),
    }
}

/// Tiling window managers that already move every window on Windows.
const MANAGERS: &[(&str, &str)] = &[
    ("komorebi.exe", "komorebi"),
    ("glazewm.exe", "GlazeWM"),
    ("glazewm-watcher.exe", "GlazeWM"),
];

/// The name of a tiling window manager among the running process names.
pub(crate) fn conflict<'a>(processes: impl IntoIterator<Item = &'a str>) -> Option<String> {
    processes.into_iter().find_map(|process| {
        let file = process.rsplit(['\\', '/']).next().unwrap_or(process);
        MANAGERS
            .iter()
            .find(|(executable, _)| file.eq_ignore_ascii_case(executable))
            .map(|(_, name)| (*name).to_owned())
    })
}

/// Whether a window covers at least 32 by 32 pixels of an area.
pub(crate) fn overlaps(frame: Rect, area: Rect) -> bool {
    let width = (frame.x + frame.width).min(area.x + area.width) - frame.x.max(area.x);
    let height = (frame.y + frame.height).min(area.y + area.height) - frame.y.max(area.y);
    width >= 32 && height >= 32
}

/// A short app name from an executable path or packaged app ID.
pub(crate) fn app_name(app: &crate::runtime::action::AppId) -> String {
    use crate::runtime::action::AppId;
    match app {
        AppId::Exe { path } => {
            let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
            let lower = file.to_ascii_lowercase();
            lower
                .strip_suffix(".exe")
                .map_or(file, |stem| &file[..stem.len()])
                .to_owned()
        }
        AppId::Aumid { id } => id
            .split_once('!')
            .map_or(id.as_str(), |(family, _)| family)
            .split('_')
            .next()
            .unwrap_or(id)
            .to_owned(),
        AppId::BundleId { id } | AppId::DesktopId { id } => id.clone(),
    }
}

/// A Windows `FILETIME` as the `(seconds, nanoseconds)` pair recovery stores
/// for a process start.
pub(crate) fn start_time(filetime: u64) -> (u64, u64) {
    (filetime / 10_000_000, (filetime % 10_000_000) * 100)
}

const EVENT_SYSTEM_FOREGROUND: u32 = 0x0003;
const EVENT_SYSTEM_MOVESIZEEND: u32 = 0x000B;
const EVENT_SYSTEM_MINIMIZESTART: u32 = 0x0016;
const EVENT_SYSTEM_MINIMIZEEND: u32 = 0x0017;
const EVENT_OBJECT_DESTROY: u32 = 0x8001;
const EVENT_OBJECT_SHOW: u32 = 0x8002;
const EVENT_OBJECT_HIDE: u32 = 0x8003;
const EVENT_OBJECT_CLOAKED: u32 = 0x8017;
const EVENT_OBJECT_UNCLOAKED: u32 = 0x8018;

/// Whether a WinEvent about a window should wake the manager: a top-level
/// window opening, closing, hiding, minimising, finishing a move or resize,
/// or coming to the front. Events about a window's parts are ignored.
pub(crate) fn wakes(event: u32, whole_window: bool, itself: bool) -> bool {
    let window_event = matches!(
        event,
        EVENT_SYSTEM_FOREGROUND
            | EVENT_SYSTEM_MOVESIZEEND
            | EVENT_SYSTEM_MINIMIZESTART
            | EVENT_SYSTEM_MINIMIZEEND
    );
    let object_event = matches!(
        event,
        EVENT_OBJECT_DESTROY
            | EVENT_OBJECT_SHOW
            | EVENT_OBJECT_HIDE
            | EVENT_OBJECT_CLOAKED
            | EVENT_OBJECT_UNCLOAKED
    );
    window_event || (object_event && whole_window && itself)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::action::AppId;

    fn window() -> Candidate {
        Candidate {
            visible: true,
            on_current_desktop: true,
            titled: true,
            class: "Notepad".into(),
            ..Candidate::default()
        }
    }

    #[test]
    fn normal_windows_are_visible_titled_unowned_windows_on_this_desktop() {
        assert!(window().normal());
        for skipped in [
            Candidate {
                visible: false,
                ..window()
            },
            Candidate {
                tool_window: true,
                ..window()
            },
            Candidate {
                owned: true,
                ..window()
            },
            Candidate {
                titled: false,
                ..window()
            },
            Candidate {
                no_activate: true,
                ..window()
            },
            Candidate {
                child: true,
                ..window()
            },
            Candidate {
                own_process: true,
                ..window()
            },
            Candidate {
                cloaked: 2,
                ..window()
            },
            Candidate {
                on_current_desktop: false,
                ..window()
            },
            Candidate {
                class: "Shell_TrayWnd".into(),
                ..window()
            },
        ] {
            assert!(!skipped.normal(), "{skipped:?}");
        }
    }

    #[test]
    fn an_owned_window_that_asks_for_a_taskbar_button_is_normal() {
        let owned = Candidate {
            owned: true,
            app_window: true,
            ..window()
        };
        assert!(owned.normal());
        assert!(
            !Candidate {
                tool_window: true,
                ..owned
            }
            .normal()
        );
    }

    #[test]
    fn a_window_on_another_virtual_desktop_is_left_alone_but_can_be_recovered() {
        let elsewhere = Candidate {
            on_current_desktop: false,
            cloaked: SHELL_CLOAK,
            ..window()
        };
        assert!(!elsewhere.normal());
        assert!(elsewhere.recoverable());
        assert!(window().recoverable());
        assert!(
            !Candidate {
                cloaked: 1,
                ..elsewhere.clone()
            }
            .recoverable(),
            "an app's own cloak is not another desktop"
        );
        assert!(
            !Candidate {
                on_current_desktop: true,
                ..elsewhere.clone()
            }
            .recoverable()
        );
        assert!(
            !Candidate {
                visible: false,
                ..window()
            }
            .recoverable()
        );
        assert!(
            !Candidate {
                tool_window: true,
                ..elsewhere
            }
            .recoverable()
        );
    }

    #[test]
    fn administrator_windows_are_neither_tiled_nor_hidden() {
        let elevated = Candidate {
            elevated: true,
            ..window()
        };
        assert!(!elevated.normal());
        assert!(!elevated.recoverable());
        assert_eq!(elevated_note([]), None);
        assert_eq!(
            elevated_note(["Taskmgr"]).as_deref(),
            Some(
                "Taskmgr runs as administrator, so its windows stay floating: Windows doesn't let Nimble move them."
            )
        );
    }

    #[test]
    fn invisible_borders_are_added_around_the_target_frame() {
        let outer = Rect {
            x: 93,
            y: 100,
            width: 814,
            height: 607,
        };
        let visible = Rect {
            x: 100,
            y: 100,
            width: 800,
            height: 600,
        };
        let target = Rect {
            x: 10,
            y: 10,
            width: 400,
            height: 300,
        };
        assert_eq!(
            outer_for(target, outer, visible),
            Rect {
                x: 3,
                y: 10,
                width: 414,
                height: 307,
            }
        );
        assert_eq!(outer_for(target, visible, visible), target);
    }

    #[test]
    fn komorebi_and_glazewm_are_reported_as_conflicts() {
        assert_eq!(conflict(["explorer.exe", "notepad.exe"]), None);
        assert_eq!(
            conflict(["explorer.exe", "KOMOREBI.EXE"]),
            Some("komorebi".into())
        );
        assert_eq!(
            conflict([r"C:\Program Files\glzr.io\GlazeWM\glazewm.exe"]),
            Some("GlazeWM".into())
        );
        assert_eq!(conflict(["komorebic.exe", "komorebi-bar.exe"]), None);
    }

    #[test]
    fn app_names_come_from_the_executable_or_package() {
        assert_eq!(
            app_name(&AppId::Exe {
                path: r"C:\Windows\System32\Notepad.EXE".into()
            }),
            "Notepad"
        );
        assert_eq!(
            app_name(&AppId::Aumid {
                id: "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App".into()
            }),
            "Microsoft.WindowsCalculator"
        );
    }

    #[test]
    fn only_whole_window_events_wake_the_manager() {
        assert!(wakes(EVENT_SYSTEM_FOREGROUND, false, false));
        assert!(wakes(EVENT_SYSTEM_MOVESIZEEND, true, true));
        assert!(wakes(EVENT_SYSTEM_MINIMIZESTART, true, true));
        assert!(wakes(EVENT_OBJECT_SHOW, true, true));
        assert!(wakes(EVENT_OBJECT_DESTROY, true, true));
        assert!(wakes(EVENT_OBJECT_UNCLOAKED, true, true));
        assert!(!wakes(EVENT_OBJECT_SHOW, false, true));
        assert!(!wakes(EVENT_OBJECT_HIDE, true, false));
        assert!(!wakes(0x800B, true, true));
    }

    #[test]
    fn reference_windows_must_cover_part_of_the_display() {
        let area = Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1040,
        };
        let frame = |x, y| Rect {
            x,
            y,
            width: 400,
            height: 300,
        };
        assert!(overlaps(frame(100, 100), area));
        assert!(overlaps(frame(1520 + 368, 100), area));
        assert!(!overlaps(frame(1920 - 31, 100), area));
        assert!(!overlaps(frame(2000, 100), area));
    }

    #[test]
    fn process_start_times_keep_their_precision() {
        assert_eq!(
            start_time(133_000_000_001_234_567),
            (13_300_000_000, 123_456_700)
        );
    }
}
