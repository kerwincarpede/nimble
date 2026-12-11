#[cfg(target_os = "linux")]
pub(crate) mod apps;
#[cfg(target_os = "linux")]
mod connection;
#[cfg(target_os = "linux")]
pub(crate) mod desktop;
#[cfg(all(target_os = "linux", test))]
pub(crate) mod fake;
#[cfg(target_os = "linux")]
mod hyprland;
#[cfg(target_os = "linux")]
mod kwin;
pub(crate) mod model;
#[cfg(target_os = "linux")]
mod own_windows;
#[cfg(target_os = "linux")]
pub(crate) mod runtime;
#[cfg(target_os = "linux")]
mod socket;
#[cfg(target_os = "linux")]
mod sway;
#[cfg(target_os = "linux")]
mod watch;

#[cfg(target_os = "linux")]
pub(crate) use connection::{
    compositor, connection, manages, ready, reconnect, session, stop, support,
};
#[cfg(target_os = "linux")]
pub(crate) use own_windows::{place_own_window, zone_reference_windows};
#[cfg(target_os = "linux")]
pub(crate) use watch::start;

use serde::Serialize;

use crate::tiling::{Move, Rect, WindowId};
use model::{Display, Window};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Session {
    Gnome,
    Sway,
    Kde,
    Hyprland,
}

impl Session {
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Gnome => "GNOME",
            Self::Sway => "Sway",
            Self::Kde => "KDE Plasma",
            Self::Hyprland => "Hyprland",
        }
    }

    pub(crate) const fn code(self) -> &'static str {
        match self {
            Self::Gnome => "gnome",
            Self::Sway => "sway",
            Self::Kde => "kde",
            Self::Hyprland => "hyprland",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Event {
    Windows,
    Moved,
    Focus,
    Displays,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    Unsupported(String),
    Unreachable(String),
}

impl Refusal {
    pub(crate) fn reason(&self) -> &str {
        match self {
            Self::Unsupported(reason) | Self::Unreachable(reason) => reason,
        }
    }
}

pub(crate) trait Compositor: Send + Sync {
    fn session(&self) -> Session;
    fn displays(&self) -> Result<Vec<Display>, String>;
    fn windows(&self) -> Result<Vec<Window>, String>;
    fn focused(&self) -> Result<WindowId, String>;
    fn pointer(&self) -> Result<(i32, i32), String>;
    fn move_windows(&self, moves: &[Move]) -> Result<(), String>;
    fn focus(&self, id: WindowId) -> Result<(), String>;
    fn raise(&self, id: WindowId) -> Result<(), String>;
    fn set_minimised(&self, id: WindowId, minimised: bool) -> Result<(), String>;
    fn hide_for_user(&self, id: WindowId) -> Result<(), String>;
    fn close(&self, id: WindowId) -> Result<(), String>;

    fn button_held(&self) -> Result<bool, String> {
        Ok(false)
    }

    fn locked(&self) -> Result<bool, String> {
        Ok(false)
    }

    fn focused_window(&self) -> Result<Option<Window>, String> {
        let id = self.focused()?;
        if id == 0 {
            return Ok(None);
        }
        Ok(self.windows()?.into_iter().find(|window| window.id == id))
    }

    fn place_bench_window(&self, id: WindowId, frame: Rect) -> Result<(), String> {
        self.move_windows(&[Move { id, frame }])
    }

    fn keep(&self, _windows: &[WindowId]) -> Result<(), String> {
        Ok(())
    }

    fn release(&self, _windows: Option<&[WindowId]>) -> Result<(), String> {
        Ok(())
    }

    fn place_surface(&self, _title: &str, _frame: Rect) -> Result<(), String> {
        Ok(())
    }

    fn extension_version(&self) -> Result<(u32, u32), String> {
        Err("This desktop has no Nimble extension.".into())
    }

    fn place_bar(
        &self,
        _title: &str,
        _frame: Rect,
        _strip: Option<Rect>,
        _keyboard: bool,
    ) -> Result<(), String> {
        Err("This desktop places the Workspace bar another way.".into())
    }

    fn release_bar(&self, _title: &str) -> Result<(), String> {
        Ok(())
    }

    fn session_started(&self) -> u64 {
        0
    }

    fn process_start(&self, pid: i32) -> Option<u64> {
        model::process_start(pid)
    }

    fn want(&self) {}

    fn leave(&self) {}

    fn follow(&self, _listener: &dyn Fn(Event)) -> Result<(), String> {
        Err("This desktop reports its changes another way.".into())
    }

    fn reports_moves(&self) -> bool {
        true
    }
}

pub(crate) fn choose(variable: impl Fn(&str) -> Option<String>) -> Option<Session> {
    let set = |name: &str| variable(name).is_some_and(|value| !value.is_empty());
    let wayland = variable("XDG_SESSION_TYPE").is_some_and(|kind| kind == "wayland")
        || set("WAYLAND_DISPLAY")
        || set("WAYLAND_SOCKET");
    if !wayland {
        return None;
    }
    let desktops = variable("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let named = desktops.split(':').find_map(|desktop| {
        Some(match desktop.to_ascii_lowercase().as_str() {
            "gnome" => Session::Gnome,
            "sway" => Session::Sway,
            "kde" => Session::Kde,
            "hyprland" => Session::Hyprland,
            _ => return None,
        })
    });
    named.or_else(|| {
        if set("HYPRLAND_INSTANCE_SIGNATURE") {
            Some(Session::Hyprland)
        } else if set("SWAYSOCK") {
            Some(Session::Sway)
        } else if set("KDE_SESSION_VERSION") {
            Some(Session::Kde)
        } else {
            None
        }
    })
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Support {
    pub code: &'static str,
    pub name: &'static str,
    pub ready: bool,
    pub reason: Option<String>,
}

#[cfg(not(target_os = "linux"))]
pub(crate) const fn ready() -> bool {
    false
}

#[cfg(not(target_os = "linux"))]
pub(crate) const fn stop() {}

#[cfg(not(target_os = "linux"))]
pub(crate) const fn support() -> Option<Support> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chosen(variables: &[(&str, &str)]) -> Option<Session> {
        choose(|name| {
            variables
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        })
    }

    #[test]
    fn the_desktop_name_picks_the_compositor() {
        let on = |desktop| {
            chosen(&[
                ("XDG_SESSION_TYPE", "wayland"),
                ("XDG_CURRENT_DESKTOP", desktop),
            ])
        };
        assert_eq!(on("ubuntu:GNOME"), Some(Session::Gnome));
        assert_eq!(on("sway"), Some(Session::Sway));
        assert_eq!(on("KDE"), Some(Session::Kde));
        assert_eq!(on("Hyprland"), Some(Session::Hyprland));
        assert_eq!(on("niri"), None);
    }

    #[test]
    fn a_session_without_a_desktop_name_is_known_by_its_socket() {
        let wayland = ("WAYLAND_DISPLAY", "wayland-1");
        assert_eq!(
            chosen(&[wayland, ("SWAYSOCK", "/run/sway.sock")]),
            Some(Session::Sway)
        );
        assert_eq!(
            chosen(&[wayland, ("HYPRLAND_INSTANCE_SIGNATURE", "abc")]),
            Some(Session::Hyprland)
        );
        assert_eq!(
            chosen(&[wayland, ("KDE_SESSION_VERSION", "6")]),
            Some(Session::Kde)
        );
        assert_eq!(chosen(&[wayland, ("SWAYSOCK", "")]), None);
        assert_eq!(chosen(&[wayland]), None);
    }

    #[test]
    fn x11_never_gets_a_wayland_backend() {
        assert_eq!(
            chosen(&[
                ("XDG_SESSION_TYPE", "x11"),
                ("XDG_CURRENT_DESKTOP", "KDE"),
                ("SWAYSOCK", "/run/old.sock"),
            ]),
            None
        );
    }
}
