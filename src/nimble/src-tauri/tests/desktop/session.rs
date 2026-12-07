use std::{
    fs,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdout, Command, Stdio},
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant},
};

use nimble_lib::test_build;
use serde_json::{Value, json};

use crate::system::System;

const WAIT: Duration = Duration::from_secs(8);
const CLOSE_WAIT: Duration = Duration::from_secs(20);
const REMOVE_WAIT: Duration = Duration::from_secs(20);
const STAYS_REMOVED: Duration = Duration::from_millis(500);
const STALE_ATTEMPTS: usize = 5;
const STALE_RUN: &str = "The configuration changed. Reload the benches before activating.";
const STALE_SAVE: &str = "The configuration changed outside Nimble. Reload it before saving.";
const REFUSED: &str = "Nimble answered: ";
#[cfg(target_os = "linux")]
const TEST_APP: &str = "nimble-test-windows";

pub const LEADER_KEY: &str = "F9";
pub const BENCH: &str = "desktop-tests";
pub const HIGHLIGHT_WIDTH: i32 = 8;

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
    pub rgb: Vec<u8>,
}

impl Image {
    pub fn pixel(&self, x: i32, y: i32) -> Option<[u8; 3]> {
        let (x, y) = (u32::try_from(x).ok()?, u32::try_from(y).ok()?);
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

fn write_configuration(home: &Path) -> std::io::Result<()> {
    let folder = home.join(".config").join("nimble");
    fs::create_dir_all(&folder)?;
    fs::write(
        folder.join("settings.toml"),
        format!(
            "[highlight]\nenabled = true\ncolor = \"#ff0000\"\nwidth = {HIGHLIGHT_WIDTH}\nplacement = \"outside\"\n"
        ),
    )?;
    fs::write(
        folder.join("leaders.toml"),
        format!(
            "[leaders.main]\nname = \"Main\"\nhelpMode = \"always\"\ntrigger = {{ key = \"{LEADER_KEY}\", mode = \"tap\" }}\n\n[leaders.main.keys]\ns = {{ type = \"workspace\", label = \"Test Bench\", profileId = \"{BENCH}\", mode = \"restore\" }}\n"
        ),
    )?;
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
            format!(
                "[Desktop Entry]\nType=Application\nName=Test windows\nExec=\"{}\"\n",
                test_app_path().display()
            ),
        )?;
    }
    Ok(())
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
        .env("MESA_SHADER_CACHE_DISABLE", "true")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("APPIMAGE");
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
    _output: ChildStdout,
}

impl TestWindows {
    pub fn tell(&self, command: &str) -> Result<(), String> {
        tell(self.pid, command)
    }
}

pub struct Nimble {
    pub pid: u32,
    output: BufReader<ChildStdout>,
    home: PathBuf,
}

impl Nimble {
    pub fn start() -> Result<Self, String> {
        let home = tempfile::Builder::new()
            .prefix("nimble-desktop-home-")
            .tempdir()
            .map_err(|error| error.to_string())?
            .keep();
        lock(&HOMES).push(home.clone());
        write_configuration(&home)
            .map_err(|error| format!("Could not write the configuration. {error}"))?;
        let mut command = Command::new(env!("CARGO_BIN_EXE_nimble"));
        isolate(&mut command, &home);
        command.env(test_build::PROBE_VAR, "1");
        let (pid, output) = start("Nimble", command)?;
        let mut nimble = Self {
            pid,
            output: BufReader::new(output),
            home,
        };
        nimble.reply()?;
        Ok(nimble)
    }

    pub fn open_windows(&self, system: &System, count: usize) -> Result<TestWindows, String> {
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
        command.arg(count.to_string());
        isolate(&mut command, &self.home);
        let (pid, output) = start("The test app", command)?;
        for number in 1..=count {
            wait_until(&format!("{} is open", title(number)), || {
                system.frame(&title(number)).map(|frame| frame.is_some())
            })?;
        }
        Ok(TestWindows {
            pid,
            _output: output,
        })
    }

    pub fn request(&mut self, request: &Value) -> Result<Value, String> {
        tell(self.pid, &request.to_string())?;
        self.reply()
    }

    fn reply(&mut self) -> Result<Value, String> {
        loop {
            let mut line = String::new();
            match self.output.read_line(&mut line) {
                Ok(0) => return Err("Nimble closed before it answered.".into()),
                Ok(_) => {}
                Err(error) => return Err(format!("Could not read Nimble's answer. {error}")),
            }
            let Some(reply) = line.strip_prefix(test_build::PROBE_PREFIX) else {
                print!("{line}");
                continue;
            };
            let mut reply: Value = serde_json::from_str(reply).map_err(|e| e.to_string())?;
            return match reply.get("error").and_then(Value::as_str) {
                Some(error) => Err(format!("{REFUSED}{error}")),
                None => Ok(reply["ok"].take()),
            };
        }
    }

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

    pub fn run_bench(&mut self, kind: &str) -> Result<Value, String> {
        self.request_with_revision(json!({ "kind": kind, "profileId": BENCH }), STALE_RUN)?;
        let mut run = Value::Null;
        wait_until("the Bench finishes", || {
            run = self.request(&json!({ "kind": "activation" }))?;
            Ok(run["state"] == "finished")
        })?;
        Ok(run)
    }

    pub fn save_bench(&mut self) -> Result<SavedBench, String> {
        let displays = self.request(&json!({ "kind": "displays" }))?;
        let display = displays["displays"]
            .as_array()
            .and_then(|displays| displays.iter().find(|display| display["primary"] == true))
            .ok_or_else(|| format!("Nimble found no main display: {displays}"))?;
        let side = |name: &str| display["workArea"][name].as_i64().unwrap_or_default() as i32;
        let area = Frame {
            x: side("x"),
            y: side("y"),
            width: side("width"),
            height: side("height"),
        };
        let unavailable = json!({ "type": "unavailable" });
        let mut targets =
            json!({ "windows": unavailable, "macos": unavailable, "linux": unavailable });
        targets[std::env::consts::OS] = json!({ "type": "app", "app": test_app_id() });
        let placement = |number: usize, x: u8, height: u8| {
            json!({
                "id": format!("place-{number}"),
                "itemId": "windows",
                "title": title(number),
                "displayId": display["id"],
                "rect": { "x": x, "y": 0, "width": 50, "height": height },
            })
        };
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
        let mut saved = self.request_with_revision(
            json!({ "kind": "save", "config": { "profiles": [bench] } }),
            STALE_SAVE,
        )?;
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
}

pub struct SavedBench {
    pub revision: Value,
    pub frames: [Frame; 2],
}

pub fn title(number: usize) -> String {
    format!("Test window {number}")
}
