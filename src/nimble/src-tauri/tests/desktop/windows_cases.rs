use std::{
    process::Command,
    time::{Duration, Instant},
};

use serde_json::Value;

use crate::{
    cases::{shown_bars, tiled},
    session::{Nimble, OTHER_WINDOW, settled, title, wait_until, wait_within},
    system::{System, has_taskbar},
};

const LONGER_THAN_A_CHECK: Duration = Duration::from_millis(1700);

pub fn lasts(what: &str, mut check: impl FnMut() -> Result<bool, String>) -> Result<(), String> {
    let end = Instant::now() + LONGER_THAN_A_CHECK;
    while Instant::now() < end {
        if !check()? {
            return Err(format!("This did not last: {what}."));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

pub fn switches_across_virtual_desktops() -> Result<(), String> {
    let system = System::open()?;
    let nimble = Nimble::start_managed()?;
    let first = title(1);
    let _windows = nimble.open_windows(&system, 1)?;
    nimble.keeps_tiling(1)?;
    let mut desktop = system.virtual_desktop(&first)?;
    let result = (|| {
        nimble.cli(&["workspace-switch", "2"])?;
        nimble.open_other_app(&system)?;
        nimble.keeps_tiling(1)?;
        nimble.cli(&["workspace-switch", "1"])?;
        wait_until("Workspace 2's window hides", || {
            system.minimised(OTHER_WINDOW)
        })?;
        desktop.go_back(OTHER_WINDOW)?;
        wait_until("Workspace 1's window shows on its own desktop", || {
            Ok(!system.minimised(&first)? && !system.cloaked(&first)?)
        })?;
        for switch in 1..=12 {
            let (workspace, window) = if switch % 2 == 1 {
                ("2", OTHER_WINDOW)
            } else {
                ("1", first.as_str())
            };
            nimble
                .cli(&["workspace-switch", workspace])
                .map_err(|error| format!("Switch {switch} to Workspace {workspace}: {error}"))?;
            wait_until(&format!("switch {switch} shows {window}"), || {
                Ok(!system.minimised(window)? && !system.cloaked(window)?)
            })?;
        }
        Ok(())
    })();
    result.and(desktop.finish())
}

pub fn closed_to_the_tray() -> Result<(), String> {
    let system = System::open()?;
    let nimble = Nimble::start_managed()?;
    let windows = nimble.open_windows(&system, 3)?;
    nimble.keeps_tiling(3)?;
    windows.tell("hide-when-minimised 3")?;
    let (stays, closes, minimises) = (title(1), title(2), title(3));
    let open = |window: &str| Ok::<_, String>(system.shown(window)? && !system.minimised(window)?);

    nimble.cli(&["workspace-switch", "2"])?;
    wait_until("the third window hides itself once minimised", || {
        Ok(system.minimised(&stays)? && system.minimised(&closes)? && !system.shown(&minimises)?)
    })?;
    std::thread::sleep(LONGER_THAN_A_CHECK);
    windows.tell("hide 2")?;
    wait_until("the second window closes to the tray", || {
        Ok(!system.shown(&closes)?)
    })?;
    nimble.cli(&["workspace-switch", "1"])?;
    wait_until("the other two windows come back", || {
        Ok(open(&stays)? && open(&minimises)?)
    })?;
    lasts("the closed window stays in the tray", || {
        Ok(!system.shown(&closes)?)
    })?;

    nimble.cli(&["workspace-switch", "2"])?;
    wait_until("the windows hide again", || {
        Ok(system.minimised(&stays)? && !system.shown(&minimises)?)
    })?;
    std::thread::sleep(LONGER_THAN_A_CHECK);
    windows.tell("hide 1")?;
    wait_until("the first window closes to the tray", || {
        Ok(!system.shown(&stays)?)
    })?;
    nimble.cli(&["bring-all-back"])?;
    wait_until("the window still in use comes back", || open(&minimises))?;
    lasts("both closed windows stay in the tray", || {
        Ok(!system.shown(&stays)? && !system.shown(&closes)?)
    })
}

pub fn full_screen_across_a_switch() -> Result<(), String> {
    let system = System::open()?;
    let nimble = Nimble::start_managed()?;
    let _windows = nimble.open_windows(&system, 2)?;
    settled("two windows share the display", || tiled(&system))?;
    let window = title(2);
    system.cover_monitor(&window)?;
    let covering = system.frame(&window)?;
    lasts("the window stays full screen", || {
        Ok(system.frame(&window)? == covering)
    })?;
    nimble.cli(&["workspace-switch", "2"])?;
    wait_until("the full-screen window hides", || system.minimised(&window))?;
    nimble.cli(&["workspace-switch", "1"])?;
    wait_until("the full-screen window comes back", || {
        Ok(!system.minimised(&window)? && system.frame(&window)? == covering)
    })?;
    lasts("the window stays full screen after the switch", || {
        Ok(system.frame(&window)? == covering)
    })
}

fn primary_strip(nimble: &mut Nimble) -> Result<[i64; 4], String> {
    let state = shown_bars(nimble)?;
    state["panels"]
        .as_array()
        .and_then(|panels| panels.iter().find(|panel| panel["primary"] == true))
        .and_then(|panel| {
            let side = |index: usize| panel["strip"].get(index).and_then(Value::as_i64);
            Some([side(0)?, side(1)?, side(2)?, side(3)?])
        })
        .ok_or_else(|| format!("The primary display's bar holds no strip: {state}"))
}

pub fn bar_follows_the_taskbar() -> Result<(), String> {
    let system = System::open()?;
    let Some(taskbar) = system.taskbar() else {
        return Ok(());
    };
    let mut nimble = Nimble::start_managed_with_bar_settings(
        "[bar.rules]\nnotched = \"strip:bottom\"\nbuiltin = \"strip:bottom\"\nexternal = \"strip:bottom\"\nultrawide = \"strip:bottom\"\n",
    )?;
    let beside = primary_strip(&mut nimble)?;
    if beside[3] != i64::from(taskbar.y) {
        return Err(format!(
            "The bar's strip {beside:?} is not beside the taskbar {taskbar:?}."
        ));
    }
    system.hide_taskbar_automatically(true)?;
    let edge = i64::from(taskbar.y + taskbar.height);
    wait_until("the bar moves to the edge of the display", || {
        Ok(primary_strip(&mut nimble)?[3] == edge)
    })?;
    system.hide_taskbar_automatically(false)?;
    wait_until("the bar moves back beside the taskbar", || {
        Ok(primary_strip(&mut nimble)? == beside)
    })
}

pub fn bar_after_explorer_restarts() -> Result<(), String> {
    if !has_taskbar() {
        return Ok(());
    }
    let system = System::open()?;
    let mut nimble = Nimble::start_managed_with_bar()?;
    let strip = primary_strip(&mut nimble)?;
    let area = system.work_area()?;
    Command::new("taskkill")
        .args(["/f", "/im", "explorer.exe"])
        .status()
        .map_err(|error| error.to_string())?;
    wait_until("Explorer ends", || Ok(!has_taskbar()))?;
    let starts_by_itself = wait_within(
        Duration::from_secs(5),
        "Explorer starts again by itself",
        || Ok(has_taskbar()),
    );
    if starts_by_itself.is_err() {
        Command::new("explorer.exe")
            .spawn()
            .map_err(|error| error.to_string())?;
    }
    wait_within(Duration::from_secs(10), "Explorer runs again", || {
        Ok(has_taskbar())
    })?;
    wait_within(
        Duration::from_secs(8),
        "windows keep clear of the bar again",
        || Ok(system.work_area()? == area && primary_strip(&mut nimble)? == strip),
    )
}
