mod kernel;
mod manager;

use std::{env, time::Duration};

use super::{
    super::{
        opt_in::Changed,
        system::{find_binary, path_dirs},
    },
    Connection,
    speed::Counters,
};
use crate::runtime::executor::{Launcher, SystemLauncher};

pub(super) const IDLE_EVERY: Option<Duration> = None;
pub(super) const READS_ON_TICK: bool = false;

pub(super) struct Native {
    manager: Option<manager::Manager>,
    _kernel: Option<kernel::Watch>,
    interface: Option<String>,
}

struct Found {
    interface: String,
    connection: Connection,
}

impl Native {
    pub fn start(changed: Changed) -> Self {
        Self {
            manager: manager::Manager::start(changed.clone()),
            _kernel: kernel::Watch::start(changed),
            interface: None,
        }
    }

    pub fn connection(&mut self) -> Option<Connection> {
        let found = self
            .manager
            .as_ref()
            .and_then(manager::Manager::connection)
            .or_else(kernel::connection);
        let Some(found) = found else {
            self.interface = None;
            return Some(Connection::offline());
        };
        self.interface = Some(found.interface);
        Some(found.connection)
    }

    pub fn wifi_on(&mut self) -> Option<bool> {
        self.manager.as_ref()?.wifi_on()
    }

    pub fn counters(&mut self) -> Option<Counters> {
        kernel::counters(self.interface.as_deref()?)
    }
}

pub(super) use manager::set_wifi_on;

const GNOME: [&str; 2] = ["gnome-control-center", "network"];
const GNOME_WIFI: [&str; 2] = ["gnome-control-center", "wifi"];
const KDE: [&str; 2] = ["systemsettings", "kcm_networkmanagement"];
const KDE_5: [&str; 2] = ["systemsettings5", "kcm_networkmanagement"];
const CINNAMON: [&str; 2] = ["cinnamon-settings", "network"];

fn settings_apps(desktop: &str, wifi: bool) -> Vec<&'static [&'static str]> {
    let gnome: &[&str] = if wifi { &GNOME_WIFI } else { &GNOME };
    let editor: &[&str] = &["nm-connection-editor"];
    let desktop = desktop.to_ascii_lowercase();
    if desktop.contains("kde") {
        vec![&KDE, &KDE_5, editor, gnome]
    } else if desktop.contains("cinnamon") {
        vec![&CINNAMON, editor, gnome]
    } else if desktop.contains("gnome") || desktop.contains("unity") {
        vec![gnome, editor]
    } else {
        vec![editor, gnome, &KDE, &KDE_5]
    }
}

pub(super) fn open_settings(wifi: bool) -> Result<(), String> {
    let desktop = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let dirs = path_dirs();
    settings_apps(&desktop, wifi)
        .into_iter()
        .find_map(|command| {
            let program = find_binary(command[0], &dirs)?;
            let args: Vec<String> = command[1..].iter().map(|arg| (*arg).to_owned()).collect();
            Some(SystemLauncher.spawn_detached(&program.to_string_lossy(), &args))
        })
        .unwrap_or_else(|| Err("No network settings app is installed.".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_the_desktop_s_own_network_settings_first() {
        let first = |desktop, wifi| settings_apps(desktop, wifi)[0].join(" ");
        assert_eq!(first("ubuntu:GNOME", true), "gnome-control-center wifi");
        assert_eq!(first("GNOME", false), "gnome-control-center network");
        assert_eq!(first("KDE", true), "systemsettings kcm_networkmanagement");
        assert_eq!(first("X-Cinnamon", true), "cinnamon-settings network");
        assert_eq!(first("sway", true), "nm-connection-editor");
    }
}
