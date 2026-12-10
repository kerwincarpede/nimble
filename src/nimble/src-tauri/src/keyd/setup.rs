//! Turning the helper's service on and off. Nimble runs `nimble-keyd on` or
//! `nimble-keyd off` through `pkexec`, so the system asks for an administrator
//! password with the message in the packaged polkit policy.

use std::path::Path;
use std::process::Command;

use serde::Serialize;

use super::protocol::{HELPER, SOCKET, UNIT};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum HelperState {
    Unavailable { reason: String },
    Off,
    On,
}

pub fn state_from(installed: bool, systemd: bool, listening: bool) -> HelperState {
    if !systemd {
        HelperState::Unavailable {
            reason: "The keyboard helper needs systemd, which this system doesn't use.".into(),
        }
    } else if !installed {
        HelperState::Unavailable {
            reason: "The keyboard helper comes with Nimble's deb and rpm packages. See the docs to add it to the AppImage.".into(),
        }
    } else if listening {
        HelperState::On
    } else {
        HelperState::Off
    }
}

pub fn state() -> HelperState {
    state_from(
        Path::new(HELPER).exists(),
        Path::new("/run/systemd/system").is_dir(),
        Path::new(SOCKET).exists(),
    )
}

/// The `systemctl` arguments for each setup command the helper accepts.
pub fn systemctl_args(command: &str) -> Option<[&'static str; 3]> {
    match command {
        "on" => Some(["enable", "--now", UNIT]),
        "off" => Some(["disable", "--now", UNIT]),
        _ => None,
    }
}

/// Runs in the helper as root, after polkit approved it.
pub fn run(command: &str) -> Result<(), String> {
    let args = systemctl_args(command).ok_or_else(|| format!("Unknown command {command}."))?;
    let status = Command::new("systemctl")
        .args(args)
        .status()
        .map_err(|error| error.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("systemctl {} failed.", args.join(" ")))
    }
}

/// Asks the system to turn the helper on or off. Blocks until the prompt
/// closes.
pub fn request(on: bool) -> Result<(), String> {
    let output = Command::new("pkexec")
        .arg(HELPER)
        .arg(if on { "on" } else { "off" })
        .output()
        .map_err(|error| format!("Could not ask for permission. {error}"))?;
    match output.status.code() {
        Some(0) => Ok(()),
        // pkexec reports a dismissed or refused prompt with 126 or 127.
        Some(126 | 127) => Err("The system didn't allow the change.".into()),
        _ => Err(String::from_utf8_lossy(&output.stderr).trim().to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_state_explains_why_the_helper_cannot_run() {
        assert!(matches!(
            state_from(true, false, false),
            HelperState::Unavailable { reason } if reason.contains("systemd")
        ));
        assert!(matches!(
            state_from(false, true, false),
            HelperState::Unavailable { reason } if reason.contains("AppImage")
        ));
        assert_eq!(state_from(true, true, false), HelperState::Off);
        assert_eq!(state_from(true, true, true), HelperState::On);
    }

    #[test]
    fn only_on_and_off_reach_systemctl() {
        assert_eq!(
            systemctl_args("on"),
            Some(["enable", "--now", "nimble-keyd.service"])
        );
        assert_eq!(
            systemctl_args("off"),
            Some(["disable", "--now", "nimble-keyd.service"])
        );
        assert_eq!(systemctl_args("mask"), None);
        assert!(run("start").is_err());
    }
}
