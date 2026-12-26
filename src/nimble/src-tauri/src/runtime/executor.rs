use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;

use super::action::{Action, AppId, CommandMode, CommandSpec, Platform, Target, under_home};
use super::config::home_folder;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum RunOutcome {
    HandedOff,
    Exited {
        code: Option<i32>,
        stdout: String,
        stderr: String,
        truncated: bool,
    },
    TimedOut {
        output: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunError {
    Unavailable(Platform),
    Invalid(String),
    Failed(String),
}

impl std::fmt::Display for RunError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unavailable(p) => write!(f, "This action isn’t set up on {p}."),
            Self::Invalid(e) => write!(f, "{e}"),
            Self::Failed(e) => write!(f, "The action could not start: {e}"),
        }
    }
}

pub trait Launcher {
    fn spawn_detached(&self, program: &str, args: &[String]) -> Result<(), String>;

    fn pause(&self, gap: Duration) {
        thread::sleep(gap);
    }
}

pub struct SystemLauncher;

pub const OPENER_GRACE: Duration = Duration::from_millis(1500);

impl Launcher for SystemLauncher {
    fn spawn_detached(&self, program: &str, args: &[String]) -> Result<(), String> {
        spawn_watched(program, args, OPENER_GRACE).map(|_| ())
    }
}

pub fn spawn_watched(program: &str, args: &[String], grace: Duration) -> Result<u32, String> {
    #[cfg(target_os = "windows")]
    let current = crate::workspace::current_program(program, args);
    #[cfg(target_os = "windows")]
    let program = current.as_deref().unwrap_or(program);
    #[cfg(target_os = "windows")]
    if let Some(path) = super::app_launch::locate(program) {
        return super::app_launch::open(&path, args, grace);
    }
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("{program}: {e}"))?;
    let id = child.id();
    let deadline = Instant::now() + grace;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                return match status.code() {
                    Some(code) if code != 0 && reports_failure_by_exit(program) => {
                        Err(exit_problem(program, code))
                    }
                    _ => Ok(id),
                };
            }
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(20)),
            Ok(None) | Err(_) => {
                thread::spawn(move || {
                    let _ = child.wait();
                });
                return Ok(id);
            }
        }
    }
}

pub(super) fn reports_failure_by_exit(program: &str) -> bool {
    let file = program.rsplit(['\\', '/']).next().unwrap_or(program);
    !file.eq_ignore_ascii_case("explorer.exe")
}

pub fn exit_problem(program: &str, code: i32) -> String {
    let reason = match (program, code) {
        ("xdg-open", 1) => "the link or path was not understood",
        ("xdg-open", 2) => "the file or folder does not exist",
        ("xdg-open", 3) => "no app is set up to open it",
        ("xdg-open", 4) => "the app that opens it failed",
        ("gtk-launch", _) => "no app has that desktop entry ID",
        _ => "",
    };
    if reason.is_empty() {
        format!("{program} exited with code {code}")
    } else {
        format!("{reason} ({program} exited with code {code})")
    }
}

fn with_folder(mut args: Vec<String>, folder: &Option<String>) -> Vec<String> {
    args.extend(folder.clone());
    args
}

fn open_args(flags: &[&str], id: &str, folder: &Option<String>, args: &[String]) -> Vec<String> {
    let mut all: Vec<String> = flags.iter().map(|flag| flag.to_string()).collect();
    all.push(id.into());
    all.extend(folder.clone());
    if !args.is_empty() {
        all.push("--args".into());
        all.extend_from_slice(args);
    }
    all
}

pub fn opener(platform: Platform, target: &Target) -> Option<(String, Vec<String>)> {
    let s = |v: &str| v.to_string();
    match (platform, target) {
        (
            Platform::Macos,
            Target::App {
                app: AppId::BundleId { id },
                folder,
                args,
            },
        ) => Some((s("open"), open_args(&["-b"], id, folder, args))),
        (Platform::Macos, Target::Folder { path: v } | Target::Url { url: v }) => {
            Some((s("open"), vec![v.clone()]))
        }
        (
            Platform::Windows,
            Target::App {
                app: AppId::Exe { path },
                folder,
                args,
            },
        ) => Some((path.clone(), with_folder(args.clone(), folder))),
        (
            Platform::Windows,
            Target::App {
                app: AppId::Aumid { id },
                ..
            },
        ) => Some((s("explorer.exe"), vec![format!("shell:AppsFolder\\{id}")])),
        (Platform::Windows, Target::Folder { path }) => {
            Some((s("explorer.exe"), vec![path.clone()]))
        }
        (Platform::Windows, Target::Url { url }) => Some((
            s("rundll32.exe"),
            vec![s("url.dll,FileProtocolHandler"), url.clone()],
        )),
        (
            Platform::Linux,
            Target::App {
                app: AppId::DesktopId { id },
                folder,
                ..
            },
        ) => {
            let id = id.strip_suffix(".desktop").unwrap_or(id);
            Some((s("gtk-launch"), with_folder(vec![id.to_string()], folder)))
        }
        (Platform::Linux, Target::Folder { path: v } | Target::Url { url: v }) => {
            Some((s("xdg-open"), vec![v.clone()]))
        }
        _ => None,
    }
}

pub fn opener_background(platform: Platform, target: &Target) -> Option<(String, Vec<String>)> {
    match (platform, target) {
        (
            Platform::Macos,
            Target::App {
                app: AppId::BundleId { id },
                folder,
                args,
            },
        ) => Some(("open".into(), open_args(&["-g", "-b"], id, folder, args))),
        _ => opener(platform, target),
    }
}

pub fn run(
    action: &Action,
    platform: Platform,
    launcher: &dyn Launcher,
) -> Result<RunOutcome, RunError> {
    run_with(action, platform, launcher, opener)
}

pub fn run_background(
    action: &Action,
    platform: Platform,
    launcher: &dyn Launcher,
) -> Result<RunOutcome, RunError> {
    run_with(action, platform, launcher, opener_background)
}

pub const MISSING_FOLDER: &str = "The folder could not be found or opened.";
const NOT_INSTALLED: &str = "The app isn’t installed.";

pub fn in_home(folder: &str) -> PathBuf {
    home_folder().map_or_else(|| folder.into(), |home| under_home(folder, &home).into())
}

pub fn usable_folder(folder: &str) -> bool {
    let path = in_home(folder);
    path.is_absolute() && path.is_dir()
}

type Opener = fn(Platform, &Target) -> Option<(String, Vec<String>)>;

fn run_with(
    action: &Action,
    platform: Platform,
    launcher: &dyn Launcher,
    resolve_opener: Opener,
) -> Result<RunOutcome, RunError> {
    let target = &action
        .targets
        .for_platform(platform)
        .with_home(home_folder().as_deref());
    target
        .validate(platform)
        .map_err(|e| RunError::Invalid(e.to_string()))?;
    if let Some(folder) = target.app_folder()
        && !usable_folder(folder)
    {
        return Err(RunError::Failed(MISSING_FOLDER.into()));
    }
    match target {
        Target::Unavailable => Err(RunError::Unavailable(platform)),
        Target::Command { command } => run_command(command, platform),
        Target::Urls { urls } => open_in_order(urls, platform, launcher),
        other => {
            let (program, args) = resolve_opener(platform, other)
                .ok_or_else(|| RunError::Invalid("That target does not work here.".into()))?;
            launcher
                .spawn_detached(&program, &args)
                .map(|()| RunOutcome::HandedOff)
                .map_err(|error| RunError::Failed(gone(other).map_or(error, str::to_owned)))
        }
    }
}

fn gone(target: &Target) -> Option<&'static str> {
    match target {
        Target::App { app, .. } => {
            (crate::workspace::check_apps(std::slice::from_ref(app)).first() == Some(&false))
                .then_some(NOT_INSTALLED)
        }
        Target::Folder { path } => (!in_home(path).exists()).then_some(MISSING_FOLDER),
        _ => None,
    }
}

pub const LINK_GAP: Duration = Duration::from_millis(250);

fn open_in_order(
    urls: &[String],
    platform: Platform,
    launcher: &dyn Launcher,
) -> Result<RunOutcome, RunError> {
    if platform == Platform::Macos {
        return launcher
            .spawn_detached("open", urls)
            .map(|()| RunOutcome::HandedOff)
            .map_err(RunError::Failed);
    }
    for (index, url) in urls.iter().enumerate() {
        if index > 0 {
            launcher.pause(LINK_GAP);
        }
        let (program, args) = opener(platform, &Target::Url { url: url.clone() })
            .ok_or_else(|| RunError::Invalid("That target does not work here.".into()))?;
        launcher
            .spawn_detached(&program, &args)
            .map_err(RunError::Failed)?;
    }
    Ok(RunOutcome::HandedOff)
}

struct Output {
    kept: Arc<Mutex<(Vec<u8>, bool)>>,
    ended: mpsc::Receiver<()>,
}

impl Output {
    #[cfg(unix)]
    fn still_open(&self) -> bool {
        self.ended.try_recv() == Err(mpsc::TryRecvError::Empty)
    }

    fn after(&self, wait: Duration) -> (String, bool) {
        let _ = self.ended.recv_timeout(wait);
        let kept = self.kept.lock().unwrap();
        (String::from_utf8_lossy(&kept.0).into_owned(), kept.1)
    }
}

fn read_bounded(mut stream: impl Read + Send + 'static, limit: usize) -> Output {
    let (ending, ended) = mpsc::channel::<()>();
    let kept = Arc::new(Mutex::new((Vec::new(), false)));
    let shared = kept.clone();
    thread::spawn(move || {
        let _ending = ending;
        let mut buffer = [0u8; 8192];
        while let Ok(n) = stream.read(&mut buffer) {
            if n == 0 {
                break;
            }
            let mut held = shared.lock().unwrap();
            let room = limit.saturating_sub(held.0.len());
            held.0.extend_from_slice(&buffer[..n.min(room)]);
            held.1 |= n > room;
        }
    });
    Output { kept, ended }
}

#[cfg(unix)]
fn keep_reading_after_nimble_quits(stream: std::os::fd::OwnedFd) {
    use std::os::unix::process::CommandExt;

    let reader = Command::new("cat")
        .current_dir("/")
        .stdin(Stdio::from(stream))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn();
    match reader {
        Ok(mut reader) => {
            thread::spawn(move || {
                let _ = reader.wait();
            });
        }
        Err(error) => eprintln!("Nimble could not keep reading a background command: {error}"),
    }
}

const DRAIN_AFTER_EXIT: Duration = Duration::from_millis(250);

fn script_for_cmd<'a>(program: &str, args: &'a [String]) -> Option<&'a str> {
    let file = program.rsplit(['\\', '/']).next().unwrap_or(program);
    match args {
        [flag, script]
            if flag.eq_ignore_ascii_case("/c")
                && ["cmd", "cmd.exe"]
                    .iter()
                    .any(|name| file.eq_ignore_ascii_case(name)) =>
        {
            Some(script)
        }
        _ => None,
    }
}

#[cfg(target_os = "windows")]
fn windows_shell(program: &str, script: &str) -> Command {
    use std::os::windows::process::CommandExt;

    let extensions = std::env::var("PATHEXT").unwrap_or_default();
    let script = super::cmd_script::with_quoted_program(script, &extensions);
    let mut command = Command::new(program);
    command.raw_arg(format!("/C \"{script}\""));
    command
}

#[cfg(not(target_os = "windows"))]
fn windows_shell(program: &str, script: &str) -> Command {
    let mut command = Command::new(program);
    command.args(["/C", script]);
    command
}

#[cfg(target_os = "windows")]
fn hide_console(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    use windows::Win32::System::Threading::CREATE_NO_WINDOW;

    command.creation_flags(CREATE_NO_WINDOW.0);
}

#[cfg(not(target_os = "windows"))]
fn hide_console(_: &mut Command) {}

pub fn run_command(spec: &CommandSpec, platform: Platform) -> Result<RunOutcome, RunError> {
    let folder = spec.cwd.as_deref().filter(|c| !c.is_empty()).map(in_home);
    if folder.as_ref().is_some_and(|folder| !folder.is_dir()) {
        return Err(RunError::Failed(MISSING_FOLDER.into()));
    }
    let not_started = |e: std::io::Error| {
        RunError::Failed(match &spec.mode {
            CommandMode::Argv { program, .. } => format!("{program}: {e}"),
            CommandMode::Shell { .. } => e.to_string(),
        })
    };
    #[cfg(unix)]
    let search = command_search_path(
        std::env::var_os("PATH").as_deref(),
        std::env::var_os("HOME").as_deref(),
    );
    #[cfg(target_os = "macos")]
    let named = |program: &str| {
        let own = spec.env.iter().rfind(|var| var.name == "PATH");
        let search = own.map_or(search.as_os_str(), |var| var.value.as_ref());
        command_without_fork(program, search, folder.as_deref()).map_err(not_started)
    };
    #[cfg(not(target_os = "macos"))]
    let named = |program: &str| Ok::<_, RunError>(Command::new(program));
    let mut command = match &spec.mode {
        CommandMode::Argv { program, args } => {
            if platform == Platform::Windows
                && let Some(script) = script_for_cmd(program, args)
            {
                windows_shell(program, script)
            } else {
                let mut c = named(program)?;
                c.args(args);
                c
            }
        }
        CommandMode::Shell { script } if platform == Platform::Windows => {
            windows_shell("cmd", script)
        }
        CommandMode::Shell { script } => {
            let mut c = named("sh")?;
            c.args(["-c", script]);
            c
        }
    };
    if let Some(folder) = &folder {
        command.current_dir(folder);
    }
    #[cfg(unix)]
    command.env("PATH", &search);
    #[cfg(target_os = "macos")]
    if lacks_text_encoding(|name| std::env::var_os(name), &spec.env) {
        command.env("LC_CTYPE", "en_US.UTF-8");
    }
    for var in &spec.env {
        command.env(&var.name, &var.value);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    hide_console(&mut command);
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(not_started)?;
    let stdout = child.stdout.take().expect("piped");
    let stderr = child.stderr.take().expect("piped");
    #[cfg(unix)]
    let streams = {
        use std::os::fd::AsFd;
        [
            stdout.as_fd().try_clone_to_owned(),
            stderr.as_fd().try_clone_to_owned(),
        ]
    };
    let stdout = read_bounded(stdout, spec.max_output_bytes);
    let stderr = read_bounded(stderr, spec.max_output_bytes);
    let deadline = Instant::now() + Duration::from_millis(spec.timeout_ms);
    let status = loop {
        match child
            .try_wait()
            .map_err(|e| RunError::Failed(e.to_string()))?
        {
            Some(status) => break status,
            None if Instant::now() >= deadline => {
                kill_tree(&mut child);
                let (out, _) = stdout.after(DRAIN_AFTER_EXIT);
                let (err, _) = stderr.after(DRAIN_AFTER_EXIT);
                let output = if err.trim().is_empty() { out } else { err };
                return Ok(RunOutcome::TimedOut { output });
            }
            None => thread::sleep(Duration::from_millis(10)),
        }
    };
    let drained = Instant::now() + DRAIN_AFTER_EXIT;
    let collect = |output: &Output| {
        let left = deadline
            .min(drained)
            .saturating_duration_since(Instant::now());
        output.after(left)
    };
    let (out, out_cut) = collect(&stdout);
    let (err, err_cut) = collect(&stderr);
    #[cfg(unix)]
    for (output, stream) in [stdout, stderr].iter().zip(streams) {
        if output.still_open()
            && let Ok(stream) = stream
        {
            keep_reading_after_nimble_quits(stream);
        }
    }
    Ok(RunOutcome::Exited {
        code: status.code(),
        stdout: out,
        stderr: err,
        truncated: out_cut || err_cut,
    })
}

#[cfg(target_os = "macos")]
fn lacks_text_encoding(
    inherited: impl Fn(&str) -> Option<std::ffi::OsString>,
    own: &[super::action::EnvVar],
) -> bool {
    !["LC_ALL", "LC_CTYPE", "LANG"].iter().any(|name| {
        inherited(name).is_some_and(|value| !value.is_empty())
            || own.iter().any(|var| var.name == *name)
    })
}

#[cfg(unix)]
const TOOL_FOLDERS: &[&str] = &[
    "/opt/homebrew/bin",
    "/opt/homebrew/sbin",
    "/usr/local/bin",
    "/usr/local/sbin",
    "/opt/local/bin",
    "/home/linuxbrew/.linuxbrew/bin",
    "~/.local/bin",
    "~/.cargo/bin",
    "~/.nix-profile/bin",
    "/nix/var/nix/profiles/default/bin",
    "/run/current-system/sw/bin",
    "/snap/bin",
];

#[cfg(unix)]
pub fn command_search_path(
    inherited: Option<&std::ffi::OsStr>,
    home: Option<&std::ffi::OsStr>,
) -> std::ffi::OsString {
    use std::path::PathBuf;
    let mut folders: Vec<PathBuf> = inherited
        .map(|p| std::env::split_paths(p).collect())
        .unwrap_or_default();
    for folder in TOOL_FOLDERS {
        let path = match (folder.strip_prefix("~/"), home) {
            (Some(rest), Some(home)) if !home.is_empty() => PathBuf::from(home).join(rest),
            (Some(_), _) => continue,
            (None, _) => PathBuf::from(folder),
        };
        if !folders.contains(&path) {
            folders.push(path);
        }
    }
    std::env::join_paths(folders).unwrap_or_else(|_| inherited.unwrap_or_default().to_owned())
}

#[cfg(target_os = "macos")]
pub fn command_without_fork(
    program: &str,
    search: &std::ffi::OsStr,
    folder: Option<&std::path::Path>,
) -> std::io::Result<Command> {
    use std::os::unix::{fs::PermissionsExt, process::CommandExt};

    let base = std::path::absolute(folder.unwrap_or(".".as_ref()))?;
    let path = if program.contains('/') {
        base.join(program)
    } else {
        let mut files = std::env::split_paths(search)
            .map(|folder| base.join(folder).join(program))
            .filter_map(|file| Some((file.metadata().ok().filter(|found| found.is_file())?, file)))
            .peekable();
        let first = files.peek().map(|(_, file)| file.clone());
        files
            .find(|(found, _)| found.permissions().mode() & 0o111 != 0)
            .map(|(_, file)| file)
            .or(first)
            .ok_or_else(|| std::io::Error::from_raw_os_error(libc::ENOENT))?
    };
    let mut command = Command::new(path);
    command.arg0(program);
    Ok(command)
}

fn kill_tree(child: &mut std::process::Child) {
    #[cfg(unix)]
    {
        let _ = Command::new("kill")
            .args(["-KILL", "--", &format!("-{}", child.id())])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    #[cfg(windows)]
    {
        let mut stop = Command::new("taskkill");
        stop.args(["/T", "/F", "/PID", &child.id().to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        hide_console(&mut stop);
        let _ = stop.status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

pub fn preflight(action: &Action, platform: Platform) -> Result<(), RunError> {
    let target = action.targets.for_platform(platform);
    target
        .validate(platform)
        .map_err(|e| RunError::Invalid(e.to_string()))?;
    match target {
        Target::Unavailable => Err(RunError::Unavailable(platform)),
        _ => Ok(()),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::runtime::action::PlatformTargets;
    use std::cell::RefCell;

    #[derive(Default)]
    struct FakeLauncher(RefCell<Vec<(String, Vec<String>)>>, RefCell<usize>);

    impl Launcher for FakeLauncher {
        fn spawn_detached(&self, program: &str, args: &[String]) -> Result<(), String> {
            self.0.borrow_mut().push((program.into(), args.to_vec()));
            Ok(())
        }

        fn pause(&self, _: Duration) {
            *self.1.borrow_mut() += 1;
        }
    }

    fn action(linux: Target) -> Action {
        Action {
            id: "a".into(),
            label: "A".into(),
            targets: PlatformTargets {
                linux,
                ..PlatformTargets::default()
            },
        }
    }

    fn shell(script: &str) -> CommandSpec {
        CommandSpec {
            mode: CommandMode::Shell {
                script: script.into(),
            },
            cwd: None,
            env: vec![],
            timeout_ms: 5000,
            max_output_bytes: 4,
        }
    }

    #[test]
    fn urls_are_handed_over_unchanged() {
        let url = "raycast://extensions/x?arguments=%7B%7D";
        let launcher = FakeLauncher::default();
        let outcome = run(
            &action(Target::Url { url: url.into() }),
            Platform::Linux,
            &launcher,
        );
        assert_eq!(outcome, Ok(RunOutcome::HandedOff));
        assert_eq!(
            launcher.0.borrow()[0],
            ("xdg-open".into(), vec![url.into()])
        );
        let (_, args) = opener(Platform::Windows, &Target::Url { url: url.into() }).unwrap();
        assert_eq!(args[1], url);
    }

    #[test]
    fn links_open_in_their_order() {
        let urls = vec![
            "https://a.example".to_string(),
            "raycast://x?y=%7B%7D".into(),
        ];
        let launcher = FakeLauncher::default();
        let links = Target::Urls { urls: urls.clone() };
        let everywhere = Action {
            targets: PlatformTargets {
                windows: links.clone(),
                macos: links.clone(),
                linux: links,
            },
            ..action(Target::Unavailable)
        };
        let run_on = |platform| run(&everywhere, platform, &launcher);
        assert_eq!(run_on(Platform::Macos), Ok(RunOutcome::HandedOff));
        assert_eq!(launcher.0.borrow()[0], ("open".into(), urls.clone()));
        assert_eq!(run_on(Platform::Linux), Ok(RunOutcome::HandedOff));
        assert_eq!(
            launcher.0.borrow()[1..],
            [
                ("xdg-open".to_string(), vec![urls[0].clone()]),
                ("xdg-open".to_string(), vec![urls[1].clone()]),
            ]
        );
        assert_eq!(*launcher.1.borrow(), 1);
    }

    #[test]
    fn unavailable_targets_say_so() {
        let result = run(
            &action(Target::Unavailable),
            Platform::Linux,
            &FakeLauncher::default(),
        );
        assert_eq!(result, Err(RunError::Unavailable(Platform::Linux)));
    }

    #[test]
    fn apps_use_the_platform_id() {
        let app = Target::App {
            app: AppId::BundleId {
                id: "com.apple.Notes".into(),
            },
            folder: None,
            args: Vec::new(),
        };
        assert_eq!(
            opener(Platform::Macos, &app),
            Some(("open".into(), vec!["-b".into(), "com.apple.Notes".into()]))
        );
        let desktop = Target::App {
            app: AppId::DesktopId {
                id: "org.gnome.Nautilus.desktop".into(),
            },
            folder: None,
            args: Vec::new(),
        };
        assert_eq!(
            opener(Platform::Linux, &desktop).unwrap().1,
            vec!["org.gnome.Nautilus".to_string()]
        );
        let aumid = Target::App {
            app: AppId::Aumid {
                id: "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App".into(),
            },
            folder: None,
            args: Vec::new(),
        };
        assert_eq!(opener(Platform::Windows, &aumid).unwrap().0, "explorer.exe");
    }

    #[cfg(unix)]
    #[test]
    fn commands_run_with_bounds_cwd_and_env() {
        let dir = tempfile::tempdir().unwrap();
        let mut spec = shell("printf \"$NIMBLE_TEST-$(basename \"$PWD\")\"");
        spec.cwd = Some(dir.path().display().to_string());
        spec.env.push(crate::runtime::action::EnvVar {
            name: "NIMBLE_TEST".into(),
            value: "hello".into(),
        });
        spec.max_output_bytes = 5;
        let outcome = run(
            &action(Target::Command { command: spec }),
            Platform::Linux,
            &FakeLauncher::default(),
        )
        .unwrap();
        assert_eq!(
            outcome,
            RunOutcome::Exited {
                code: Some(0),
                stdout: "hello".into(),
                stderr: String::new(),
                truncated: true,
            }
        );
    }

    #[test]
    fn a_leading_tilde_is_the_home_folder() {
        let home = crate::runtime::config::home_folder().expect("tests run with a home folder");
        let launcher = FakeLauncher::default();
        let app = action(Target::App {
            app: AppId::DesktopId {
                id: "code.desktop".into(),
            },
            folder: Some("~".into()),
            args: Vec::new(),
        });
        run(&app, Platform::Linux, &launcher).unwrap();
        let folder = action(Target::Folder {
            path: "~/Projects/site".into(),
        });
        run(&folder, Platform::Linux, &launcher).unwrap();
        let named = action(Target::Folder {
            path: "/srv/~backup".into(),
        });
        run(&named, Platform::Linux, &launcher).unwrap();
        let project = home.join("Projects").join("site").display().to_string();
        assert_eq!(
            *launcher.0.borrow(),
            [
                (
                    "gtk-launch".to_owned(),
                    vec!["code".to_owned(), home.display().to_string()]
                ),
                ("xdg-open".to_owned(), vec![project]),
                ("xdg-open".to_owned(), vec!["/srv/~backup".to_owned()]),
            ]
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_command_can_run_in_the_home_folder() {
        let mut spec = shell("pwd");
        spec.max_output_bytes = 4096;
        spec.cwd = Some("~".into());
        let home = std::fs::canonicalize(crate::runtime::config::home_folder().unwrap()).unwrap();
        let outcome = run(
            &action(Target::Command { command: spec }),
            Platform::Linux,
            &FakeLauncher::default(),
        )
        .unwrap();
        let RunOutcome::Exited { stdout, .. } = outcome else {
            panic!("the command exits");
        };
        assert_eq!(std::fs::canonicalize(stdout.trim()).unwrap(), home);
    }

    #[cfg(windows)]
    #[test]
    fn windows_commands_keep_their_quotes() {
        let dir = tempfile::tempdir().unwrap();
        let tools = dir.path().join("my tools");
        std::fs::create_dir(&tools).unwrap();
        let tool = tools.join("hello.cmd");
        std::fs::write(&tool, "@echo hello\r\n").unwrap();
        let tool = tool.display();
        let folder = dir.path().display();
        let scripts = [
            (format!("{tool}"), "hello"),
            (format!("\"{tool}\""), "hello"),
            (format!("{tool} \"a b\" c"), "hello"),
            (format!("\"{tool}\" && echo \"a b\""), "hello\r\n\"a b\""),
            ("echo one&echo two".into(), "one\r\ntwo"),
            ("echo one ^& two".into(), "one & two"),
            ("echo %NIMBLE_TEST%".into(), "50%"),
            (format!("cd /d {folder}\\my tools\\&& .\\hello"), "hello"),
            (
                format!("cd /d \"{folder}\\my tools\\\"&& .\\hello"),
                "hello",
            ),
        ];
        for (script, output) in scripts {
            let modes = [
                CommandMode::Shell {
                    script: script.clone(),
                },
                CommandMode::Argv {
                    program: "cmd".into(),
                    args: vec!["/C".into(), script.clone()],
                },
            ];
            for mode in modes {
                let mut spec = CommandSpec {
                    mode,
                    max_output_bytes: 4096,
                    timeout_ms: 60_000,
                    ..shell("")
                };
                spec.env.push(crate::runtime::action::EnvVar {
                    name: "NIMBLE_TEST".into(),
                    value: "50%".into(),
                });
                assert_eq!(
                    run_command(&spec, Platform::Windows),
                    Ok(RunOutcome::Exited {
                        code: Some(0),
                        stdout: format!("{output}\r\n"),
                        stderr: String::new(),
                        truncated: false,
                    }),
                    "{script}"
                );
            }
        }
    }

    #[cfg(windows)]
    #[test]
    fn stopping_a_command_that_runs_too_long_shows_no_console_window() {
        use std::os::windows::process::CommandExt;
        use windows::Win32::Foundation::{HWND, LPARAM};
        use windows::Win32::System::Threading::DETACHED_PROCESS;
        use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, IsWindowVisible};
        use windows::core::BOOL;

        unsafe extern "system" fn visible_console(window: HWND, data: LPARAM) -> BOOL {
            let seen = unsafe { &mut *(data.0 as *mut bool) };
            *seen |= unsafe { IsWindowVisible(window) }.as_bool()
                && crate::win32_window::class_name(window) == "ConsoleWindowClass"
                && crate::win32_window::cached_title(window, &mut [0; 512]).contains("taskkill");
            true.into()
        }

        const WITHOUT_CONSOLE: &str = "NIMBLE_TEST_STOP_WITHOUT_CONSOLE";
        if std::env::var_os(WITHOUT_CONSOLE).is_none() {
            let name = "runtime::executor::tests::\
                stopping_a_command_that_runs_too_long_shows_no_console_window";
            let output = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", name, "--nocapture"])
                .env(WITHOUT_CONSOLE, "1")
                .creation_flags(DETACHED_PROCESS.0)
                .output()
                .unwrap();
            let text = String::from_utf8_lossy(&output.stdout);
            assert!(output.status.success(), "{text}");
            assert!(text.contains("1 passed"), "{text}");
            return;
        }
        let (stopped, done) = mpsc::channel();
        let watcher = thread::spawn(move || {
            let mut seen = false;
            while done.try_recv() == Err(mpsc::TryRecvError::Empty) {
                let _ =
                    unsafe { EnumWindows(Some(visible_console), LPARAM(&raw mut seen as isize)) };
                thread::sleep(Duration::from_millis(1));
            }
            seen
        });
        let spec = CommandSpec {
            timeout_ms: 500,
            ..shell("powershell -NoProfile -Command Start-Sleep 60")
        };
        let started = Instant::now();
        assert_eq!(
            run_command(&spec, Platform::Windows),
            Ok(RunOutcome::TimedOut {
                output: String::new()
            })
        );
        assert!(started.elapsed() < Duration::from_secs(30));
        stopped.send(()).unwrap();
        assert!(!watcher.join().unwrap());
    }

    #[cfg(windows)]
    #[test]
    fn windows_commands_open_no_console_window() {
        use std::os::windows::process::CommandExt;
        use windows::Win32::System::Threading::DETACHED_PROCESS;

        const WITHOUT_CONSOLE: &str = "NIMBLE_TEST_WITHOUT_CONSOLE";
        if std::env::var_os(WITHOUT_CONSOLE).is_none() {
            let name = "runtime::executor::tests::windows_commands_open_no_console_window";
            let output = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", name, "--nocapture"])
                .env(WITHOUT_CONSOLE, "1")
                .creation_flags(DETACHED_PROCESS.0)
                .output()
                .unwrap();
            let text = String::from_utf8_lossy(&output.stdout);
            assert!(output.status.success(), "{text}");
            assert!(text.contains("1 passed"), "{text}");
            return;
        }
        let find = "Add-Type -Name W -Namespace N -MemberDefinition \
            '[DllImport(\"kernel32.dll\")]public static extern IntPtr GetConsoleWindow();'; \
            [N.W]::GetConsoleWindow().ToInt64()";
        let spec = CommandSpec {
            mode: CommandMode::Argv {
                program: "powershell.exe".into(),
                args: vec!["-NoProfile".into(), "-Command".into(), find.into()],
            },
            timeout_ms: 60_000,
            max_output_bytes: 4096,
            ..shell("")
        };
        let RunOutcome::Exited { stdout, stderr, .. } =
            run_command(&spec, Platform::Windows).unwrap()
        else {
            panic!("the command did not finish");
        };
        assert_eq!(stdout.trim(), "0", "{stderr}");
    }

    #[cfg(unix)]
    #[test]
    fn background_children_cannot_outlive_the_timeout() {
        let mut spec = shell("sleep 5 & echo started");
        spec.timeout_ms = 300;
        let started = Instant::now();
        let outcome = run_command(&spec, Platform::Linux).unwrap();
        assert!(started.elapsed() < Duration::from_secs(3));
        assert!(matches!(outcome, RunOutcome::Exited { code: Some(0), .. }));
    }

    #[cfg(unix)]
    #[test]
    fn a_failure_keeps_its_output_while_a_background_child_runs_on() {
        let outcome =
            run_command(&shell("sleep 5 & echo bad >&2; exit 3"), Platform::Linux).unwrap();
        assert_eq!(
            outcome,
            RunOutcome::Exited {
                code: Some(3),
                stdout: String::new(),
                stderr: "bad\n".into(),
                truncated: false,
            }
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_command_that_runs_out_of_time_keeps_what_it_said() {
        let mut spec = shell("echo up; sleep 5");
        spec.timeout_ms = 300;
        assert_eq!(
            run_command(&spec, Platform::Linux).unwrap(),
            RunOutcome::TimedOut {
                output: "up\n".into()
            }
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_missing_folder_or_program_says_which_is_missing() {
        let folder = tempfile::tempdir().unwrap();
        let mut spec = shell("true");
        spec.cwd = Some(folder.path().join("gone").to_string_lossy().into());
        assert_eq!(
            run_command(&spec, Platform::Linux),
            Err(RunError::Failed(MISSING_FOLDER.into()))
        );
        let spec = CommandSpec {
            mode: CommandMode::Argv {
                program: "no-such-program".into(),
                args: Vec::new(),
            },
            ..shell("")
        };
        let error = run_command(&spec, Platform::Linux).unwrap_err().to_string();
        assert!(error.contains("no-such-program"), "{error}");
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn forks_during(run: impl FnOnce()) -> usize {
        use std::cell::Cell;
        thread_local!(static FORKS: Cell<usize> = const { Cell::new(0) });
        static COUNTING: std::sync::Once = std::sync::Once::new();
        unsafe extern "C" fn count() {
            FORKS.set(FORKS.get() + 1);
        }
        COUNTING.call_once(|| {
            assert_eq!(unsafe { libc::pthread_atfork(Some(count), None, None) }, 0);
        });
        let before = FORKS.get();
        run();
        FORKS.get() - before
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_command_never_forks_nimble_because_macos_can_kill_the_copy_before_it_starts() {
        use std::os::unix::fs::PermissionsExt;

        let folder = tempfile::tempdir().unwrap();
        let tools = folder.path().join("tools");
        std::fs::create_dir(&tools).unwrap();
        for (name, script, mode) in [
            ("plain", "echo plain", 0o755),
            ("named", "#!/bin/sh\necho named", 0o755),
            ("locked", "#!/bin/sh\necho locked", 0o644),
        ] {
            let file = tools.join(name);
            std::fs::write(&file, script).unwrap();
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(mode)).unwrap();
        }
        let run = |program: &str, path: Option<&str>| {
            let spec = CommandSpec {
                mode: CommandMode::Argv {
                    program: program.into(),
                    args: Vec::new(),
                },
                cwd: Some(folder.path().to_string_lossy().into_owned()),
                env: path
                    .map(|path| crate::runtime::action::EnvVar {
                        name: "PATH".into(),
                        value: path.into(),
                    })
                    .into_iter()
                    .collect(),
                max_output_bytes: 64,
                ..shell("")
            };
            let mut outcome = None;
            let forks = forks_during(|| outcome = Some(run_command(&spec, Platform::Macos)));
            assert_eq!(forks, 0, "{program}");
            match outcome.unwrap() {
                Ok(RunOutcome::Exited { stdout, .. }) => stdout,
                other => format!("{other:?}"),
            }
        };
        let tools = tools.to_str().unwrap();
        assert_eq!(run("true", None), "");
        assert_eq!(run("named", Some(tools)), "named\n");
        assert_eq!(run("named", Some("missing:tools")), "named\n");
        assert_eq!(run("tools/named", None), "named\n");
        assert_eq!(run("plain", Some(&format!("{tools}:/bin"))), "plain\n");
        assert!(run("locked", Some(tools)).contains("locked: Permission denied"));
        assert!(run("nimble-no-such-program", None).contains("No such file or directory"));
        assert_eq!(
            forks_during(|| {
                let spec = CommandSpec {
                    max_output_bytes: 64,
                    ..shell("echo $0")
                };
                let outcome = run_command(&spec, Platform::Macos);
                assert!(
                    matches!(&outcome, Ok(RunOutcome::Exited { stdout, .. }) if stdout == "sh\n"),
                    "{outcome:?}"
                );
            }),
            0
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_background_child_holding_the_output_does_not_hold_the_run() {
        let mut spec = shell("sleep 5 & echo started");
        spec.timeout_ms = 60_000;
        let started = Instant::now();
        let outcome = run_command(&spec, Platform::Linux).unwrap();
        assert!(started.elapsed() < Duration::from_secs(2));
        let RunOutcome::Exited { code, .. } = outcome else {
            panic!("{outcome:?}");
        };
        assert_eq!(code, Some(0));
    }

    #[cfg(unix)]
    #[test]
    fn a_background_child_outlives_the_nimble_that_started_it() {
        const FOLDER: &str = "NIMBLE_TEST_BACKGROUND_CHILD";
        if let Some(folder) = std::env::var_os(FOLDER) {
            let mut spec = shell(
                "(while [ ! -e quit ]; do sleep 0.05; done; echo one; echo two >&2; echo three; touch survived) &",
            );
            spec.cwd = Some(folder.to_string_lossy().into_owned());
            run_command(&spec, Platform::Linux).unwrap();
            std::process::exit(0);
        }
        let folder = tempfile::tempdir().unwrap();
        let nimble = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "runtime::executor::tests::a_background_child_outlives_the_nimble_that_started_it",
            ])
            .env(FOLDER, folder.path())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap();
        assert!(nimble.success());
        std::fs::write(folder.path().join("quit"), "").unwrap();
        let survived = folder.path().join("survived");
        let deadline = Instant::now() + Duration::from_secs(5);
        while !survived.exists() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(20));
        }
        assert!(survived.exists(), "its first line of output ended it");
    }

    #[test]
    fn macos_can_ask_whether_a_command_may_control_another_app() {
        let entitlements = include_str!("../../Entitlements.plist");
        let info = include_str!("../../Info.plist");
        let allowed = entitlements
            .split_once("<key>com.apple.security.automation.apple-events</key>")
            .is_some_and(|(_, value)| value.trim_start().starts_with("<true/>"));
        assert!(allowed);
        assert!(info.contains("<key>NSAppleEventsUsageDescription</key>"));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_command_reads_and_writes_utf_8_when_nimble_has_no_text_encoding() {
        const CHILD: &str = "NIMBLE_TEST_TEXT_ENCODING";
        if std::env::var_os(CHILD).is_some() {
            let output = |command: &str, env: Vec<crate::runtime::action::EnvVar>| {
                let spec = CommandSpec {
                    env,
                    max_output_bytes: 64,
                    ..shell(command)
                };
                let Ok(RunOutcome::Exited { stdout, .. }) = run_command(&spec, Platform::Macos)
                else {
                    panic!("the command did not run");
                };
                stdout.trim().to_owned()
            };
            assert_eq!(output("locale charmap", Vec::new()), "UTF-8");
            assert_eq!(
                output("echo $LC_CTYPE", Vec::new()),
                "en_US.UTF-8",
                "a name other computers know"
            );
            let own = crate::runtime::action::EnvVar {
                name: "LANG".into(),
                value: "en_US.ISO8859-1".into(),
            };
            assert_eq!(output("locale charmap", vec![own]), "ISO8859-1");
            return;
        }
        let child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "runtime::executor::tests::a_command_reads_and_writes_utf_8_when_nimble_has_no_text_encoding",
            ])
            .env(CHILD, "1")
            .env_remove("LC_ALL")
            .env_remove("LC_CTYPE")
            .env_remove("LANG")
            .output()
            .unwrap();
        assert!(
            child.status.success(),
            "{}",
            String::from_utf8_lossy(&child.stdout)
        );
    }

    #[cfg(unix)]
    #[test]
    fn an_opener_that_fails_at_once_says_why() {
        let args = ["-c".to_string(), "exit 3".to_string()];
        let error = spawn_watched("sh", &args, Duration::from_secs(2)).unwrap_err();
        assert_eq!(error, "sh exited with code 3");
        assert_eq!(
            exit_problem("xdg-open", 3),
            "no app is set up to open it (xdg-open exited with code 3)"
        );
        assert!(exit_problem("gtk-launch", 1).starts_with("no app has that desktop entry ID"));
        let ok = ["-c".to_string(), "exit 0".to_string()];
        assert!(spawn_watched("sh", &ok, Duration::from_secs(2)).is_ok());
    }

    struct RefusingLauncher;

    impl Launcher for RefusingLauncher {
        fn spawn_detached(&self, program: &str, _: &[String]) -> Result<(), String> {
            Err(exit_problem(program, 1))
        }
    }

    #[test]
    fn an_app_or_folder_that_is_gone_is_named_instead_of_an_exit_code() {
        let refused = |target: Target| {
            let mut action = action(Target::Unavailable);
            action.targets.macos = target;
            run(&action, Platform::Macos, &RefusingLauncher)
                .unwrap_err()
                .to_string()
        };
        let app = |id: &str| Target::App {
            app: AppId::BundleId { id: id.into() },
            folder: None,
            args: Vec::new(),
        };
        assert_eq!(
            refused(app("app.nimble.never-installed")),
            "The action could not start: The app isn’t installed."
        );
        let gone = std::env::temp_dir().join("nimble-folder-that-is-gone");
        assert_eq!(
            refused(Target::Folder {
                path: gone.display().to_string()
            }),
            "The action could not start: The folder could not be found or opened."
        );
        #[cfg(target_os = "macos")]
        assert_eq!(
            refused(app("com.apple.finder")),
            "The action could not start: open exited with code 1"
        );
    }

    #[test]
    fn file_explorer_opens_even_though_it_exits_with_an_error() {
        for program in [
            "explorer.exe",
            "C:\\Windows\\explorer.exe",
            "C:/Windows/Explorer.EXE",
        ] {
            assert!(!reports_failure_by_exit(program), "{program}");
        }
        assert!(reports_failure_by_exit("C:\\Tools\\my-explorer.exe"));
    }

    #[cfg(windows)]
    #[test]
    fn a_shell_opened_as_an_app_stays_open_and_a_failing_one_says_why() {
        let shell = std::env::var("ComSpec").unwrap();
        for program in [shell.as_str(), "cmd.exe"] {
            let id = spawn_watched(program, &[], Duration::from_secs(1)).unwrap();
            let stopped = Command::new("taskkill")
                .args(["/F", "/PID", &id.to_string()])
                .output()
                .unwrap();
            assert!(
                stopped.status.success(),
                "{program} closed at once: {}",
                String::from_utf8_lossy(&stopped.stderr)
            );
        }
        let args = ["/C".to_string(), "exit 3".to_string()];
        assert_eq!(
            spawn_watched(&shell, &args, Duration::from_secs(10)),
            Err(format!("{shell} exited with code 3"))
        );
    }

    #[cfg(windows)]
    #[test]
    fn an_app_that_moved_to_a_new_version_folder_still_opens() {
        let dir = tempfile::tempdir().unwrap();
        let current = dir.path().join("app-1.0.10");
        std::fs::create_dir(&current).unwrap();
        std::fs::write(dir.path().join("Update.exe"), "").unwrap();
        let shell = std::env::var("ComSpec").unwrap();
        std::fs::copy(shell, current.join("Chat.exe")).unwrap();
        let saved = dir.path().join("app-1.0.9").join("Chat.exe");
        let args = ["/C".to_string(), "exit 3".to_string()];
        assert_eq!(
            spawn_watched(saved.to_str().unwrap(), &args, Duration::from_secs(20)),
            Err(format!(
                "{} exited with code 3",
                current.join("Chat.exe").display()
            ))
        );
    }

    #[cfg(windows)]
    #[test]
    fn an_argument_to_a_batch_app_cannot_run_a_second_command() {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path().join("code.cmd");
        let opened = dir.path().join("opened");
        std::fs::write(&app, "@echo opened> \"%~dp0opened\"\r\n").unwrap();
        let injected = dir.path().join("injected");
        let args = [format!("C:\\R&echo>{}", injected.display())];
        let run = spawn_watched(app.to_str().unwrap(), &args, Duration::from_secs(20));
        assert!(run.is_ok(), "{run:?}");
        assert!(opened.exists());
        assert!(!injected.exists());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn an_opener_still_running_is_reaped_when_it_exits() {
        let args = ["-c".to_string(), "sleep 0.3".to_string()];
        let id = spawn_watched("sh", &args, Duration::from_millis(20)).unwrap();
        let entry = format!("/proc/{id}");
        let gone = Instant::now() + Duration::from_secs(5);
        while std::path::Path::new(&entry).exists() {
            assert!(Instant::now() < gone, "the opener was never reaped");
            thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn preflight_refuses_what_cannot_run() {
        assert_eq!(
            preflight(&action(Target::Unavailable), Platform::Linux),
            Err(RunError::Unavailable(Platform::Linux))
        );
        assert_eq!(
            preflight(
                &action(Target::Command {
                    command: shell("ls")
                }),
                Platform::Linux
            ),
            Ok(())
        );
        assert_eq!(
            preflight(
                &action(Target::Url {
                    url: "https://example.com".into()
                }),
                Platform::Linux
            ),
            Ok(())
        );
    }

    #[cfg(unix)]
    #[test]
    fn commands_past_their_timeout_are_stopped() {
        let mut spec = shell("sleep 5");
        spec.timeout_ms = 50;
        assert_eq!(
            run_command(&spec, Platform::Linux),
            Ok(RunOutcome::TimedOut {
                output: String::new()
            })
        );
    }

    #[cfg(unix)]
    #[test]
    fn tool_folders_follow_the_inherited_path() {
        use std::ffi::OsStr;
        let path = command_search_path(
            Some(OsStr::new("/usr/bin:/bin:/usr/local/bin")),
            Some(OsStr::new("/home/me")),
        );
        let folders: Vec<_> = std::env::split_paths(&path).collect();
        assert_eq!(folders[0], std::path::Path::new("/usr/bin"));
        assert_eq!(folders[2], std::path::Path::new("/usr/local/bin"));
        assert_eq!(folders[3], std::path::Path::new("/opt/homebrew/bin"));
        assert!(folders.contains(&"/home/me/.local/bin".into()));
        let count = |f: &str| {
            folders
                .iter()
                .filter(|p| *p == std::path::Path::new(f))
                .count()
        };
        assert_eq!(count("/usr/local/bin"), 1);
    }

    #[cfg(unix)]
    #[test]
    fn home_folders_are_left_out_without_a_home() {
        let path = command_search_path(None, None);
        assert!(!path.to_string_lossy().contains('~'));
        assert!(path.to_string_lossy().contains("/opt/homebrew/bin"));
    }

    #[cfg(unix)]
    #[test]
    fn commands_find_tools_outside_the_system_path() {
        let spec = CommandSpec {
            max_output_bytes: 4096,
            ..shell("echo \"$PATH\"")
        };
        let Ok(RunOutcome::Exited { stdout, .. }) = run_command(&spec, Platform::Linux) else {
            panic!("the command did not run");
        };
        assert!(stdout.contains("/opt/homebrew/bin"), "{stdout}");
    }

    #[test]
    fn apps_take_a_folder_and_arguments_where_the_platform_can_pass_them() {
        let target = |app: &AppId, folder: bool, args: bool| Target::App {
            app: app.clone(),
            folder: folder.then(|| "/dev/a b".to_owned()),
            args: if args {
                vec!["--profile".into(), "My Work".into()]
            } else {
                Vec::new()
            },
        };
        let mac = AppId::BundleId { id: "code".into() };
        let windows = AppId::Exe {
            path: "C:\\Code.exe".into(),
        };
        let linux = AppId::DesktopId { id: "code".into() };
        let args = |platform, app: &AppId, folder, args| {
            opener(platform, &target(app, folder, args)).unwrap().1
        };
        for (folder, extra, mac_args, windows_args) in [
            (false, false, vec!["-b", "code"], vec![]),
            (
                true,
                false,
                vec!["-b", "code", "/dev/a b"],
                vec!["/dev/a b"],
            ),
            (
                false,
                true,
                vec!["-b", "code", "--args", "--profile", "My Work"],
                vec!["--profile", "My Work"],
            ),
            (
                true,
                true,
                vec!["-b", "code", "/dev/a b", "--args", "--profile", "My Work"],
                vec!["--profile", "My Work", "/dev/a b"],
            ),
        ] {
            assert_eq!(args(Platform::Macos, &mac, folder, extra), mac_args);
            assert_eq!(
                args(Platform::Windows, &windows, folder, extra),
                windows_args
            );
        }
        assert_eq!(
            args(Platform::Linux, &linux, true, false),
            ["code", "/dev/a b"]
        );
        assert!(
            target(&linux, false, true)
                .validate(Platform::Linux)
                .is_err()
        );
        let aumid = AppId::Aumid { id: "x!App".into() };
        assert!(
            target(&aumid, true, false)
                .validate(Platform::Windows)
                .is_err()
        );
        assert!(
            target(&aumid, false, true)
                .validate(Platform::Windows)
                .is_err()
        );
        assert!(
            target(&aumid, false, false)
                .validate(Platform::Windows)
                .is_ok()
        );
        let launcher = FakeLauncher::default();
        let missing = Target::App {
            app: linux,
            folder: Some("/no/such/folder".into()),
            args: Vec::new(),
        };
        assert_eq!(
            run(&action(missing), Platform::Linux, &launcher),
            Err(RunError::Failed(MISSING_FOLDER.into()))
        );
    }

    #[test]
    fn background_opener_uses_open_g_for_macos_bundles_and_preserves_other_targets() {
        let bundle = Target::App {
            app: AppId::BundleId {
                id: "com.example.App".into(),
            },
            folder: None,
            args: Vec::new(),
        };
        assert_eq!(
            opener_background(Platform::Macos, &bundle),
            Some((
                "open".into(),
                vec!["-g".into(), "-b".into(), "com.example.App".into()]
            ))
        );
        let url = Target::Url {
            url: "https://example.com".into(),
        };
        assert_eq!(
            opener_background(Platform::Macos, &url),
            opener(Platform::Macos, &url)
        );

        let launcher = FakeLauncher::default();
        let mac_action = Action {
            id: "bg".into(),
            label: "BG".into(),
            targets: PlatformTargets {
                macos: bundle,
                ..PlatformTargets::default()
            },
        };
        assert_eq!(
            run_background(&mac_action, Platform::Macos, &launcher),
            Ok(RunOutcome::HandedOff)
        );
        assert_eq!(
            launcher.0.borrow()[0],
            (
                "open".into(),
                vec!["-g".into(), "-b".into(), "com.example.App".into()]
            )
        );
    }
}
