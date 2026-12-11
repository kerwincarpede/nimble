//! Nimble's GNOME Shell extension and the Wayland backend that talks to it.
//!
//! GNOME gives apps no layer-shell and no window control on Wayland, so the
//! bundled extension in `src-tauri/gnome/` serves windows and displays over the
//! session bus and carries out Nimble's requests. Layout and Workspace logic
//! stay here; this module only decides when the extension can be used and
//! turns its replies into the tiling engine's types.

#[cfg(target_os = "linux")]
pub(crate) mod client;
#[cfg(target_os = "linux")]
pub(crate) mod desktop;
#[cfg(all(target_os = "linux", test))]
pub(crate) mod fake;
#[cfg(any(target_os = "linux", test))]
pub mod install;

use serde::{Deserialize, Serialize};

use crate::runtime::action::AppId;
use crate::tiling::{Observed, Rect, Screen, WindowId};

/// The extension's UUID and the folder name it installs into.
pub const UUID: &str = "nimble@kerwincarpede.github.io";
/// The session bus name Nimble owns. The extension answers only its owner.
pub const OWNER: &str = "io.github.kerwincarpede.Nimble";
/// GNOME Shell's own bus name, which carries the extension's object.
pub const SHELL: &str = "org.gnome.Shell";
pub const PATH: &str = "/io/github/kerwincarpede/Nimble/Shell";
pub const INTERFACE: &str = "io.github.kerwincarpede.Nimble.Shell1";
/// The D-Bus protocol this Nimble speaks. Keep in step with `PROTOCOL` in
/// `extension.js`.
pub const PROTOCOL: u32 = 1;
/// The two newest GNOME versions, the ones the extension is tested on.
pub const SUPPORTED_SHELLS: [u32; 2] = [50, 51];

/// Reads the major version from `gnome-shell --version`, such as
/// `GNOME Shell 50.1`.
pub fn shell_major(output: &str) -> Option<u32> {
    output
        .split_whitespace()
        .find(|word| word.chars().next().is_some_and(|c| c.is_ascii_digit()))?
        .split('.')
        .next()?
        .parse()
        .ok()
}

pub fn shell_supported(major: u32) -> bool {
    SUPPORTED_SHELLS.contains(&major)
}

/// A GNOME Wayland session, the only place the extension is needed.
pub fn gnome_wayland(
    current_desktop: Option<&str>,
    session_type: Option<&str>,
    wayland_display: Option<&str>,
) -> bool {
    let gnome = current_desktop.is_some_and(|desktops| {
        desktops
            .split(':')
            .any(|desktop| desktop.eq_ignore_ascii_case("GNOME"))
    });
    let wayland = session_type.is_some_and(|kind| kind.eq_ignore_ascii_case("wayland"))
        || wayland_display.is_some_and(|display| !display.is_empty());
    gnome && wayland
}

/// Nimble's GNOME extension is running and speaks this protocol. Cached
/// briefly, since Bench, Leader and highlight code ask often.
#[cfg(target_os = "linux")]
pub fn ready() -> bool {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    static CACHE: Mutex<Option<(bool, Instant)>> = Mutex::new(None);
    if !in_gnome_wayland() {
        return false;
    }
    let mut cache = CACHE.lock().unwrap_or_else(|p| p.into_inner());
    if let Some((ready, checked)) = *cache
        && checked.elapsed() < Duration::from_secs(5)
    {
        return ready;
    }
    let ready = speaks_protocol(
        || client::Shell::shared().and_then(|shell| shell.protocol()),
        || std::thread::sleep(Duration::from_millis(50)),
    );
    *cache = Some((ready, Instant::now()));
    ready
}

/// The extension answers with this protocol. Right after Nimble takes its
/// bus name, the extension may not have seen the new owner yet and refuses
/// the call, so a refusal is asked again for a moment rather than read as
/// "not running" — which turned the first highlight of a session into
/// Nimble's full-screen Wayland overlay.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn speaks_protocol(
    mut protocol: impl FnMut() -> Result<u32, String>,
    mut pause: impl FnMut(),
) -> bool {
    for _ in 0..20 {
        match protocol() {
            Ok(answer) => return answer == PROTOCOL,
            Err(error) if error.contains(".Error.Denied") => pause(),
            Err(_) => return false,
        }
    }
    false
}

#[cfg(target_os = "linux")]
pub fn in_gnome_wayland() -> bool {
    let var = |name| std::env::var(name).ok();
    gnome_wayland(
        var("XDG_CURRENT_DESKTOP").as_deref(),
        var("XDG_SESSION_TYPE").as_deref(),
        var("WAYLAND_DISPLAY").as_deref(),
    )
}

/// What Nimble does with each change the extension reports:
/// (redraw the highlight, wake the window manager).
#[cfg(target_os = "linux")]
pub fn reaction(event: client::Event) -> (bool, bool) {
    use client::Event;
    match event {
        Event::FocusChanged(_) => (true, false),
        Event::WindowsChanged => (true, true),
        // The manager leaves windows alone while the screen is locked. Its next
        // pass after an unlock puts back anything that moved meanwhile.
        Event::DisplaysChanged | Event::Unlocked => (true, true),
    }
}

/// Follows the extension's signals on GNOME Wayland.
#[cfg(target_os = "linux")]
pub fn start() {
    if !in_gnome_wayland() {
        return;
    }
    std::thread::spawn(|| {
        let Ok(shell) = client::Shell::shared() else {
            return;
        };
        let listening = shell.listen(|event| {
            let (highlight, manager) = reaction(event);
            if highlight {
                crate::highlight::gnome_changed();
            }
            if manager {
                crate::manager::window_settled();
            }
        });
        if let Err(error) = listening {
            eprintln!("{error}");
        }
    });
}

/// Places one of Nimble's own windows through the extension, since GNOME
/// ignores where a Wayland app asks to put its windows. `frame` is in logical
/// pixels. A window that is not mapped yet is retried briefly.
#[cfg(target_os = "linux")]
pub fn place_window<R: tauri::Runtime>(
    window: &tauri::WebviewWindow<R>,
    frame: Rect,
    reserve: bool,
    focusable: bool,
) {
    if !in_gnome_wayland() {
        return;
    }
    let Ok(title) = window.title() else {
        return;
    };
    std::thread::spawn(move || {
        let Ok(shell) = client::Shell::shared() else {
            return;
        };
        for _ in 0..20 {
            if shell
                .place_surface(&title, frame, reserve, focusable)
                .is_ok()
            {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    });
}

/// Gives back what [`place_window`] changed: above, sticky and any reserved
/// space.
#[cfg(target_os = "linux")]
pub fn release_window(title: String) {
    if !in_gnome_wayland() {
        return;
    }
    std::thread::spawn(move || {
        if let Ok(shell) = client::Shell::shared() {
            let _ = shell.release_surface(&title);
        }
    });
}

/// What Settings shows about the extension.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum ExtensionState {
    /// Not a GNOME Wayland session: nothing to set up.
    NotNeeded,
    /// GNOME is too old or too new. Nimble works as it does without the
    /// extension.
    #[serde(rename_all = "camelCase")]
    Unsupported {
        shell: Option<u32>,
        supported: Vec<u32>,
    },
    NotInstalled,
    /// Installed but an older copy than this Nimble bundles.
    #[serde(rename_all = "camelCase")]
    UpdateAvailable {
        installed: u32,
        bundled: u32,
    },
    /// Installed or updated; GNOME loads it only after signing in again.
    SignInNeeded,
    /// Installed and turned off in GNOME's Extensions app.
    Off,
    Ready,
}

/// Everything [`state`] needs, read from the session and the disk.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Observation {
    pub gnome_wayland: bool,
    pub shell: Option<u32>,
    /// The `version` in the installed copy's `metadata.json`.
    pub installed: Option<u32>,
    pub enabled: bool,
    /// The protocol and `metadata.json` version the running extension
    /// answered with, if it answered.
    pub running: Option<(u32, u32)>,
}

#[cfg(any(target_os = "linux", test))]
pub fn bundled_version() -> u32 {
    install::metadata_version(install::METADATA).unwrap_or(0)
}

pub fn state(seen: &Observation, bundled: u32) -> ExtensionState {
    if !seen.gnome_wayland {
        return ExtensionState::NotNeeded;
    }
    if !seen.shell.is_some_and(shell_supported) {
        return ExtensionState::Unsupported {
            shell: seen.shell,
            supported: SUPPORTED_SHELLS.to_vec(),
        };
    }
    let Some(installed) = seen.installed else {
        return ExtensionState::NotInstalled;
    };
    if installed < bundled {
        return ExtensionState::UpdateAvailable { installed, bundled };
    }
    if !seen.enabled {
        return ExtensionState::Off;
    }
    match seen.running {
        Some((PROTOCOL, version)) if version == installed => ExtensionState::Ready,
        // Not loaded yet, or GNOME still runs the copy from before an update.
        _ => ExtensionState::SignInNeeded,
    }
}

/// Reads the session and the disk, then says what Settings should show.
#[cfg(target_os = "linux")]
pub fn current_state() -> ExtensionState {
    let gnome_wayland = in_gnome_wayland();
    if !gnome_wayland {
        return ExtensionState::NotNeeded;
    }
    let seen = Observation {
        gnome_wayland,
        shell: install::shell(),
        installed: install::dir()
            .as_deref()
            .and_then(install::installed_version),
        enabled: install::enabled(),
        running: client::Shell::shared()
            .ok()
            .and_then(|shell| shell.version().ok()),
    };
    state(&seen, bundled_version())
}

#[cfg(not(target_os = "linux"))]
pub fn current_state() -> ExtensionState {
    ExtensionState::NotNeeded
}

/// Runs blocking session-bus and file work off the async runtime's workers.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| format!("Could not check Nimble's GNOME extension. {error}"))
}

/// Settings: the extension's state.
#[tauri::command]
pub async fn gnome_extension() -> Result<ExtensionState, String> {
    blocking(current_state).await
}

/// Settings: installs or updates the extension for the current user and
/// turns it on. GNOME loads it at the next sign-in.
#[tauri::command]
pub async fn gnome_extension_install() -> Result<ExtensionState, String> {
    blocking(install_now).await?
}

/// Settings: puts every window back, turns the extension off and deletes it.
#[tauri::command]
pub async fn gnome_extension_remove() -> Result<ExtensionState, String> {
    blocking(remove_now).await?
}

#[cfg(target_os = "linux")]
fn install_now() -> Result<ExtensionState, String> {
    if let ExtensionState::Unsupported { .. } | ExtensionState::NotNeeded = current_state() {
        return Err("Nimble's GNOME extension needs GNOME 50 or 51 on Wayland.".into());
    }
    let dir = install::dir().ok_or("Could not find your home folder.")?;
    install::write(&dir)
        .map_err(|error| format!("Could not install Nimble's GNOME extension. {error}"))?;
    install::set_enabled(true)?;
    Ok(current_state())
}

#[cfg(target_os = "linux")]
fn remove_now() -> Result<ExtensionState, String> {
    if let Ok(shell) = client::Shell::shared() {
        let _ = shell.restore();
    }
    let _ = install::set_enabled(false);
    let dir = install::dir().ok_or("Could not find your home folder.")?;
    install::remove(&dir)
        .map_err(|error| format!("Could not remove Nimble's GNOME extension. {error}"))?;
    Ok(current_state())
}

#[cfg(not(target_os = "linux"))]
fn install_now() -> Result<ExtensionState, String> {
    Err("Nimble's GNOME extension is only for Linux.".into())
}

#[cfg(not(target_os = "linux"))]
fn remove_now() -> Result<ExtensionState, String> {
    Err("Nimble's GNOME extension is only for Linux.".into())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Frame {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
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

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Display {
    pub id: String,
    pub name: String,
    pub index: usize,
    pub frame: Frame,
    pub work_area: Frame,
    pub scale: f64,
    pub primary: bool,
}

impl Display {
    pub fn screen(&self) -> Screen {
        Screen {
            id: self.id.clone(),
            name: self.name.clone(),
            work_area: self.work_area.into(),
            primary: self.primary,
            built_in: false,
            app_kit_screen_index: None,
            dpi: None,
            bounds: Some(self.frame.into()),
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
    pub nimble: bool,
    /// On the GNOME workspace the user is on. Older replies leave it out.
    pub current_workspace: Option<bool>,
    /// Mutter has shown the window and placed it. Older replies leave it out.
    pub shown: Option<bool>,
    /// Nimble minimised it for another Workspace and has not shown it since,
    /// even if the app unminimised it itself.
    pub hidden_by_nimble: bool,
}

impl Window {
    /// Windows Nimble may tile: ordinary top-level windows of other apps.
    /// Nimble Workspaces sit within the current GNOME workspace; windows on
    /// other GNOME workspaces are left alone but stay known.
    pub fn on_current_workspace(&self) -> bool {
        self.current_workspace.unwrap_or(true)
    }

    /// A new window is moved only once Mutter has shown it: Mutter places it
    /// as it first shows, undoing any earlier move.
    pub fn shown(&self) -> bool {
        self.shown.unwrap_or(true)
    }

    pub fn manageable(&self) -> bool {
        self.normal && !self.transient && !self.nimble && !self.fullscreen
    }

    /// The desktop file id GNOME knows the app by, matched against Bench
    /// apps and rules.
    pub fn desktop_id(&self) -> Option<String> {
        let id = if self.app_id.is_empty() {
            &self.wm_class
        } else {
            &self.app_id
        };
        // Desktop entry ids are kept without `.desktop`, as on X11.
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
            app_name: self.app_name(),
            frame: self.frame.into(),
        }
    }
}

pub fn parse_windows(json: &str) -> Result<Vec<Window>, String> {
    serde_json::from_str(json)
        .map_err(|error| format!("GNOME sent an unreadable window list. {error}"))
}

pub fn parse_displays(json: &str) -> Result<Vec<Display>, String> {
    serde_json::from_str(json)
        .map_err(|error| format!("GNOME sent an unreadable display list. {error}"))
}

/// The process start time, field 22 of `/proc/<pid>/stat`, which tells a
/// recovered window from a new one that reused its process id.
pub fn stat_start(stat: &str) -> Option<u64> {
    let after_name = &stat[stat.rfind(')')? + 1..];
    after_name.split_whitespace().nth(19)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen() -> Observation {
        Observation {
            gnome_wayland: true,
            shell: Some(50),
            installed: Some(1),
            enabled: true,
            running: Some((PROTOCOL, 1)),
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn an_unlock_or_window_change_wakes_the_manager() {
        use client::Event;
        assert_eq!(reaction(Event::Unlocked), (true, true));
        assert_eq!(reaction(Event::WindowsChanged), (true, true));
        assert_eq!(reaction(Event::DisplaysChanged), (true, true));
        assert_eq!(reaction(Event::FocusChanged(3)), (true, false));
    }

    #[test]
    fn a_refusal_while_the_extension_learns_the_new_owner_is_asked_again() {
        let mut answers = vec![
            Ok(PROTOCOL),
            Err("io.github.kerwincarpede.Nimble.Shell1.Error.Denied: Only…".into()),
        ];
        let mut pauses = 0;
        assert!(speaks_protocol(|| answers.pop().unwrap(), || pauses += 1));
        assert_eq!(pauses, 1);
        // Any other failure, or a different protocol, is a plain no.
        assert!(!speaks_protocol(|| Err("no reply".into()), || {}));
        assert!(!speaks_protocol(|| Ok(PROTOCOL + 1), || {}));
        // Refused for good: gives up after a moment.
        let mut asked = 0;
        assert!(!speaks_protocol(
            || {
                asked += 1;
                Err("x.Error.Denied".into())
            },
            || {}
        ));
        assert_eq!(asked, 20);
    }

    #[test]
    fn reads_the_shell_major_version() {
        assert_eq!(shell_major("GNOME Shell 50.1\n"), Some(50));
        assert_eq!(shell_major("GNOME Shell 51.beta"), Some(51));
        assert_eq!(shell_major("GNOME Shell"), None);
        assert!(shell_supported(50) && shell_supported(51));
        assert!(!shell_supported(46) && !shell_supported(49));
    }

    #[test]
    fn only_gnome_on_wayland_needs_the_extension() {
        assert!(gnome_wayland(Some("ubuntu:GNOME"), Some("wayland"), None));
        assert!(gnome_wayland(Some("GNOME"), None, Some("wayland-0")));
        assert!(!gnome_wayland(Some("GNOME"), Some("x11"), None));
        assert!(!gnome_wayland(
            Some("KDE"),
            Some("wayland"),
            Some("wayland-0")
        ));
        assert!(!gnome_wayland(None, Some("wayland"), None));
    }

    #[test]
    fn settings_state_follows_the_session_and_the_installed_copy() {
        assert_eq!(state(&seen(), 1), ExtensionState::Ready);
        assert_eq!(
            state(
                &Observation {
                    gnome_wayland: false,
                    ..seen()
                },
                1
            ),
            ExtensionState::NotNeeded
        );
        assert_eq!(
            state(
                &Observation {
                    shell: Some(46),
                    ..seen()
                },
                1
            ),
            ExtensionState::Unsupported {
                shell: Some(46),
                supported: vec![50, 51]
            }
        );
        assert_eq!(
            state(
                &Observation {
                    installed: None,
                    ..seen()
                },
                1
            ),
            ExtensionState::NotInstalled
        );
        assert_eq!(
            state(&seen(), 2),
            ExtensionState::UpdateAvailable {
                installed: 1,
                bundled: 2
            }
        );
        assert_eq!(
            state(
                &Observation {
                    enabled: false,
                    ..seen()
                },
                1
            ),
            ExtensionState::Off
        );
        assert_eq!(
            state(
                &Observation {
                    running: None,
                    ..seen()
                },
                1
            ),
            ExtensionState::SignInNeeded
        );
        assert_eq!(
            state(
                &Observation {
                    running: Some((PROTOCOL + 1, 1)),
                    ..seen()
                },
                1
            ),
            ExtensionState::SignInNeeded
        );
        // Updated on disk but GNOME still runs the old copy until sign-in.
        assert_eq!(
            state(
                &Observation {
                    installed: Some(2),
                    running: Some((PROTOCOL, 1)),
                    ..seen()
                },
                2
            ),
            ExtensionState::SignInNeeded
        );
    }

    #[test]
    fn the_bundled_extension_speaks_this_protocol_on_supported_shells() {
        let script = include_str!("../../gnome/nimble@kerwincarpede.github.io/extension.js");
        assert!(script.contains(&format!("const PROTOCOL = {PROTOCOL};")));
        assert!(script.contains(&format!("const OWNER = '{OWNER}';")));
        assert!(script.contains(&format!("const PATH = '{PATH}';")));
        assert!(script.contains(&format!("const IFACE = '{INTERFACE}';")));
        let metadata: serde_json::Value = serde_json::from_str(install::METADATA).unwrap();
        assert_eq!(metadata["uuid"], UUID);
        let shells: Vec<u32> = metadata["shell-version"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().parse().unwrap())
            .collect();
        assert_eq!(shells, SUPPORTED_SHELLS);
        // Kept on at the lock screen so a lock never scatters hidden windows.
        assert!(
            metadata["session-modes"]
                .as_array()
                .unwrap()
                .iter()
                .any(|mode| mode == "unlock-dialog")
        );
        assert!(bundled_version() >= 1);
    }

    #[test]
    fn windows_and_displays_become_engine_types() {
        let windows = parse_windows(
            r#"[{"id":12,"pid":40,"title":"Notes","wmClass":"gedit","appId":"org.gnome.TextEditor",
                "frame":{"x":1,"y":2,"width":300,"height":200},"normal":true},
               {"id":13,"wmClass":"nimble","normal":true,"nimble":true},
               {"id":14,"wmClass":"dialog","normal":true,"transient":true},
               {"id":15,"wmClass":"calc","normal":true,"shown":false,"hiddenByNimble":true}]"#,
        )
        .unwrap();
        // Older extensions leave out `shown` and `hiddenByNimble`.
        assert!(windows[0].shown() && !windows[0].hidden_by_nimble);
        assert!(!windows[3].shown() && windows[3].hidden_by_nimble);
        let windows = &windows[..3];
        let manageable: Vec<_> = windows.iter().filter(|w| w.manageable()).collect();
        assert_eq!(manageable.len(), 1);
        let observed = manageable[0].observed();
        assert_eq!(observed.id, 12);
        assert_eq!(observed.app_name, "gedit");
        assert_eq!(
            observed.app_ids,
            vec![AppId::DesktopId {
                id: "org.gnome.TextEditor".into()
            }]
        );
        assert_eq!(
            observed.frame,
            Rect {
                x: 1,
                y: 2,
                width: 300,
                height: 200
            }
        );

        let displays = parse_displays(
            r#"[{"id":"monitor-0","name":"Display 1","index":0,
                "frame":{"x":0,"y":0,"width":1920,"height":1080},
                "workArea":{"x":0,"y":32,"width":1920,"height":1048},"scale":1,"primary":true}]"#,
        )
        .unwrap();
        let screen = displays[0].screen();
        assert_eq!(screen.id, "monitor-0");
        assert!(screen.primary);
        assert_eq!(screen.work_area.y, 32);
        assert_eq!(screen.bounds.map(|whole| whole.height), Some(1080));
        assert!(parse_windows("nope").is_err());
        assert!(parse_displays("{}").is_err());
    }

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
    fn reads_the_process_start_time() {
        let stat = "42 (my (odd) app) S 1 1 1 0 -1 4194304 0 0 0 0 5 6 0 0 20 0 1 0 9001 100 200 0";
        assert_eq!(stat_start(stat), Some(9001));
        assert_eq!(stat_start("garbage"), None);
    }
}
