use std::time::Duration;

use serde_json::{Value, json};

use crate::{
    session::{
        Frame, HIGHLIGHT_WIDTH, HOLD_LEADER_KEY, LAUNCHED_APP, LEADER_KEY, Nimble, OTHER_APP,
        SavedBench, title, wait_until, wait_within,
    },
    system::System,
};

type Case = fn() -> Result<(), String>;

pub const CASES: &[(&str, Case)] = &[
    ("bench capture", bench_capture),
    ("minimised windows are skipped", minimised_windows),
    ("bench placement and focus", bench_placement),
    ("focus highlight", focus_highlight),
    ("tap leader runs a bench", tap_leader),
    (
        "Leader Cut focuses, minimises and restores app windows",
        leader_app_windows,
    ),
    (
        "Leader Cut launches an app when it has no window",
        leader_app_launch,
    ),
    (
        "Leader Cut follows an app to its virtual desktop",
        leader_app_desktop,
    ),
    #[cfg(target_os = "windows")]
    (
        "Leader Cut opens an app with arguments",
        leader_app_arguments,
    ),
    #[cfg(target_os = "windows")]
    ("terminal commands", terminal_commands),
];

#[cfg(target_os = "windows")]
fn terminal_commands() -> Result<(), String> {
    let terminal = crate::session::Terminal::open()?;
    let expect = |what: &str, output: std::process::Output, code: i32, stderr: &str| {
        let error = String::from_utf8_lossy(&output.stderr);
        if output.status.code() == Some(code) && error.contains(stderr) {
            Ok(())
        } else {
            Err(format!("{what} ended with {}: {error}", output.status))
        }
    };
    let stopped = "Nimble host is stopped.";
    expect(
        "status with Nimble closed",
        terminal.nimble(&["status"])?,
        1,
        stopped,
    )?;
    expect("nimble", terminal.nimble(&[])?, 0, "")?;
    wait_within(Duration::from_secs(15), "Nimble answers", || {
        Ok(terminal.nimble(&["status"])?.status.success())
    })?;
    expect(
        "status > file in PowerShell",
        terminal.powershell(
            "(Get-Command nimble).Name > name.txt; nimble status > status.txt; exit $LASTEXITCODE",
        )?,
        0,
        "",
    )?;
    let name = terminal.written("name.txt")?;
    if !name.to_lowercase().contains("nimble.com") {
        return Err(format!("PowerShell ran {name:?} for nimble."));
    }
    let status = terminal.written("status.txt")?;
    if !status.contains("\"ownership\"") {
        return Err(format!("PowerShell wrote {status:?} for nimble status."));
    }
    expect(
        "a command with too many arguments",
        terminal.powershell("nimble status extra; exit $LASTEXITCODE")?,
        2,
        "Invalid arguments",
    )?;
    terminal.quit_nimble()
}

const LEADER_MENU: &str = "Nimble leader";
const TOLERANCE: u32 = 3;

fn captured(nimble: &mut Nimble) -> Result<Vec<Value>, String> {
    let mut open = nimble.request(&json!({ "kind": "openWindows" }))?;
    if open["available"] != true {
        return Err(format!("Nimble could not read the open windows: {open}"));
    }
    let Value::Array(windows) = open["windows"].take() else {
        return Err("Nimble sent no list of windows.".into());
    };
    Ok(windows
        .into_iter()
        .filter(|window| {
            window["title"]
                .as_str()
                .is_some_and(|title| title.starts_with("Test window "))
        })
        .collect())
}

fn expect_captured(nimble: &mut Nimble, numbers: &[usize]) -> Result<Vec<Value>, String> {
    let windows = captured(nimble)?;
    let mut found: Vec<String> = windows
        .iter()
        .filter_map(|window| window["title"].as_str().map(str::to_owned))
        .collect();
    found.sort();
    let expected: Vec<String> = numbers.iter().copied().map(title).collect();
    if found == expected {
        Ok(windows)
    } else {
        Err(format!(
            "Nimble captured {found:?} instead of {expected:?}."
        ))
    }
}

fn frame(system: &System, number: usize) -> Result<Frame, String> {
    system
        .frame(&title(number))?
        .ok_or_else(|| format!("{} is gone.", title(number)))
}

fn bench_capture() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start()?;
    let _windows = nimble.open_windows(&system, 2)?;
    let displays = nimble.request(&json!({ "kind": "displays" }))?;
    for window in expect_captured(&mut nimble, &[1, 2])? {
        let name = window["title"].as_str().unwrap_or_default().to_owned();
        let actual = system
            .frame(&name)?
            .ok_or_else(|| format!("{name} is gone."))?;
        let display = displays["displays"]
            .as_array()
            .and_then(|all| all.iter().find(|one| one["id"] == window["displayId"]))
            .ok_or_else(|| format!("{name} is on an unknown display."))?;
        for (edge, size, value) in [
            ("x", "width", actual.x),
            ("y", "height", actual.y),
            ("width", "width", actual.width),
            ("height", "height", actual.height),
        ] {
            let area = &display["workArea"];
            let start = area[edge].as_f64().filter(|_| edge != size).unwrap_or(0.0);
            let percent = (f64::from(value) - start) * 100.0 / area[size].as_f64().unwrap_or(1.0);
            let captured = window["rect"][edge].as_f64().unwrap_or(-100.0);
            if (captured - percent).abs() > 1.5 {
                return Err(format!(
                    "{name} has {edge} {percent:.1}% of the display, but Nimble captured {captured}%."
                ));
            }
        }
    }
    Ok(())
}

fn minimised_windows() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start()?;
    let windows = nimble.open_windows(&system, 2)?;
    expect_captured(&mut nimble, &[1, 2])?;
    windows.tell("minimise 1")?;
    wait_until("Test window 1 is minimised", || system.minimised(&title(1)))?;
    expect_captured(&mut nimble, &[2])?;
    windows.tell("restore 1")?;
    wait_until("Test window 1 is restored", || {
        system.minimised(&title(1)).map(|minimised| !minimised)
    })?;
    expect_captured(&mut nimble, &[1, 2]).map(drop)
}

fn expect_placed(system: &System, bench: &SavedBench) -> Result<(), String> {
    for (index, expected) in bench.frames.iter().enumerate() {
        let number = index + 1;
        wait_until(&format!("{} is placed", title(number)), || {
            let actual = frame(system, number)?;
            if actual.near(*expected, TOLERANCE) {
                Ok(true)
            } else {
                Err(format!("It is at {actual:?}, not {expected:?}."))
            }
        })?;
    }
    Ok(())
}

fn bench_placement() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start()?;
    let _windows = nimble.open_windows(&system, 2)?;
    let bench = nimble.save_bench()?;
    let run = nimble.run_bench("restore")?;
    expect_placed(&system, &bench).map_err(|error| format!("{error} Nimble reported {run}"))?;
    let mut focused = Ok(());
    for _ in 0..3 {
        system.focus(&title(2))?;
        system.allow_focus(nimble.pid)?;
        nimble.run_bench("switch")?;
        focused = wait_within(
            Duration::from_secs(2),
            "the Bench focuses Test window 1",
            || match system.focused()? {
                name if name == title(1) => Ok(true),
                name => Err(format!("{name:?} has focus.")),
            },
        );
        if focused.is_ok() {
            break;
        }
    }
    focused
}

fn highlighted(system: &System, around: Frame) -> Result<bool, String> {
    let image = system.capture()?;
    let out = HIGHLIGHT_WIDTH / 2;
    let (middle, centre) = (around.x + around.width / 2, around.y + around.height / 2);
    Ok([
        (middle, around.y - out),
        (middle, around.y + around.height + out - 1),
        (around.x - out, centre),
        (around.x + around.width + out - 1, centre),
    ]
    .into_iter()
    .all(|(x, y)| {
        image
            .pixel(x, y)
            .is_some_and(|[red, green, blue]| red > 200 && green < 80 && blue < 80)
    }))
}

fn focus_highlight() -> Result<(), String> {
    let system = System::open()?;
    let nimble = Nimble::start()?;
    let windows = nimble.open_windows(&system, 2)?;
    for (focused, other) in [(1, 2), (2, 1)] {
        system.focus(&title(focused))?;
        wait_until(&format!("only {} is highlighted", title(focused)), || {
            Ok(highlighted(&system, frame(&system, focused)?)?
                && !highlighted(&system, frame(&system, other)?)?)
        })?;
    }
    let before = frame(&system, 2)?;
    windows.tell("minimise 2")?;
    wait_until("the minimised window loses its highlight", || {
        Ok(system.minimised(&title(2))? && !highlighted(&system, before)?)
    })
}

fn open_leader_menu(system: &System, from: &str) -> Result<(), String> {
    system.focus(from)?;
    wait_until("the earlier leader menu closes", || {
        system.shown(LEADER_MENU).map(|shown| !shown)
    })?;
    let mut opened = Ok(());
    for _ in 0..4 {
        system.tap(LEADER_KEY)?;
        opened = wait_within(Duration::from_secs(2), "the leader menu opens", || {
            if system.shown(LEADER_MENU)? {
                Ok(true)
            } else {
                Err(format!("The menu is hidden. {}", system.keyboard_focus()?))
            }
        });
        if opened.is_ok() {
            break;
        }
    }
    opened?;
    let mut closed = false;
    wait_until("the leader menu has focus", || {
        let name = system.focused()?;
        if name == LEADER_MENU {
            return Ok(true);
        }
        closed = !system.shown(LEADER_MENU)?;
        if closed {
            Ok(true)
        } else {
            Err(format!("{name:?} has focus."))
        }
    })?;
    if closed {
        return Err("The leader menu closed before it had focus.".into());
    }
    Ok(())
}

fn tap_leader() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start()?;
    let _windows = nimble.open_windows(&system, 2)?;
    let mut closed = Ok(());
    for _ in 0..3 {
        let bench = nimble.save_bench()?;
        open_leader_menu(&system, &title(2))?;
        let mut stale = false;
        for _ in 0..4 {
            system.tap("S")?;
            closed = wait_within(Duration::from_secs(2), "the leader menu closes", || {
                system.shown(LEADER_MENU).map(|shown| !shown)
            });
            if closed.is_ok() {
                return expect_placed(&system, &bench);
            }
            stale = nimble.revision()? != bench.revision;
            if stale {
                break;
            }
        }
        if !stale {
            break;
        }
    }
    closed
}

// Held cuts do nothing until Nimble has loaded its shortcuts, so this opens the
// menu and closes it with a key the page handles.
fn wait_for_leader(nimble: &mut Nimble, system: &System, from: &str) -> Result<(), String> {
    wait_until("the native Leader Cut keys are available", || {
        let status = nimble.leader(json!({ "kind": "status" }))?;
        if status["nativeInput"] != true || !status["error"].is_null() {
            return Err(format!("Leader Cuts reported {status}."));
        }
        Ok(true)
    })?;
    wait_until("the leader menu's page loads", || {
        Ok(nimble.request(&json!({ "probe": "leaderPageReady" }))? == true)
    })?;
    open_leader_menu(system, from)?;
    let mut closed = Ok(());
    for _ in 0..4 {
        system.tap("Escape")?;
        closed = wait_within(Duration::from_secs(2), "Escape closes the menu", || {
            if system.shown(LEADER_MENU)? {
                Err(format!("The menu is visible. {}", system.keyboard_focus()?))
            } else {
                Ok(true)
            }
        });
        if closed.is_ok() {
            return system.focus(from);
        }
    }
    closed
}

// Nimble polls until the window has focus and reports an error if it never sees
// it, so the focus must last before a test moves it elsewhere.
fn expect_focus(system: &System, title: &str) -> Result<(), String> {
    wait_until(&format!("{title} keeps focus"), || {
        if system.focused()? == title {
            std::thread::sleep(Duration::from_millis(150));
        }
        let active = system.focused()?;
        if active == title {
            Ok(true)
        } else {
            Err(format!("{active:?} has focus."))
        }
    })
}

struct CutLaunches<'a>(&'a System);

impl Drop for CutLaunches<'_> {
    fn drop(&mut self) {
        for number in 1..=2 {
            let _ = self.0.close(&format!("{LAUNCHED_APP} {number}"));
        }
    }
}

fn leader_app_windows() -> Result<(), String> {
    let system = System::open()?;
    let _launches = CutLaunches(&system);
    let mut nimble = Nimble::start()?;
    let windows = nimble.open_windows(&system, 3)?;
    let _other = nimble.open_other_app(&system)?;
    let other = format!("{OTHER_APP} 1");
    let first = title(1);
    let recent = title(2);
    let minimised = title(3);
    wait_for_leader(&mut nimble, &system, &other)?;

    system.focus(&first)?;
    system.focus(&recent)?;
    open_leader_menu(&system, &other)?;
    system.tap("A")?;
    expect_focus(&system, &recent)?;

    system.focus(&other)?;
    windows.tell("minimise 2")?;
    wait_until("the last used window is manually minimised", || {
        system.minimised(&recent)
    })?;
    system.chord(HOLD_LEADER_KEY, "A")?;
    expect_focus(&system, &recent)?;
    if system.minimised(&recent)? || system.shown(LEADER_MENU)? {
        return Err("The held cut did not restore the last used window without a menu.".into());
    }

    windows.tell("minimise 3")?;
    wait_until("the third window is manually minimised", || {
        system.minimised(&minimised)
    })?;
    open_leader_menu(&system, &recent)?;
    system.tap("A")?;
    wait_until("the cut minimises the app's open windows", || {
        let states = [system.minimised(&first)?, system.minimised(&recent)?];
        if states == [true, true] {
            return Ok(true);
        }
        Err(format!(
            "Minimised: {states:?}. Menu visible: {}. {}",
            system.shown(LEADER_MENU)?,
            system.keyboard_focus()?
        ))
    })?;
    system.chord(HOLD_LEADER_KEY, "A")?;
    wait_until("the cut restores both windows it minimised", || {
        Ok(!system.minimised(&first)? && !system.minimised(&recent)?)
    })?;
    expect_focus(&system, &recent)?;
    if !system.minimised(&minimised)? {
        return Err("The cut restored a window that had already been minimised.".into());
    }

    let mut settings = nimble.leader(json!({ "kind": "menuSettings" }))?;
    settings["toggleApps"] = json!(false);
    nimble.leader(json!({ "kind": "setMenuSettings", "settings": settings }))?;
    open_leader_menu(&system, &recent)?;
    nimble.leader(json!({ "kind": "run", "leaderId": "main", "keys": ["a"] }))?;
    expect_focus(&system, &recent)?;
    wait_until("the menu closes without minimising the app", || {
        Ok(!system.shown(LEADER_MENU)?
            && !system.minimised(&first)?
            && !system.minimised(&recent)?)
    })?;
    if system.shown(&format!("{LAUNCHED_APP} 1"))? {
        return Err("Nimble launched a second copy of the app.".into());
    }
    Ok(())
}

fn leader_app_launch() -> Result<(), String> {
    let system = System::open()?;
    let _launches = CutLaunches(&system);
    let mut nimble = Nimble::start()?;
    let _other = nimble.open_other_app(&system)?;
    let other = format!("{OTHER_APP} 1");
    wait_for_leader(&mut nimble, &system, &other)?;
    open_leader_menu(&system, &other)?;
    system.tap("A")?;
    let title = format!("{LAUNCHED_APP} 1");
    wait_until("the configured app opens", || system.shown(&title))?;
    system.close(&title)
}

fn leader_app_desktop() -> Result<(), String> {
    let system = System::open()?;
    let _launches = CutLaunches(&system);
    let mut nimble = Nimble::start()?;
    let _other = nimble.open_other_app(&system)?;
    let other = format!("{OTHER_APP} 1");
    wait_for_leader(&mut nimble, &system, &other)?;
    // Removing the second desktop needs this window, so it closes afterwards.
    let mut _windows = None;
    let mut desktop = system.virtual_desktop(&other)?;
    let result = (|| {
        _windows = Some(nimble.open_windows(&system, 1)?);
        let target = title(1);
        desktop.return_to_original(&target)?;
        system.focus(&other)?;
        if system.is_on_current_desktop(&target)? {
            return Err("The cut target was already on this virtual desktop.".into());
        }
        system.chord(HOLD_LEADER_KEY, "A")?;
        wait_until(
            "the cut switches desktops and focuses the configured window",
            || {
                let on_target = system.is_on_current_desktop(&target)?;
                let on_original = system.is_on_current_desktop(&other)?;
                if on_target && !on_original && system.focused()? == target {
                    return Ok(true);
                }
                Err(format!(
                    "On the target's desktop: {on_target}. On the original desktop: {on_original}. {} Menu visible: {}. {}",
                    system.window_state(&target)?,
                    system.shown(LEADER_MENU)?,
                    system.keyboard_focus()?
                ))
            },
        )
    })();
    result.and(desktop.finish())
}

#[cfg(target_os = "windows")]
fn leader_app_arguments() -> Result<(), String> {
    let system = System::open()?;
    let _launches = CutLaunches(&system);
    let mut nimble = Nimble::start()?;
    let _existing = nimble.open_windows(&system, 1)?;
    wait_for_leader(&mut nimble, &system, &title(1))?;
    system.chord(HOLD_LEADER_KEY, "B")?;
    let second = format!("{LAUNCHED_APP} 2");
    wait_until("the app opens with the cut's window-count argument", || {
        system.shown(&second)
    })?;
    system.close(&second)?;
    system.close(&format!("{LAUNCHED_APP} 1"))
}
