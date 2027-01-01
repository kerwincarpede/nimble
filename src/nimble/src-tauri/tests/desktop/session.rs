use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdout, Command, Output, Stdio},
    sync::{
        Mutex, MutexGuard,
        mpsc::{self, Receiver, RecvTimeoutError},
    },
    time::{Duration, Instant},
};

#[cfg(any(target_os = "linux", target_os = "windows"))]
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
};

use nimble_lib::test_build;
use serde_json::{Value, json};

use crate::system::System;

pub const WAIT: Duration = Duration::from_secs(8);
const CLOSE_WAIT: Duration = Duration::from_secs(20);
const REMOVE_WAIT: Duration = Duration::from_secs(20);
#[cfg(any(target_os = "linux", target_os = "windows"))]
const BENCH_WAIT: Duration = Duration::from_secs(30);
#[cfg(target_os = "windows")]
const STEP_WAIT: Duration = Duration::from_secs(20);
#[cfg(target_os = "linux")]
const STEP_WAIT: Duration = Duration::from_secs(40);
#[cfg(target_os = "macos")]
const STEP_WAIT: Duration = Duration::from_secs(70);
const STAYS_REMOVED: Duration = Duration::from_millis(500);
const STALE_ATTEMPTS: usize = 5;
const STALE_RUN: &str = "The configuration changed. Reload the Benches before running one.";
const STALE_SAVE: &str = "The configuration changed outside Nimble. Reload it before saving.";
const REFUSED: &str = "Nimble answered: ";
#[cfg(target_os = "linux")]
const TEST_APP: &str = "nimble-test-windows";
#[cfg(target_os = "macos")]
pub const TEST_BUNDLE_A: &str = "com.kerwincarpede.nimble.test-windows";
#[cfg(target_os = "macos")]
pub const TEST_BUNDLE_B: &str = "com.kerwincarpede.nimble.test-windows-b";

pub const LEADER_KEY: &str = "F9";
pub const LOGIN_ARG: &str = "--nimble-login-item";
#[cfg(any(target_os = "linux", target_os = "windows"))]
pub const HELD_CUT_KEY: &str = "F8";
#[cfg(any(target_os = "linux", target_os = "windows"))]
pub const BENCH: &str = "desktop-tests";
#[cfg(any(target_os = "linux", target_os = "windows"))]
const DISABLED_BENCH: &str = "disabled-bench";
#[cfg(any(target_os = "linux", target_os = "windows"))]
pub const OPENED_FOLDER: &str = "nimble-desktop-folder";
pub const HIGHLIGHT_WIDTH: i32 = 8;
#[cfg(any(target_os = "linux", target_os = "windows"))]
pub const OTHER_WINDOW: &str = "Other window 1";
#[cfg(target_os = "linux")]
pub const TEAMS_WINDOW: &str = "Chat | Microsoft Teams 1";
#[cfg(any(target_os = "linux", target_os = "windows"))]
pub const LAUNCHED_WINDOW: &str = "Launched window 1";

static OPEN: Mutex<Vec<(&str, Child)>> = Mutex::new(Vec::new());
static HOMES: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Frame {
    pub fn near(self, other: Self, tolerance: u32) -> bool {
        self.x.abs_diff(other.x) <= tolerance
            && self.y.abs_diff(other.y) <= tolerance
            && self.width.abs_diff(other.width) <= tolerance
            && self.height.abs_diff(other.height) <= tolerance
    }
}

pub struct Image {
    pub width: u32,
    pub height: u32,
    pub scale: u32,
    pub rgb: Vec<u8>,
}

impl Image {
    pub fn pixel(&self, x: i32, y: i32) -> Option<[u8; 3]> {
        let scale = self.scale.max(1);
        let x = u32::try_from(x).ok()?.checked_mul(scale)?;
        let y = u32::try_from(y).ok()?.checked_mul(scale)?;
        if x >= self.width || y >= self.height {
            return None;
        }
        let start = (y as usize * self.width as usize + x as usize) * 3;
        self.rgb.get(start..start + 3)?.try_into().ok()
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn wait_until(what: &str, check: impl FnMut() -> Result<bool, String>) -> Result<(), String> {
    wait_within(WAIT, what, check)
}

pub fn wait_within(
    limit: Duration,
    what: &str,
    mut check: impl FnMut() -> Result<bool, String>,
) -> Result<(), String> {
    let deadline = Instant::now() + limit;
    loop {
        let last = check();
        if last == Ok(true) {
            return Ok(());
        }
        if Instant::now() >= deadline {
            let detail = last.err().map(|error| format!(" {error}"));
            return Err(format!(
                "Timed out waiting until {what}.{}",
                detail.unwrap_or_default()
            ));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Reads frames until they match for half a second in a row, so a layout is
/// measured once it has settled, not while Nimble is still placing windows.
pub fn settled<T: Clone + PartialEq>(
    what: &str,
    mut read: impl FnMut() -> Result<Option<T>, String>,
) -> Result<T, String> {
    const STEADY: Duration = Duration::from_millis(500);
    let mut last: Option<(T, Instant)> = None;
    let mut result = None;
    wait_until(what, || {
        let now = match read() {
            Ok(Some(now)) => now,
            unsettled => {
                last = None;
                return unsettled.map(|_| false);
            }
        };
        match &last {
            Some((before, since)) if *before == now => {
                if since.elapsed() >= STEADY {
                    result = Some(now);
                    return Ok(true);
                }
            }
            _ => last = Some((now, Instant::now())),
        }
        Ok(false)
    })?;
    result.ok_or_else(|| format!("No settled frames for {what}."))
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
pub fn opened_folder() -> PathBuf {
    std::env::temp_dir().join(OPENED_FOLDER)
}

fn test_app_path() -> PathBuf {
    Path::new(env!("CARGO_BIN_EXE_nimble"))
        .with_file_name("examples")
        .join(format!("test-windows{}", std::env::consts::EXE_SUFFIX))
}

#[cfg(target_os = "windows")]
fn test_app_id() -> Value {
    json!({ "kind": "exe", "path": test_app_path() })
}

#[cfg(target_os = "linux")]
fn test_app_id() -> Value {
    json!({ "kind": "desktopId", "id": TEST_APP })
}

#[cfg(target_os = "macos")]
fn build_macos_bundle(home: &Path, name: &str, bundle_id: &str) -> Result<PathBuf, String> {
    let app_dir = home.join("Apps").join(format!("{name}.app"));
    let macos_dir = app_dir.join("Contents").join("MacOS");
    fs::create_dir_all(&macos_dir).map_err(|error| error.to_string())?;
    let plist = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n<key>CFBundleExecutable</key><string>test-windows</string>\n<key>CFBundleIdentifier</key><string>{bundle_id}</string>\n<key>CFBundleName</key><string>{name}</string>\n<key>CFBundlePackageType</key><string>APPL</string>\n<key>CFBundleShortVersionString</key><string>1.0</string>\n<key>CFBundleVersion</key><string>1</string>\n<key>NSHighResolutionCapable</key><true/>\n</dict></plist>\n"
    );
    fs::write(app_dir.join("Contents").join("Info.plist"), plist)
        .map_err(|error| error.to_string())?;
    let binary = macos_dir.join("test-windows");
    if !binary.exists() {
        fs::copy(test_app_path(), &binary).map_err(|error| error.to_string())?;
    }
    let registered = Command::new("/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister")
        .arg("-f")
        .arg(&app_dir)
        .status()
        .map_err(|error| format!("Could not run lsregister. {error}"))?;
    if !registered.success() {
        return Err(format!("lsregister exited with {registered}."));
    }
    Ok(binary)
}

#[cfg(target_os = "macos")]
pub fn report_folder() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .expect("the repository root");
    root.join(".playwright-mcp").join("desktop-tests")
}

#[cfg(target_os = "macos")]
pub fn allocate_home() -> Result<PathBuf, String> {
    let home = tempfile::Builder::new()
        .prefix("n-")
        .tempdir_in("/Users/Shared")
        .map_err(|error| error.to_string())?
        .keep();
    lock(&HOMES).push(home.clone());
    Ok(home)
}

#[cfg(target_os = "macos")]
pub fn nimble_cli(home: &Path, args: &[&str]) -> Result<Value, String> {
    cli_for(Path::new(env!("CARGO_BIN_EXE_nimble")), home, args)
}

fn lines(output: ChildStdout) -> Receiver<String> {
    let (send, lines) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(output).lines() {
            let Ok(line) = line else { break };
            if send.send(line).is_err() {
                break;
            }
        }
    });
    lines
}

fn drain<R: Read + Send + 'static>(pipe: Option<R>) -> Receiver<Vec<u8>> {
    let (send, bytes) = mpsc::channel();
    std::thread::spawn(move || {
        let mut read = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut read);
        }
        let _ = send.send(read);
    });
    bytes
}

fn too_slow(step: &str, problem: &str) -> String {
    format!("{step} {problem} within {} seconds.", STEP_WAIT.as_secs())
}

fn output_within(command: &mut Command, step: &str) -> Result<Output, String> {
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("Could not run {step}. {error}"))?;
    let (stdout, stderr) = (drain(child.stdout.take()), drain(child.stderr.take()));
    let deadline = Instant::now() + STEP_WAIT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(too_slow(step, "did not finish"));
            }
            Err(error) => return Err(format!("Could not wait for {step}. {error}")),
        }
    };
    let rest = |bytes: Receiver<Vec<u8>>| {
        bytes
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .map_err(|_| too_slow(step, "finished without closing its output"))
    };
    Ok(Output {
        status,
        stdout: rest(stdout)?,
        stderr: rest(stderr)?,
    })
}

fn cli_for(binary: &Path, home: &Path, args: &[&str]) -> Result<Value, String> {
    let mut command = Command::new(binary);
    command.args(args);
    #[cfg(target_os = "linux")]
    isolate(&mut command, home);
    command
        .env("HOME", home)
        .env("USERPROFILE", home)
        .stdin(Stdio::null());
    let output = output_within(&mut command, &format!("nimble {}", args.join(" ")))?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    if !output.status.success() {
        return Err(format!(
            "nimble {} failed ({}): {stderr} {stdout}",
            args.join(" "),
            output.status
        ));
    }
    if stdout.is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(&stdout).map_err(|error| format!("Invalid CLI JSON ({error}): {stdout}"))
}

fn remove_homes() -> Vec<String> {
    let deadline = Instant::now() + REMOVE_WAIT;
    std::mem::take(&mut *lock(&HOMES))
        .into_iter()
        .filter_map(|home| {
            loop {
                let removed = fs::remove_dir_all(&home);
                if !home.exists() {
                    std::thread::sleep(STAYS_REMOVED);
                    if !home.exists() {
                        return None;
                    }
                }
                if Instant::now() >= deadline {
                    let detail = removed.err().map(|error| format!(" {error}"));
                    return Some(format!(
                        "Could not remove {}.{}",
                        home.display(),
                        detail.unwrap_or_default()
                    ));
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        })
        .collect()
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn test_app_targets() -> Value {
    let unavailable = json!({ "type": "unavailable" });
    let mut targets = json!({ "windows": unavailable, "macos": unavailable, "linux": unavailable });
    targets[std::env::consts::OS] = json!({ "type": "app", "app": test_app_id() });
    targets
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn write_configuration(home: &Path) -> std::io::Result<()> {
    let folder = home.join(".config").join("nimble");
    fs::create_dir_all(&folder)?;
    fs::write(
        folder.join("settings.toml"),
        format!(
            "[highlight]\nenabled = true\ncolor = \"#ff0000\"\nwidth = {HIGHLIGHT_WIDTH}\nplacement = \"outside\"\n"
        ),
    )?;
    #[cfg(target_os = "windows")]
    let app = format!(
        "{{ kind = \"exe\", path = '{}' }}",
        test_app_path().display()
    );
    #[cfg(target_os = "linux")]
    let app = format!("{{ kind = \"desktopId\", id = \"{TEST_APP}\" }}");
    let targets = ["windows", "macos", "linux"]
        .map(|platform| {
            if platform == std::env::consts::OS {
                format!("{platform} = {{ type = \"app\", app = {app} }}")
            } else {
                format!("{platform} = {{ type = \"unavailable\" }}")
            }
        })
        .join(", ");
    // A cut with arguments or a folder opens the app even when it has a window.
    let new_window = |count: usize| {
        targets.replace(
            &format!("app = {app}"),
            &if cfg!(target_os = "windows") {
                format!("app = {app}, args = [\"{count}\"]")
            } else {
                format!("app = {app}, folder = '{}'", home.display())
            },
        )
    };
    let one_window = new_window(1);
    let folder_targets = ["windows", "macos", "linux"]
        .map(|platform| {
            format!(
                "{platform} = {{ type = \"folder\", path = '{}' }}",
                opened_folder().display()
            )
        })
        .join(", ");
    let mut leaders = String::new();
    for (id, name, key, mode) in [
        ("main", "Tap menu", LEADER_KEY, "tap"),
        ("hold", "Hold menu", "F10", "hold"),
        ("shortcut", "Shortcut menu", "Control+Alt+K", "shortcut"),
    ] {
        leaders.push_str(&format!(r#"
[leaders.{id}]
name = "{name}"
helpMode = "always"
trigger = {{ key = "{key}", mode = "{mode}", holdMs = 200 }}

[leaders.{id}.menus]
p = "More choices"
"p F2" = "Named key"

[leaders.{id}.keys]
d = {{ type = "workspace", label = "Broken Bench", profileId = "{DISABLED_BENCH}", mode = "switch" }}
f = {{ type = "action", action = {{ label = "Open folder", targets = {{ {folder_targets} }} }} }}
w = {{ type = "workspace", label = "Switch Bench", profileId = "{BENCH}", mode = "switch" }}
o = {{ type = "action", action = {{ label = "Launch app", targets = {{ {targets} }} }} }}
n = {{ type = "action", action = {{ label = "New window", targets = {{ {one_window} }} }} }}
"p F2 Numpad1" = {{ type = "workspace", label = "Restore Test Bench", profileId = "{BENCH}", mode = "restore" }}
s = {{ type = "workspace", label = "Test Bench", profileId = "{BENCH}", mode = "restore" }}
"#));
    }
    leaders.push_str(&format!(
        r#"
[leaders.toggle]
name = "Held cuts"
helpMode = "never"
trigger = {{ key = "{HELD_CUT_KEY}", mode = "hold", holdMs = 600 }}

[leaders.toggle.keys]
a = {{ type = "action", action = {{ label = "Test app", targets = {{ {targets} }} }} }}
b = {{ type = "action", action = {{ label = "Two windows", targets = {{ {} }} }} }}
c = {{ type = "action", action = {{ label = "Opens on Workspace", targets = {{ {targets} }} }}, opensOn = "second" }}
d = {{ type = "action", action = {{ label = "Opens on missing Workspace", targets = {{ {targets} }} }}, opensOn = "gone" }}
e = {{ type = "action", action = {{ label = "New window opens on Workspace", targets = {{ {one_window} }} }}, opensOn = "second" }}
"#,
        new_window(2)
    ));
    fs::write(folder.join("leaders.toml"), leaders)?;
    #[cfg(target_os = "windows")]
    for folder in ["Roaming", "Local"] {
        fs::create_dir_all(home.join("AppData").join(folder))?;
    }
    #[cfg(target_os = "linux")]
    {
        let entries = home.join(".local/share/applications");
        fs::create_dir_all(&entries)?;
        fs::write(
            entries.join(format!("{TEST_APP}.desktop")),
            // GLib adds a cut's folder to the end, where the test app ignores it.
            format!(
                "[Desktop Entry]\nType=Application\nName=Test windows\nExec=\"{}\" 1\n{}",
                test_app_path().display(),
                if wayland_session() {
                    "StartupWMClass=test-windows\n"
                } else {
                    ""
                }
            ),
        )?;
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn wayland_session() -> bool {
    std::env::var_os("NIMBLE_DESKTOP_SESSION").is_some()
}

fn isolate(command: &mut Command, home: &Path) {
    command.env("HOME", home).env("USERPROFILE", home);
    #[cfg(target_os = "linux")]
    command
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("XDG_DATA_HOME", home.join(".local/share"))
        .env("XDG_CACHE_HOME", home.join(".cache"))
        .env("XDG_STATE_HOME", home.join(".local/state"))
        .env("XDG_SESSION_TYPE", "x11")
        .env("GDK_BACKEND", "x11")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("APPIMAGE");
    #[cfg(target_os = "linux")]
    if wayland_session() {
        command
            .env("XDG_SESSION_TYPE", "wayland")
            .env("GDK_BACKEND", "wayland")
            .env(
                "WAYLAND_DISPLAY",
                std::env::var_os("WAYLAND_DISPLAY").unwrap_or_default(),
            );
    }
    #[cfg(target_os = "linux")]
    if std::env::var_os("MESA_SHADER_CACHE_DIR").is_none() {
        command.env("MESA_SHADER_CACHE_DISABLE", "true");
    }
}

fn start(name: &'static str, mut command: Command) -> Result<(u32, ChildStdout), String> {
    let program = command.get_program().to_owned();
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| format!("Could not start {}. {error}", program.display()))?;
    let started = (child.id(), child.stdout.take().expect("a piped output"));
    lock(&OPEN).push((name, child));
    Ok(started)
}

fn tell(pid: u32, line: &str) -> Result<(), String> {
    lock(&OPEN)
        .iter_mut()
        .find(|(_, child)| child.id() == pid)
        .and_then(|(_, child)| child.stdin.as_mut())
        .ok_or("The app was closed.")
        .and_then(|input| writeln!(input, "{line}").map_err(|_| "The app stopped listening."))
        .map_err(str::to_owned)
}

pub fn close_everything() -> (Result<(), String>, Vec<String>) {
    let mut children = std::mem::take(&mut *lock(&OPEN));
    for (_, child) in &mut children {
        drop(child.stdin.take());
    }
    let deadline = Instant::now() + CLOSE_WAIT;
    let mut killed = Vec::new();
    for (name, child) in &mut children {
        while matches!(child.try_wait(), Ok(None)) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
        }
        if !matches!(child.try_wait(), Ok(Some(_))) {
            killed.push(format!(
                "{name} did not close within {} seconds and was killed.",
                CLOSE_WAIT.as_secs()
            ));
            let _ = child.kill();
            let _ = child.wait();
        }
    }
    let closed = if killed.is_empty() {
        Ok(())
    } else {
        Err(killed.join(" "))
    };
    (closed, remove_homes())
}

pub struct TestWindows {
    pid: u32,
    output: Receiver<String>,
}

impl TestWindows {
    #[cfg(target_os = "linux")]
    pub fn quit(self) -> Result<(), String> {
        let taken = {
            let mut open = lock(&OPEN);
            open.iter()
                .position(|(_, child)| child.id() == self.pid)
                .map(|index| open.remove(index))
        };
        let Some((_, mut child)) = taken else {
            return Ok(());
        };
        drop(child.stdin.take());
        wait_until("the test app quits", || {
            child
                .try_wait()
                .map(|status| status.is_some())
                .map_err(|error| error.to_string())
        })
    }

    pub fn tell(&self, command: &str) -> Result<(), String> {
        tell(self.pid, command)
    }

    #[cfg(target_os = "linux")]
    pub fn clipboard(&mut self) -> Result<Value, String> {
        self.answer("clipboard", "clipboard ")
    }

    pub fn field(&mut self, number: usize) -> Result<Value, String> {
        self.answer(&format!("field {number}"), "field ")
    }

    fn answer(&mut self, command: &str, start: &str) -> Result<Value, String> {
        self.tell(command)?;
        let deadline = Instant::now() + STEP_WAIT;
        loop {
            let wait = deadline.saturating_duration_since(Instant::now());
            match self.output.recv_timeout(wait) {
                Err(RecvTimeoutError::Disconnected) => {
                    return Err("The test app closed before reporting its field.".into());
                }
                Err(RecvTimeoutError::Timeout) => {
                    return Err(too_slow("The test app", "did not report its field"));
                }
                Ok(line) => {
                    if let Some(field) = line.strip_prefix(start) {
                        return serde_json::from_str(field).map_err(|error| error.to_string());
                    }
                }
            }
        }
    }

    #[cfg(target_os = "macos")]
    pub fn freeze(&self, time: Duration) -> Result<(), String> {
        let pid = self.pid;
        let status = Command::new("/bin/kill")
            .args(["-STOP", &pid.to_string()])
            .status()
            .map_err(|error| error.to_string())?;
        if !status.success() {
            return Err("Could not freeze the test app.".into());
        }
        Command::new("/bin/sh")
            .args([
                "-c",
                &format!("sleep {}; kill -CONT {pid}", time.as_secs_f32()),
            ])
            .spawn()
            .map(drop)
            .map_err(|error| error.to_string())
    }
}

pub struct Nimble {
    pub pid: u32,
    output: Receiver<String>,
    stalled: Option<String>,
    home: PathBuf,
    #[cfg(target_os = "macos")]
    binary: PathBuf,
}

#[cfg(target_os = "windows")]
pub struct Terminal {
    home: PathBuf,
    folder: PathBuf,
}

#[cfg(target_os = "windows")]
impl Terminal {
    pub fn open() -> Result<Self, String> {
        let home = new_home()?;
        let folder = Path::new(env!("CARGO_BIN_EXE_nimble"))
            .parent()
            .expect("the build folder")
            .to_owned();
        fs::copy(folder.join("nimble-cli.exe"), folder.join("nimble.com"))
            .map_err(|error| format!("Could not copy nimble.com. {error}"))?;
        Ok(Self { home, folder })
    }

    pub fn nimble(&self, args: &[&str]) -> Result<Output, String> {
        let mut command = Command::new(self.folder.join("nimble.com"));
        command.args(args);
        self.output(command, &format!("nimble {} in a terminal", args.join(" ")))
    }

    pub fn powershell(&self, script: &str) -> Result<Output, String> {
        let mut command = Command::new("powershell.exe");
        command.args(["-NoProfile", "-NonInteractive", "-Command", script]);
        self.output(command, &format!("PowerShell running {script:?}"))
    }

    fn output(&self, mut command: Command, step: &str) -> Result<Output, String> {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let folders = std::iter::once(self.folder.clone()).chain(std::env::split_paths(&path));
        isolate(&mut command, &self.home);
        command
            .env(
                "PATH",
                std::env::join_paths(folders).map_err(|e| e.to_string())?,
            )
            .current_dir(&self.home)
            .stdin(Stdio::null());
        output_within(&mut command, step)
    }

    pub fn written(&self, name: &str) -> Result<String, String> {
        let mut bytes = fs::read(self.home.join(name)).map_err(|error| error.to_string())?;
        bytes.retain(|byte| *byte != 0);
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    pub fn quit_nimble(&self) -> Result<(), String> {
        let app = self.folder.join("nimble.exe");
        let quit = self.powershell(&format!(
            "Get-Process nimble -ErrorAction SilentlyContinue | Where-Object Path -eq '{}' | Stop-Process -Force -PassThru | Wait-Process -Timeout 10",
            app.display().to_string().replace('\'', "''")
        ))?;
        if quit.status.success() {
            Ok(())
        } else {
            Err(format!(
                "Could not quit Nimble. {}",
                String::from_utf8_lossy(&quit.stderr)
            ))
        }
    }
}

/// Live Workspaces "1" and "2" in Tiles with 8-pixel gaps, for the Workspace
/// cases.
#[cfg(any(target_os = "linux", target_os = "windows"))]
pub const WORKSPACES: &str = "version = 1\ninner = 8\nouter = 8\nlayout = \"tiles\"\nzoneLayout = \"thirds\"\naccordionPadding = 30\n\n[workspaces]\noverlay = \"\"\n\n[[workspaces.named]]\nname = \"1\"\n\n[[workspaces.named]]\nname = \"2\"\n";

#[cfg(any(target_os = "linux", target_os = "windows"))]
const BAR_ON: &str = "\n[bar]\nenabled = true\n\n[bar.theme]\nid = \"monolith\"\n";

#[cfg(any(target_os = "linux", target_os = "windows"))]
pub const LONG_NOTICES: &str = "\n[bar]\nenabled = true\nlayoutNotice = { enabled = true, style = \"drop\", stayMs = 5000 }\n\n[bar.theme]\nid = \"monolith\"\n";

#[cfg(any(target_os = "linux", target_os = "windows"))]
const FLOATING_BAR: &str = "[bar.theme]\nid = \"monolith\"\n";

#[cfg(any(target_os = "linux", target_os = "windows"))]
impl Nimble {
    /// Starts Nimble with two Workspaces and turns window management on.
    pub fn start_managed() -> Result<Self, String> {
        Self::managed("", WORKSPACES, false, &[])
    }

    /// Starts Nimble managing two Workspaces with more `tiling.toml`
    /// settings, and optionally with animations off in the desktop.
    pub fn start_tiling(settings: &str, reduced_motion: bool) -> Result<Self, String> {
        Self::managed("", &format!("{settings}{WORKSPACES}"), reduced_motion, &[])
    }

    /// Starts Nimble managing two Workspaces with `[[rules]]` entries
    /// added to `tiling.toml`.
    pub fn start_managed_with_rules(rules: &str) -> Result<Self, String> {
        Self::managed("", &format!("{WORKSPACES}\n{rules}"), false, &[])
    }

    /// Starts Nimble managing two Workspaces in Scrolling.
    pub fn start_managed_scrolling() -> Result<Self, String> {
        Self::managed("", &scrolling(), false, &[])
    }

    #[cfg(target_os = "linux")]
    pub fn start_managed_with(settings: &str) -> Result<Self, String> {
        Self::managed(settings, WORKSPACES, false, &[])
    }

    /// Starts Nimble managing two Workspaces with the Workspace bar on.
    pub fn start_managed_with_bar() -> Result<Self, String> {
        Self::managed(BAR_ON, WORKSPACES, false, &[])
    }

    pub fn start_managed_with_layout_shortcut() -> Result<Self, String> {
        Self::managed(
            LONG_NOTICES,
            &format!("{WORKSPACES}\n[shortcuts.direct]\n\"Control+Alt+L\" = \"cycle-layout\"\n"),
            false,
            &[],
        )
    }

    /// Starts Nimble managing two Workspaces with the bar on and `more`
    /// settings after `[bar]`, such as a `[bar.theme]` table.
    #[cfg(target_os = "windows")]
    pub fn start_managed_with_bar_settings(more: &str) -> Result<Self, String> {
        Self::managed(
            &format!("\n[bar]\nenabled = true\n\n{more}"),
            WORKSPACES,
            false,
            &[],
        )
    }

    #[cfg(target_os = "linux")]
    pub fn start_managed_scrolling_with_bar() -> Result<Self, String> {
        Self::managed(BAR_ON, &scrolling(), false, &[])
    }

    #[cfg(target_os = "linux")]
    pub fn start_managed_with_bars_on(displays: &str) -> Result<Self, String> {
        Self::managed(
            BAR_ON,
            WORKSPACES,
            false,
            &[("NIMBLE_TEST_X11_DISPLAYS", displays)],
        )
    }

    pub fn start_with_workspaces(second: &str) -> Result<Self, String> {
        let home = new_home()?;
        write_workspaces(&home, &named_workspaces(second))?;
        Self::manage(home, &[])
    }

    pub fn rename_second_workspace(&self, name: &str) -> Result<(), String> {
        write_workspaces(&self.home, &named_workspaces(name))?;
        wait_until("Nimble reads the new Workspace name", || {
            let status = self.cli(&["status"])?;
            Ok(status["workspaces"]
                .as_array()
                .is_some_and(|all| all.iter().any(|workspace| workspace["name"] == name)))
        })
    }

    fn managed(
        extra: &str,
        workspaces: &str,
        reduced_motion: bool,
        env: &[(&str, &str)],
    ) -> Result<Self, String> {
        let home = new_home()?;
        if reduced_motion {
            let folder = home.join(".config").join("gtk-3.0");
            fs::create_dir_all(&folder)
                .and_then(|()| {
                    fs::write(
                        folder.join("settings.ini"),
                        "[Settings]\ngtk-enable-animations=0\n",
                    )
                })
                .map_err(|error| error.to_string())?;
        }
        add_settings(&home, extra)?;
        write_workspaces(&home, workspaces)?;
        Self::manage(home, env)
    }

    fn manage(home: PathBuf, env: &[(&str, &str)]) -> Result<Self, String> {
        // Minimised windows are left alone, so minimising everything keeps
        // the console running the suite out of the cases' layouts. The X11
        // suite runs on its own display, where no other window is open.
        #[cfg(target_os = "windows")]
        let minimised = output_within(
            Command::new("powershell.exe")
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    "(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep -Milliseconds 500",
                ])
                .stdin(Stdio::null()),
            "Minimising the other windows",
        )?;
        #[cfg(target_os = "windows")]
        if !minimised.status.success() {
            return Err(format!(
                "Could not minimise the other windows. {}",
                String::from_utf8_lossy(&minimised.stderr)
            ));
        }
        let nimble = Self::start_home(home, env)?;
        let enabled = nimble.cli(&["enable"])?;
        if enabled["ownership"] != "manager" {
            return Err(format!("Nimble did not manage windows: {enabled}"));
        }
        wait_until("Workspace hiding is ready", || {
            let status = nimble.cli(&["status"])?;
            Ok(status["ownership"] == "manager" && status["workspaceMode"] == "isolated")
        })?;
        Ok(nimble)
    }

    /// Starts Nimble in a home an earlier Nimble used, as a relaunch would.
    pub fn start_in(home: PathBuf) -> Result<Self, String> {
        Self::start_home(home, &[])
    }

    pub fn cli(&self, args: &[&str]) -> Result<Value, String> {
        #[cfg(target_os = "windows")]
        let cli = Path::new(env!("CARGO_BIN_EXE_nimble")).with_file_name("nimble-cli.exe");
        #[cfg(target_os = "linux")]
        let cli = Path::new(env!("CARGO_BIN_EXE_nimble")).to_path_buf();
        cli_for(&cli, &self.home, args)
    }

    /// Kills Nimble without letting it bring windows back, as a crash would.
    pub fn force_quit(self) -> Result<PathBuf, String> {
        let home = self.home;
        let mut open = lock(&OPEN);
        if let Some(index) = open.iter().position(|(_, child)| child.id() == self.pid) {
            let (_, mut child) = open.remove(index);
            child
                .kill()
                .map_err(|error| format!("Could not kill Nimble. {error}"))?;
            let _ = child.wait();
        }
        Ok(home)
    }
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn scrolling() -> String {
    WORKSPACES.replace("layout = \"tiles\"", "layout = \"scrolling\"")
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn named_workspaces(second: &str) -> String {
    WORKSPACES
        .replace("name = \"1\"", "id = \"first\"\nname = \"First\"")
        .replace(
            "name = \"2\"",
            &format!("id = \"second\"\nname = \"{second}\""),
        )
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn write_workspaces(home: &Path, workspaces: &str) -> Result<(), String> {
    fs::write(
        home.join(".config").join("nimble").join("tiling.toml"),
        workspaces,
    )
    .map_err(|error| format!("Could not write the Workspaces. {error}"))
}

#[cfg(target_os = "windows")]
impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = self.quit_nimble();
    }
}

pub const SNIPPET: &str = "Test reply";
pub const SNIPPET_HERE: &str = "Local";
const SNIPPET_ELSEWHERE: &str = "Distant";

pub fn offers_the_front_app_s_snippets(nimble: &mut Nimble) -> Result<bool, String> {
    let offered =
        nimble.request(&json!({ "probe": "leaderRequest", "request": { "kind": "snippets" } }))?;
    let names = |choices: &Value| -> Vec<String> {
        choices
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|choice| choice["name"].as_str().map(str::to_owned))
            .collect()
    };
    let groups: Vec<_> = offered["groups"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|group| names(&group["snippets"]))
        .collect();
    if groups == [[SNIPPET_HERE], [SNIPPET]] && names(&offered["elsewhere"]) == [SNIPPET_ELSEWHERE]
    {
        Ok(true)
    } else {
        Err(format!("The selector offers {offered}."))
    }
}

pub fn add_snippet(home: &Path) -> Result<(), String> {
    let path = home.join(".config").join("nimble").join("settings.toml");
    wait_until("Nimble upgrades its settings", || {
        fs::read_to_string(&path)
            .map(|text| text.contains("version = 2"))
            .map_err(|error| error.to_string())
    })?;
    let snippet = format!(
        "\n[snippets]\n\"{SNIPPET}\" = \"ab{{cursor}}cd\"\n\n[leaders.text]\nname = \"Text menu\"\nhelpMode = \"always\"\ntrigger = {{ key = \"F2\", mode = \"tap\" }}\n\n[leaders.text.keys]\ns = {{ snippets = true }}\ne = {{ snippet = \"{SNIPPET}\" }}\nc = {{ snippet = \"{SNIPPET_ELSEWHERE}\" }}\n\n[snippets.\"{SNIPPET_HERE}\"]\ntext = \"mno\"\napps = [\"TEST-WINDOWS\", \"com.kerwincarpede.nimble.test-windows\"]\n\n[snippets.\"{SNIPPET_ELSEWHERE}\"]\ntext = \"<{{clipboard}}>\"\napps = [\"Not this app\"]\n"
    );
    fs::OpenOptions::new()
        .append(true)
        .open(&path)
        .and_then(|mut file| file.write_all(snippet.as_bytes()))
        .map_err(|error| format!("Could not write the snippet. {error}"))
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn add_settings(home: &Path, extra: &str) -> Result<(), String> {
    fs::OpenOptions::new()
        .append(true)
        .open(home.join(".config").join("nimble").join("settings.toml"))
        .and_then(|mut file| file.write_all(extra.as_bytes()))
        .map_err(|error| format!("Could not write the settings. {error}"))
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn new_home() -> Result<PathBuf, String> {
    let folder =
        std::env::var_os("NIMBLE_DESKTOP_HOMES").map_or_else(std::env::temp_dir, PathBuf::from);
    let home = tempfile::Builder::new()
        .prefix("nimble-desktop-home-")
        .tempdir_in(folder)
        .map_err(|error| error.to_string())?
        .keep();
    lock(&HOMES).push(home.clone());
    write_configuration(&home)
        .map_err(|error| format!("Could not write the configuration. {error}"))?;
    Ok(home)
}

impl Nimble {
    /// Quits this Nimble the way the suite does at the end, by closing its
    /// input, and kills it if it has not quit within the usual wait.
    pub fn stop(self) -> Result<(), String> {
        let taken = {
            let mut open = lock(&OPEN);
            open.iter()
                .position(|(_, child)| child.id() == self.pid)
                .map(|index| open.remove(index))
        };
        let Some((name, mut child)) = taken else {
            return Ok(());
        };
        drop(child.stdin.take());
        let deadline = Instant::now() + CLOSE_WAIT;
        while matches!(child.try_wait(), Ok(None)) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
        }
        if matches!(child.try_wait(), Ok(Some(_))) {
            return Ok(());
        }
        let _ = child.kill();
        let _ = child.wait();
        Err(format!(
            "{name} did not close within {} seconds and was killed.",
            CLOSE_WAIT.as_secs()
        ))
    }

    /// Starts Nimble with `extra` added to its settings and `vars` set, for
    /// the Sway cases.
    #[cfg(target_os = "linux")]
    pub fn start_with(extra: &str, vars: &[(&str, &str)]) -> Result<Self, String> {
        let home = new_home()?;
        add_settings(&home, extra)?;
        let mut command = Command::new(env!("CARGO_BIN_EXE_nimble"));
        isolate(&mut command, &home);
        command
            .env(test_build::PROBE_VAR, "1")
            .envs(vars.iter().copied());
        let (pid, output) = start("Nimble", command)?;
        let mut nimble = Self {
            pid,
            output: lines(output),
            stalled: None,
            home,
        };
        nimble.reply("say it had started")?;
        Ok(nimble)
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    pub fn start() -> Result<Self, String> {
        Self::start_home(new_home()?, &[])
    }

    #[cfg(target_os = "linux")]
    pub fn start_with_vars(vars: &[(&str, &str)]) -> Result<Self, String> {
        Self::start_home(new_home()?, vars)
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    pub fn start_with_settings(extra: &str) -> Result<Self, String> {
        let home = new_home()?;
        add_settings(&home, extra)?;
        Self::start_home(home, &[])
    }

    /// Starts Nimble with the Workspace bar turned on.
    #[cfg(target_os = "windows")]
    pub fn start_with_bar() -> Result<Self, String> {
        Self::start_with_bar_settings(FLOATING_BAR, &[])
    }

    #[cfg(target_os = "linux")]
    pub fn start_with_bar(env: &[(&str, &str)]) -> Result<Self, String> {
        Self::start_with_bar_settings(FLOATING_BAR, env)
    }

    /// Starts Nimble with the bar on and `more` settings after `[bar]`, such
    /// as a `[bar.theme]` table choosing the theme.
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    pub fn start_with_bar_settings(more: &str, env: &[(&str, &str)]) -> Result<Self, String> {
        Self::start_with_bar_presets(more, &[], env)
    }

    /// Starts Nimble like `start_with_bar_settings`, with each `(id, text)`
    /// in `presets` saved as a theme file that `more` can choose.
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    pub fn start_with_bar_presets(
        more: &str,
        presets: &[(&str, &str)],
        env: &[(&str, &str)],
    ) -> Result<Self, String> {
        let home = new_home()?;
        let folder = home.join(".config").join("nimble");
        let settings = folder.join("settings.toml");
        let current = fs::read_to_string(&settings).map_err(|error| error.to_string())?;
        fs::write(
            &settings,
            format!("[bar]\nenabled = true\n\n{more}\n{current}"),
        )
        .map_err(|error| error.to_string())?;
        for (id, text) in presets {
            let presets = folder.join("presets");
            fs::create_dir_all(&presets)
                .and_then(|()| fs::write(presets.join(format!("{id}.toml")), text))
                .map_err(|error| format!("Could not write the {id} preset. {error}"))?;
        }
        Self::start_home(home, env)
    }

    /// The settings file this Nimble reads.
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    pub fn settings_path(&self) -> PathBuf {
        self.home
            .join(".config")
            .join("nimble")
            .join("settings.toml")
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    pub fn start_at_login(home: PathBuf) -> Result<Self, String> {
        Self::start_home_with(home, &[], &[LOGIN_ARG])
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    pub fn open_again(&self, args: &[&str]) -> Result<(), String> {
        let mut command = Command::new(env!("CARGO_BIN_EXE_nimble"));
        isolate(&mut command, &self.home);
        command.args(args).stdin(Stdio::null());
        let opened = output_within(&mut command, "Nimble a second time")?;
        if opened.status.success() {
            Ok(())
        } else {
            Err(format!("The second Nimble ended with {}.", opened.status))
        }
    }

    /// Kills this Nimble without letting it clean up, as a crash would.
    #[cfg(target_os = "windows")]
    pub fn kill(self) {
        let mut open = lock(&OPEN);
        if let Some(index) = open.iter().position(|(_, child)| child.id() == self.pid) {
            let (_, mut child) = open.remove(index);
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    fn start_home(home: PathBuf, env: &[(&str, &str)]) -> Result<Self, String> {
        Self::start_home_with(home, env, &[])
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    fn start_home_with(home: PathBuf, env: &[(&str, &str)], args: &[&str]) -> Result<Self, String> {
        let mut command = Command::new(env!("CARGO_BIN_EXE_nimble"));
        isolate(&mut command, &home);
        command.args(args).envs(env.iter().copied());
        command
            .env(test_build::PROBE_VAR, "1")
            .env("NIMBLE_TEST_WINDOW_PREFIX", "Launched window")
            .env("NIMBLE_TEST_WINDOW_SECONDS", "5");
        let (pid, output) = start("Nimble", command)?;
        let mut nimble = Self {
            pid,
            output: lines(output),
            stalled: None,
            home,
        };
        // Nimble says it is ready once its CLI host accepts connections, so
        // the first CLI command cannot find the host stopped.
        let ready = nimble.reply("say it was ready")?;
        if ready != "ready" {
            return Err(format!("Nimble started with an unexpected answer: {ready}"));
        }
        Ok(nimble)
    }

    #[cfg(target_os = "linux")]
    pub fn page_processes(&self) -> Result<usize, String> {
        let mut parents = std::collections::HashMap::new();
        let mut pages = Vec::new();
        for entry in fs::read_dir("/proc").map_err(|error| error.to_string())? {
            let Ok(stat) = entry.and_then(|entry| fs::read_to_string(entry.path().join("stat")))
            else {
                continue;
            };
            let Some((pid, rest)) = stat.split_once(" (") else {
                continue;
            };
            let Some((name, rest)) = rest.rsplit_once(") ") else {
                continue;
            };
            let parent = rest.split(' ').nth(1).and_then(|id| id.parse::<u32>().ok());
            let (Ok(pid), Some(parent)) = (pid.parse::<u32>(), parent) else {
                continue;
            };
            parents.insert(pid, parent);
            if name.starts_with("WebKitWebProc") {
                pages.push(pid);
            }
        }
        Ok(pages
            .into_iter()
            .filter(|page| {
                std::iter::successors(Some(*page), |pid| parents.get(pid).copied())
                    .any(|pid| pid == self.pid)
            })
            .count())
    }

    pub fn open_windows(&self, system: &System, count: usize) -> Result<TestWindows, String> {
        self.open_windows_seen(count, |title| {
            #[cfg(target_os = "macos")]
            return Ok(system.identified(title));
            #[cfg(not(target_os = "macos"))]
            system.frame(title).map(|frame| frame.is_some())
        })
    }

    pub fn keeps_tiling(&self, count: usize) -> Result<(), String> {
        const LONGER_THAN_A_CHECK: Duration = Duration::from_secs(2);
        let mut since: Option<Instant> = None;
        wait_until(&format!("Nimble keeps tiling {count} windows"), || {
            let status = self.cli(&["status"])?;
            if status["tiledWindows"] != count {
                since = None;
                return Err(format!("{status}"));
            }
            Ok(since.get_or_insert_with(Instant::now).elapsed() >= LONGER_THAN_A_CHECK)
        })
    }

    #[cfg(target_os = "linux")]
    pub fn open_shell_windows(
        &self,
        shell: &dyn crate::wayland::Shell,
        count: usize,
    ) -> Result<TestWindows, String> {
        self.open_windows_seen(count, |title| shell.find(title).map(|seen| seen.is_some()))
    }

    fn open_windows_seen(
        &self,
        count: usize,
        seen: impl Fn(&str) -> Result<bool, String>,
    ) -> Result<TestWindows, String> {
        #[cfg(target_os = "windows")]
        let mut command = Command::new(test_app_path());
        #[cfg(target_os = "linux")]
        let mut command = {
            let entry = self
                .home
                .join(format!(".local/share/applications/{TEST_APP}.desktop"));
            let mut command = Command::new("sh");
            command
                .args(["-c", "GIO_LAUNCHED_DESKTOP_FILE_PID=$$ exec \"$0\" \"$@\""])
                .arg(test_app_path())
                .env("GIO_LAUNCHED_DESKTOP_FILE", entry);
            command
        };
        #[cfg(target_os = "macos")]
        let mut command = Command::new(build_macos_bundle(
            &self.home,
            "TestWindowsA",
            TEST_BUNDLE_A,
        )?);
        command.arg(count.to_string());
        isolate(&mut command, &self.home);
        let (pid, output) = start("The test app", command)?;
        for number in 1..=count {
            wait_until(&format!("{} is open", title(number)), || {
                seen(&title(number))
            })?;
        }
        Ok(TestWindows {
            pid,
            output: lines(output),
        })
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    pub fn open_other_app(&self, system: &System) -> Result<(), String> {
        self.open_other_app_seen(|| system.frame(OTHER_WINDOW).map(|frame| frame.is_some()))
    }

    #[cfg(target_os = "linux")]
    pub fn open_other_shell_app(&self, shell: &dyn crate::wayland::Shell) -> Result<(), String> {
        self.open_other_app_seen(|| shell.find(OTHER_WINDOW).map(|seen| seen.is_some()))
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    fn open_other_app_seen(
        &self,
        seen: impl FnMut() -> Result<bool, String>,
    ) -> Result<(), String> {
        self.start_app("other-app", "Other window")?;
        wait_until("the other app is open", seen)
    }

    #[cfg(target_os = "linux")]
    pub fn open_teams(&self, system: &System) -> Result<TestWindows, String> {
        let (pid, output) = self.start_app("teams-for-linux", "Chat | Microsoft Teams")?;
        wait_until("Teams is open", || {
            system.frame(TEAMS_WINDOW).map(|frame| frame.is_some())
        })?;
        Ok(TestWindows {
            pid,
            output: lines(output),
        })
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    fn start_app(&self, name: &str, prefix: &str) -> Result<(u32, ChildStdout), String> {
        let program = self
            .home
            .join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
        fs::copy(test_app_path(), &program).map_err(|error| error.to_string())?;
        let mut command = Command::new(program);
        isolate(&mut command, &self.home);
        command.env("NIMBLE_TEST_WINDOW_PREFIX", prefix);
        start("The other app", command)
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    pub fn leader(&mut self, request: Value) -> Result<Value, String> {
        self.request(&json!({ "probe": "leaderRequest", "request": request }))
    }

    pub fn request(&mut self, request: &Value) -> Result<Value, String> {
        tell(self.pid, &request.to_string())?;
        let name = ["probe", "kind"]
            .iter()
            .find_map(|key| request[*key].as_str())
            .map_or_else(|| request.to_string(), str::to_owned);
        self.reply(&format!("answer the {name} request"))
    }

    fn reply(&mut self, step: &str) -> Result<Value, String> {
        if let Some(stalled) = &self.stalled {
            return Err(stalled.clone());
        }
        let deadline = Instant::now() + STEP_WAIT;
        loop {
            let wait = deadline.saturating_duration_since(Instant::now());
            let line = match self.output.recv_timeout(wait) {
                Ok(line) => line,
                Err(RecvTimeoutError::Disconnected) => {
                    return Err("Nimble closed before it answered.".into());
                }
                Err(RecvTimeoutError::Timeout) => {
                    let stalled = too_slow("Nimble", &format!("did not {step}"));
                    self.stalled = Some(stalled.clone());
                    return Err(stalled);
                }
            };
            let Some(reply) = line.strip_prefix(test_build::PROBE_PREFIX) else {
                println!("{line}");
                continue;
            };
            let mut reply: Value = serde_json::from_str(reply).map_err(|e| e.to_string())?;
            return match reply.get("error").and_then(Value::as_str) {
                Some(error) => Err(format!("{REFUSED}{error}")),
                None => Ok(reply["ok"].take()),
            };
        }
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    pub fn revision(&mut self) -> Result<Value, String> {
        Ok(self.request(&json!({ "kind": "load" }))?["revision"].take())
    }

    fn request_with_revision(&mut self, mut request: Value, stale: &str) -> Result<Value, String> {
        let refusal = format!("{REFUSED}{stale}");
        let mut attempt = 1;
        loop {
            let mut loaded = self.request(&json!({ "kind": "load" }))?;
            request["folder"] = loaded["folder"].take();
            request["basedOn"] = loaded["revision"].take();
            match self.request(&request) {
                Err(error) if error == refusal && attempt < STALE_ATTEMPTS => attempt += 1,
                result => return result,
            }
        }
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    pub fn begin_bench(&mut self, kind: &str) -> Result<Value, String> {
        self.request_with_revision(json!({ "kind": kind, "profileId": BENCH }), STALE_RUN)
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    pub fn run_bench(&mut self, kind: &str) -> Result<Value, String> {
        self.begin_bench(kind)?;
        let mut run = Value::Null;
        wait_within(BENCH_WAIT, "the Bench finishes", || {
            run = self.request(&json!({ "kind": "activation" }))?;
            Ok(run["state"] == "finished")
        })?;
        Ok(run)
    }

    pub fn home(&self) -> &Path {
        &self.home
    }

    /// Edits the configuration file, as a person would, to change how much
    /// of the side windows Scrolling shows.
    pub fn save_scrolling_amount(&self, percent: i64) -> Result<(), String> {
        use toml_edit::{DocumentMut, Item, Table, value};

        let path = self.home.join(".config").join("nimble").join("tiling.toml");
        let current = fs::read_to_string(&path).map_err(|error| error.to_string())?;
        let mut document: DocumentMut = current.parse().map_err(|error| format!("{error}"))?;
        let tiling = if document.contains_key("tiling") {
            document["tiling"]
                .as_table_mut()
                .ok_or("tiling is not a table.")?
        } else {
            document.as_table_mut()
        };
        let scrolling = tiling
            .entry("scrolling")
            .or_insert_with(|| Item::Table(Table::new()));
        scrolling["peek"] = value(percent);
        // Replaced in one go, so Nimble never reads half a file.
        let next = path.with_extension("next");
        fs::write(&next, document.to_string()).map_err(|error| error.to_string())?;
        fs::rename(&next, &path).map_err(|error| error.to_string())
    }

    fn main_display(&mut self) -> Result<Value, String> {
        let mut displays = self.request(&json!({ "kind": "displays" }))?;
        displays["displays"]
            .as_array_mut()
            .and_then(|displays| {
                displays
                    .iter_mut()
                    .find(|display| display["primary"] == true)
                    .map(Value::take)
            })
            .ok_or_else(|| format!("Nimble found no main display: {displays}"))
    }

    /// The part of the main display that windows can use.
    pub fn work_area(&mut self) -> Result<Frame, String> {
        Ok(work_area(&self.main_display()?))
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    pub fn save_workspace_bench(
        &mut self,
        landing: &str,
        windows: &[(&str, &str)],
    ) -> Result<(), String> {
        let display = self.main_display()?;
        let placements: Vec<Value> = windows
            .iter()
            .enumerate()
            .map(|(index, (window, workspace))| {
                json!({
                    "id": format!("place-{index}"),
                    "itemId": "windows",
                    "title": window,
                    "displayId": display["id"],
                    "desk": workspace,
                    "rect": { "x": 0, "y": 0, "width": 100, "height": 100 },
                })
            })
            .collect();
        let bench = json!({
            "id": BENCH,
            "name": "Desktop tests",
            "landingWorkspace": landing,
            "workspaceLayouts": { "second": "accordion" },
            "items": [{ "id": "windows", "label": "Test windows", "targets": test_app_targets() }],
            "layouts": [{
                "platform": std::env::consts::OS,
                "displays": [display["id"]],
                "placements": placements,
            }],
        });
        self.save_config(json!([bench])).map(drop)
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    pub fn save_bench(&mut self) -> Result<SavedBench, String> {
        let display = self.main_display()?;
        let area = work_area(&display);
        let targets = test_app_targets();
        let placement = |number: usize, x: u8, height: u8| {
            json!({
                "id": format!("place-{number}"),
                "itemId": "windows",
                "title": title(number),
                "displayId": display["id"],
                "rect": { "x": x, "y": 0, "width": 50, "height": height },
            })
        };
        let mut disabled = json!({
            "id": DISABLED_BENCH,
            "name": "Disabled",
            "items": [{ "id": "off", "label": "Off" }],
            "disabledItems": ["off"],
        });
        disabled["items"][0]["targets"] = targets.clone();
        let bench = json!({
            "id": BENCH,
            "name": "Desktop tests",
            "items": [{ "id": "windows", "label": "Test windows", "targets": targets }],
            "layouts": [{
                "platform": std::env::consts::OS,
                "displays": [display["id"]],
                "placements": [placement(1, 0, 100), placement(2, 50, 50)],
            }],
        });
        let mut saved = self.save_config(json!([bench, disabled]))?;
        let half = area.width / 2;
        Ok(SavedBench {
            revision: saved["revision"].take(),
            frames: [
                Frame {
                    width: half,
                    ..area
                },
                Frame {
                    x: area.x + half,
                    width: half,
                    height: area.height / 2,
                    ..area
                },
            ],
        })
    }

    #[cfg(target_os = "windows")]
    pub fn save_bench_filling_the_display(&mut self) -> Result<(), String> {
        let display = self.main_display()?;
        let bench = json!({
            "id": BENCH,
            "name": "Desktop tests",
            "items": [{ "id": "windows", "label": "Test windows", "targets": test_app_targets() }],
            "layouts": [{
                "platform": std::env::consts::OS,
                "displays": [display["id"]],
                "placements": [{
                    "id": "place-1",
                    "itemId": "windows",
                    "title": title(1),
                    "displayId": display["id"],
                    "rect": { "x": 0, "y": 0, "width": 100, "height": 100 },
                }],
            }],
        });
        self.save_config(json!([bench])).map(drop)
    }

    #[cfg(target_os = "macos")]
    pub fn start_in(home: PathBuf) -> Result<Self, String> {
        Self::start_binary(home, Path::new(env!("CARGO_BIN_EXE_nimble")))
    }

    #[cfg(target_os = "macos")]
    pub fn start_binary(home: PathBuf, binary: &Path) -> Result<Self, String> {
        let mut command = Command::new(binary);
        isolate(&mut command, &home);
        command.env(test_build::PROBE_VAR, "1");
        let (pid, output) = start("Nimble", command)?;
        let mut nimble = Self {
            pid,
            output: lines(output),
            stalled: None,
            home,
            binary: binary.to_owned(),
        };
        nimble.reply("say it had started")?;
        Ok(nimble)
    }

    #[cfg(target_os = "macos")]
    pub fn cli(&self, args: &[&str]) -> Result<Value, String> {
        cli_for(&self.binary, &self.home, args)
    }

    #[cfg(target_os = "macos")]
    pub fn force_quit(self) -> Result<PathBuf, String> {
        let home = self.home;
        let mut open = lock(&OPEN);
        if let Some(pos) = open.iter().position(|(_, child)| child.id() == self.pid) {
            let (_, mut child) = open.remove(pos);
            let _ = child.kill();
            let _ = child.wait();
        }
        Ok(home)
    }

    #[cfg(target_os = "macos")]
    pub fn open_app(
        &self,
        system: &System,
        bundle_name: &str,
        bundle_id: &str,
        prefix: &str,
        count: usize,
    ) -> Result<TestWindows, String> {
        let binary = build_macos_bundle(&self.home, bundle_name, bundle_id)?;
        let mut command = Command::new(binary);
        command
            .arg(count.to_string())
            .env("NIMBLE_TEST_WINDOW_PREFIX", prefix);
        isolate(&mut command, &self.home);
        let (pid, output) = start("The test app", command)?;
        for number in 1..=count {
            let expected = format!("{prefix} {number}");
            wait_until(&format!("{expected} is open"), || {
                Ok(system.identified(&expected))
            })?;
        }
        Ok(TestWindows {
            pid,
            output: lines(output),
        })
    }

    pub fn activate_bench(&mut self, profile_id: &str) -> Result<Value, String> {
        self.request_with_revision(
            json!({ "kind": "activate", "profileId": profile_id }),
            STALE_RUN,
        )
    }

    pub fn save_config(&mut self, profiles: Value) -> Result<Value, String> {
        self.request_with_revision(
            json!({ "kind": "save", "config": { "profiles": profiles } }),
            STALE_SAVE,
        )
    }
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
pub struct SavedBench {
    pub revision: Value,
    pub frames: [Frame; 2],
}

fn work_area(display: &Value) -> Frame {
    let side = |name: &str| display["workArea"][name].as_i64().unwrap_or_default() as i32;
    Frame {
        x: side("x"),
        y: side("y"),
        width: side("width"),
        height: side("height"),
    }
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
pub struct Resizing {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
impl Resizing {
    pub fn start(mut resize: impl FnMut(u32) -> bool + Send + 'static) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let thread = std::thread::spawn(move || {
            for width in (400..440).cycle() {
                if stopped.load(Ordering::Relaxed) || !resize(width) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(1));
            }
        });
        Self {
            stop,
            thread: Some(thread),
        }
    }
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
impl Drop for Resizing {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

pub fn title(number: usize) -> String {
    format!("Test window {number}")
}
