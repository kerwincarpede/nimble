#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
fn main() {
    eprintln!("The desktop tests run on Linux X11, Windows and macOS.");
    std::process::exit(1);
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
mod cases;
#[cfg(target_os = "macos")]
#[path = "macos_cases.rs"]
mod cases;
#[cfg(target_os = "windows")]
mod changed;
#[cfg(any(target_os = "linux", target_os = "windows"))]
mod drag_cases;
#[cfg(target_os = "linux")]
mod gnome;
#[cfg(target_os = "linux")]
mod hyprland;
#[cfg(target_os = "linux")]
mod kwin;
#[cfg(target_os = "linux")]
mod login_start;
#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
mod resize_limits;
#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
mod scrolling;
#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
mod session;
#[cfg(target_os = "linux")]
mod sway;
#[cfg(target_os = "windows")]
#[path = "windows.rs"]
mod system;
#[cfg(target_os = "linux")]
#[path = "x11.rs"]
mod system;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod system;
#[cfg(target_os = "linux")]
mod tray;
#[cfg(target_os = "linux")]
mod watcher;
#[cfg(target_os = "linux")]
mod wayland;
#[cfg(target_os = "windows")]
mod windows_cases;

#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
fn main() {
    std::process::exit(runner::run());
}

#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
mod runner {
    use std::{
        fs,
        panic::AssertUnwindSafe,
        path::{Path, PathBuf},
        process::Command,
        sync::mpsc,
        time::{Duration, Instant},
    };

    use crate::{cases::CASES, session, system::System};

    #[cfg(target_os = "macos")]
    const CASE_LIMIT: Duration = Duration::from_secs(75);
    #[cfg(target_os = "windows")]
    const CASE_LIMIT: Duration = Duration::from_secs(30);
    #[cfg(target_os = "linux")]
    const CASE_LIMIT: Duration = Duration::from_secs(45);
    /// The light and dark bar and panel gallery relaunches the build for
    /// every layout, so it runs on its own with a longer limit.
    #[cfg(target_os = "macos")]
    const GALLERY_LIMIT: Duration = Duration::from_secs(300);
    const NOT_RUN: &str = "Not run, because an earlier case ran out of time.";

    struct Outcome {
        name: &'static str,
        result: Result<(), String>,
        seconds: f32,
        screenshot: Result<String, String>,
    }

    pub fn run() -> i32 {
        #[cfg(target_os = "macos")]
        if !(std::env::var("GITHUB_ACTIONS").as_deref() == Ok("true")
            && std::env::var("RUNNER_ENVIRONMENT").as_deref() == Ok("github-hosted"))
            && std::env::var("NIMBLE_MACOS_DESKTOP_VM").as_deref() != Ok("1")
        {
            eprintln!("Run these tests on a GitHub-hosted runner or in an isolated macOS VM.");
            return 1;
        }

        let mut args = std::env::args().skip(1);
        let filter = args.next().unwrap_or_default();
        #[cfg(target_os = "windows")]
        {
            let from_a_killed_run = crate::system::let_go();
            if let Err(error) = &from_a_killed_run {
                eprintln!("{error}");
            }
            if filter == "--put-back-settings" {
                return i32::from(from_a_killed_run.is_err());
            }
        }
        #[cfg(target_os = "macos")]
        if filter == "--observe-windows" {
            return end_desktop_command(crate::cases::observe_windows());
        } else if filter == "--capture-comparison" || filter == "--capture-gallery" {
            let (Some(binary), Some(output), None) = (args.next(), args.next(), args.next()) else {
                return end_desktop_command(Err(
                    "Supply the app binary and screenshot folder.".into()
                ));
            };
            let (result, _) = if filter == "--capture-gallery" {
                limited(GALLERY_LIMIT, move || {
                    crate::cases::capture_gallery(Path::new(&binary), Path::new(&output))
                })
            } else {
                limited(CASE_LIMIT, move || {
                    crate::cases::capture_comparison(Path::new(&binary), Path::new(&output))
                })
            };
            let (closed, leftovers) = session::close_everything();
            for leftover in &leftovers {
                eprintln!("{leftover}");
            }
            return end_desktop_command(result.and(closed).and_then(|()| {
                if leftovers.is_empty() {
                    Ok(())
                } else {
                    Err("Could not clean up the screenshot session.".into())
                }
            }));
        }
        // `--exact` runs only the cases named after it: test-desktop.mjs runs
        // the failed ones again with it.
        let exact: Option<Vec<String>> = (filter == "--exact").then(|| args.collect());
        let shard = match shard() {
            Ok(shard) => shard,
            Err(error) => {
                eprintln!("{error}");
                return 1;
            }
        };
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(3)
            .expect("the repository root");
        let folder = root.join(".playwright-mcp").join("desktop-tests");
        fs::create_dir_all(&folder).expect("a folder for the report");

        let mut leftovers = Vec::new();
        let mut outcomes = Vec::new();
        let mut stuck = false;
        #[cfg(target_os = "linux")]
        let cases = if crate::sway::active() {
            crate::sway::CASES.to_vec()
        } else if crate::kwin::active() {
            crate::kwin::cases()
        } else if crate::hyprland::active() {
            crate::hyprland::CASES.to_vec()
        } else if crate::gnome::active() {
            crate::gnome::cases()
        } else {
            CASES.to_vec()
        };
        #[cfg(not(target_os = "linux"))]
        let cases = CASES.to_vec();
        let chosen = cases
            .iter()
            .filter(|(name, _)| match &exact {
                Some(names) => names.iter().any(|exact| exact == name),
                None => name.contains(&filter),
            })
            .enumerate()
            .filter(|(index, _)| match (&exact, shard) {
                (None, Some((part, parts))) => index % parts == part - 1,
                _ => true,
            })
            .map(|(_, case)| case);
        for (name, case) in chosen {
            let outcome = if stuck {
                Outcome {
                    name,
                    result: Err(NOT_RUN.into()),
                    seconds: 0.0,
                    screenshot: Err("none".into()),
                }
            } else {
                let started = Instant::now();
                let (result, timed_out) = limited(CASE_LIMIT, *case);
                let seconds = started.elapsed().as_secs_f32();
                let screenshot = screenshot(&folder, name);
                #[cfg(target_os = "windows")]
                let result = result.and(crate::system::let_go());
                let (closed, left) = session::close_everything();
                let result = match (result, closed) {
                    (Err(error), Err(killed)) => Err(format!("{error} {killed}")),
                    (result, closed) => result.and(closed),
                };
                for leftover in left {
                    println!("{leftover}");
                    leftovers.push(leftover);
                }
                stuck = timed_out;
                Outcome {
                    name,
                    result,
                    seconds,
                    screenshot,
                }
            };
            match &outcome.result {
                Ok(()) => println!("pass  {name} ({:.1} s)", outcome.seconds),
                Err(error) => println!("FAIL  {name} ({:.1} s): {error}", outcome.seconds),
            }
            outcomes.push(outcome);
        }

        #[cfg(target_os = "windows")]
        let stuck_case_may_change_settings_again = stuck;
        #[cfg(target_os = "windows")]
        if stuck_case_may_change_settings_again && let Err(error) = crate::system::let_go() {
            eprintln!("{error}");
        }
        let passed = !outcomes.is_empty() && outcomes.iter().all(|outcome| outcome.result.is_ok());
        let path = folder.join("report.md");
        fs::write(&path, report(&outcomes, &leftovers, passed, &commit(root)))
            .expect("the report is written");
        println!("Report: {}", path.display());
        i32::from(!passed)
    }

    /// `NIMBLE_DESKTOP_SHARD=1/2` runs every second case, so jobs that run
    /// side by side share the suite.
    fn shard() -> Result<Option<(usize, usize)>, String> {
        let value = std::env::var("NIMBLE_DESKTOP_SHARD").unwrap_or_default();
        if value.is_empty() {
            return Ok(None);
        }
        value
            .split_once('/')
            .and_then(|(part, parts)| Some((part.parse().ok()?, parts.parse().ok()?)))
            .filter(|(part, parts)| (1..=*parts).contains(part))
            .map(Some)
            .ok_or_else(|| format!("NIMBLE_DESKTOP_SHARD is {value}. Use a part such as 1/2."))
    }

    #[cfg(target_os = "macos")]
    fn end_desktop_command(result: Result<(), String>) -> i32 {
        match result {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("{error}");
                1
            }
        }
    }

    fn limited(
        limit: Duration,
        case: impl FnOnce() -> Result<(), String> + Send + 'static,
    ) -> (Result<(), String>, bool) {
        let (done, finished) = mpsc::channel();
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(AssertUnwindSafe(case))
                .unwrap_or_else(|_| Err("The case panicked. See the output above.".into()));
            let _ = done.send(result);
        });
        match wait_for_case(finished, limit) {
            Ok(result) => (result, false),
            Err(_) => (
                Err(format!("Not finished after {} seconds.", limit.as_secs())),
                true,
            ),
        }
    }

    #[cfg(not(target_os = "macos"))]
    fn wait_for_case<T>(
        finished: mpsc::Receiver<T>,
        limit: Duration,
    ) -> Result<T, mpsc::RecvTimeoutError> {
        finished.recv_timeout(limit)
    }

    #[cfg(target_os = "macos")]
    fn wait_for_case<T>(
        finished: mpsc::Receiver<T>,
        limit: Duration,
    ) -> Result<T, mpsc::RecvTimeoutError> {
        use core_foundation::runloop::{CFRunLoop, kCFRunLoopDefaultMode};
        use objc2::rc::autoreleasepool;
        use objc2_app_kit::NSWorkspace;

        autoreleasepool(|_| drop(NSWorkspace::sharedWorkspace()));
        let deadline = Instant::now() + limit;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(mpsc::RecvTimeoutError::Timeout);
            }
            autoreleasepool(|_| {
                CFRunLoop::run_in_mode(
                    unsafe { kCFRunLoopDefaultMode },
                    remaining.min(Duration::from_millis(20)),
                    false,
                );
            });
            match finished.recv_timeout(Duration::from_millis(5)) {
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                result => return result,
            }
        }
    }

    fn screenshot(folder: &Path, name: &str) -> Result<String, String> {
        let file = format!("{}.png", name.replace(": ", "-").replace(' ', "-"));
        let path: PathBuf = folder.join(&file);
        #[cfg(target_os = "linux")]
        let image = if crate::sway::active() {
            crate::sway::capture()?
        } else if crate::kwin::active() {
            crate::kwin::capture()?
        } else if crate::hyprland::active() {
            crate::hyprland::capture()?
        } else if crate::gnome::active() {
            crate::gnome::capture()?
        } else {
            System::open()?.capture()?
        };
        #[cfg(not(target_os = "linux"))]
        let image = System::open()?.capture()?;
        let output = fs::File::create(path).map_err(|error| error.to_string())?;
        let mut encoder = png::Encoder::new(output, image.width, image.height);
        encoder.set_color(png::ColorType::Rgb);
        encoder
            .write_header()
            .and_then(|mut writer| writer.write_image_data(&image.rgb))
            .map_err(|error| error.to_string())?;
        Ok(file)
    }

    fn commit(root: &Path) -> String {
        let git = |args: &[&str]| {
            Command::new("git")
                .args(args)
                .current_dir(root)
                .output()
                .ok()
                .filter(|output| output.status.success())
                .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
        };
        let Some(sha) = git(&["rev-parse", "HEAD"]) else {
            return "unknown".into();
        };
        match git(&["status", "--porcelain"]) {
            Some(changes) if changes.is_empty() => sha,
            _ => format!("{sha} with local changes"),
        }
    }

    fn report(outcomes: &[Outcome], leftovers: &[String], passed: bool, commit: &str) -> String {
        let mut text = format!(
            "# Desktop tests: {}\n\n- System: {}\n- Commit: {commit}\n\n| Case | Result | Seconds | Screenshot |\n| --- | --- | --- | --- |\n",
            if passed { "pass" } else { "fail" },
            std::env::consts::OS,
        );
        for outcome in outcomes {
            let result = match &outcome.result {
                Ok(()) => "pass".to_owned(),
                Err(error) => format!("**fail**: {}", error.replace('\n', " ").replace('|', "\\|")),
            };
            let screenshot = match &outcome.screenshot {
                Ok(file) => format!("[{file}]({file})"),
                Err(error) => error.replace('\n', " ").replace('|', "\\|"),
            };
            text.push_str(&format!(
                "| {} | {result} | {:.1} | {screenshot} |\n",
                outcome.name, outcome.seconds
            ));
        }
        if !leftovers.is_empty() {
            text.push_str(&format!("\nLeft behind:\n\n- {}\n", leftovers.join("\n- ")));
        }
        text
    }
}
