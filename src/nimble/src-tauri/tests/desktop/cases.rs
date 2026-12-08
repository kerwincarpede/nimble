use std::time::Duration;

use serde_json::{Value, json};

use crate::{
    session::{
        Frame, HIGHLIGHT_WIDTH, LEADER_KEY, Nimble, SavedBench, title, wait_until, wait_within,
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

fn open_leader_menu(system: &System) -> Result<(), String> {
    system.focus(&title(2))?;
    wait_until("the earlier leader menu closes", || {
        system.shown(LEADER_MENU).map(|shown| !shown)
    })?;
    let mut opened = Ok(());
    for _ in 0..4 {
        system.tap(LEADER_KEY)?;
        opened = wait_within(Duration::from_secs(2), "the leader menu opens", || {
            system.shown(LEADER_MENU)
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
        open_leader_menu(&system)?;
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
