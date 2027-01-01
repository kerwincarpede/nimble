//! Cases for a headless Sway session: the layer-shell bar, the focus
//! highlight on a fixed frame and the fallback without layer-shell. They run
//! when `NIMBLE_DESKTOP_SESSION=sway`, which `scripts/test-desktop.mjs` sets
//! up. Sway can't prove Hyprland or KDE; their own sub-issues check those.

use std::process::Command;
use std::time::Duration;

use serde_json::{Value, json};

use crate::{
    session::{Frame, Image, Nimble, title, wait_until, wait_within},
    wayland::{self, BAR_ON, RAIL_ON, Seen, Shell},
};

type Case = fn() -> Result<(), String>;

pub const CASES: &[(&str, Case)] = &[
    ("Sway: a snippet is pasted at the cursor", || {
        let _keyboard = KeyboardLeftPluggedIn::new()?;
        on_sway(wayland::snippet_paste)
    }),
    ("Sway: a snippet chosen in the menu is pasted", || {
        let _keyboard = KeyboardLeftPluggedIn::new()?;
        on_sway(|shell| wayland::snippet_from_the_menu(shell, key))
    }),
    (
        "Sway: a snippet is pasted while a clipboard manager reads too",
        || {
            let _keyboard = KeyboardLeftPluggedIn::new()?;
            on_sway(wayland::snippet_paste_beside_a_clipboard_manager)
        },
    ),
    (
        "Sway: a snippet stays copied when only clipboard managers read it",
        || {
            let _keyboard = KeyboardLeftPluggedIn::new()?;
            on_sway(wayland::snippet_read_only_by_clipboard_managers)
        },
    ),
    ("Sway: the bar reserves its space", bar_reserves_space),
    (
        "Sway: an outer rail reserves its own side, not the top",
        rail_reserves_its_side,
    ),
    (
        "Sway: a fullscreen app covers the bar",
        fullscreen_covers_bar,
    ),
    (
        "Sway: a fullscreen app covers the bar after a settings change closes its panel",
        fullscreen_covers_bar_after_settings_change,
    ),
    (
        "Sway: the highlight draws around a fixed frame",
        fixed_frame,
    ),
    ("Sway: without layer-shell the bar explains why", fallback),
    (
        "Sway: the leader menu opens centred and gives focus back",
        leader_menu,
    ),
    (
        "Sway: the leader menu takes a held key once and a fresh press again",
        || on_sway(|_| leader_menu_held_keys()),
    ),
    (
        "Sway: a recorded key takes the name of what the keyboard types",
        recorded_key_names,
    ),
    (
        "Sway: a clicked bar panel takes keys, closes on Escape and gives them back",
        bar_panel_click_away,
    ),
    ("Sway: Workspace layouts", || on_sway(wayland::layouts)),
    (
        "Sway: the pointer follows a window focused by a key",
        || on_sway(wayland::pointer_follows_focus),
    ),
    ("Sway: Scrolling keeps four windows in their places", || {
        on_sway(|shell| wayland::scrolling(shell, capture, second_display))
    }),
    (
        "Sway: Workspace switching leaves your hidden windows alone",
        || on_sway(wayland::switching),
    ),
    (
        "Sway: windows on other Sway workspaces are left alone",
        || on_sway(wayland::elsewhere),
    ),
    ("Sway: a killed Nimble gets every window back", || {
        on_sway(wayland::recovery)
    }),
    ("Sway: turning management off tiles windows again", || {
        on_sway(wayland::tiles_again)
    }),
    ("Sway: each display has its own Workspace", two_displays),
    (
        "Sway: a Bench captures windows and places them, also late ones",
        || on_sway(wayland::bench),
    ),
    (
        "Sway: a Bench fills two Workspaces and lands in one",
        || on_sway(wayland::bench_workspaces),
    ),
    ("Sway: a Bench sends a late window to its Workspace", || {
        on_sway(wayland::bench_late_workspace)
    }),
    (
        "Sway: a Leader Cut follows its app to its Workspace",
        || on_sway(wayland::leader_workspaces),
    ),
    ("Sway: a Leader Cut focuses and hides an app", || {
        on_sway(wayland::leader)
    }),
    ("Sway: the highlight follows the focused window", || {
        on_sway(|shell| wayland::highlight(shell, capture))
    }),
    ("Sway: the bar names the app in front", || {
        on_sway(wayland::front_app)
    }),
    ("Sway: the CPU and Memory panels list the top apps", || {
        on_sway(wayland::system_panels_list_top_apps)
    }),
    (
        "Sway: the bar's keyboard commands say the bar can't take the keyboard",
        || on_sway(wayland::bar_keyboard_commands_say_why),
    ),
    ("Sway: the zone editor covers a display", || {
        on_sway(wayland::zone_editor)
    }),
    (
        "Sway: a Leader Cut leaves your scratchpad window in the scratchpad",
        || on_sway(your_scratchpad),
    ),
    (
        "Sway: quitting on another Workspace tiles every window again",
        || on_sway(wayland::quit_elsewhere),
    ),
    (
        "Sway: a fullscreen window leaves the layout and comes back",
        || on_sway(fullscreen_and_back),
    ),
    (
        "Sway: a fullscreen window stays fullscreen after a Workspace switch and back",
        || on_sway(fullscreen_after_switch),
    ),
    ("Sway: Nimble waits while no display is connected", || {
        on_sway(no_display)
    }),
    (
        "Sway: sending a window away and straight back keeps it tiled",
        || on_sway(wayland::send_and_back),
    ),
    (
        "Sway: the highlight stays after a display is unplugged",
        || on_sway(highlight_after_unplug),
    ),
    (
        "Sway: three tiled windows with the bar and the highlight",
        || on_sway(|shell| wayland::showcase(shell, capture)),
    ),
];

struct Sway;

fn on_sway(case: impl FnOnce(&dyn Shell) -> Result<(), String>) -> Result<(), String> {
    close_windows()?;
    // New windows open on the focused display, and an earlier case may have
    // left focus on the second one.
    swaymsg(&["-r", "focus output HEADLESS-1"])?;
    case(&Sway)
}

fn close_windows() -> Result<(), String> {
    for (node, ..) in all_windows()? {
        swaymsg(&["-r", &format!("[con_id={}] kill", node["id"])])?;
    }
    wait_until("windows from earlier cases close", || {
        Ok(all_windows()?.is_empty())
    })
}

pub fn capture() -> Result<Image, String> {
    wayland::capture(Command::new("grim").args(["-t", "ppm", "-"]))
}

fn collect(node: &Value, output: &str, visible: bool, seen: &mut Vec<(Value, Seen, bool)>) {
    if node["pid"].is_i64() {
        let side = |rect: &str, name: &str| node[rect][name].as_i64().unwrap_or(0) as i32;
        let bar = side("deco_rect", "height");
        seen.push((
            node.clone(),
            Seen {
                title: node["name"].as_str().unwrap_or_default().into(),
                frame: Frame {
                    x: side("rect", "x"),
                    y: side("rect", "y") - bar,
                    width: side("rect", "width"),
                    height: side("rect", "height") + bar,
                },
                hidden: output == "__i3",
                focused: node["focused"] == true,
            },
            visible,
        ));
        return;
    }
    for key in ["nodes", "floating_nodes"] {
        for child in node[key].as_array().into_iter().flatten() {
            collect(child, output, visible, seen);
        }
    }
}

fn all_windows() -> Result<Vec<(Value, Seen, bool)>, String> {
    let tree = swaymsg(&["-r", "-t", "get_tree"])?;
    let mut seen = Vec::new();
    for output in tree["nodes"].as_array().into_iter().flatten() {
        for workspace in output["nodes"].as_array().into_iter().flatten() {
            collect(
                workspace,
                output["name"].as_str().unwrap_or_default(),
                workspace["name"] == output["current_workspace"],
                &mut seen,
            );
        }
    }
    Ok(seen)
}

fn find(title: &str) -> Result<(Value, Seen, bool), String> {
    all_windows()?
        .into_iter()
        .find(|(_, seen, _)| seen.title == title)
        .ok_or_else(|| format!("{title} is not open."))
}

fn tell(title: &str, commands: &str) -> Result<(), String> {
    let id = &find(title)?.0["id"];
    swaymsg(&["-r", &format!("[con_id={id}] {commands}")]).map(drop)
}

impl Shell for Sway {
    fn windows(&self) -> Result<Vec<Seen>, String> {
        Ok(all_windows()?
            .into_iter()
            .map(|(_, seen, _)| seen)
            .collect())
    }

    fn focus(&self, title: &str) -> Result<(), String> {
        tell(title, "focus")
    }

    fn hide(&self, title: &str) -> Result<(), String> {
        tell(title, "move scratchpad")
    }

    fn move_to(&self, title: &str, frame: Frame) -> Result<(), String> {
        tell(
            title,
            &format!(
                "floating enable, resize set width {} px height {} px, move absolute position {} px {} px",
                frame.width, frame.height, frame.x, frame.y
            ),
        )
    }

    fn send_elsewhere(&self, title: &str) -> Result<(), String> {
        tell(title, "move container to workspace 9")
    }

    fn is_elsewhere(&self, title: &str) -> Result<bool, String> {
        let (_, seen, visible) = find(title)?;
        Ok(!visible && !seen.hidden)
    }

    fn stacking(&self) -> Result<Vec<String>, String> {
        let shown = self
            .windows()?
            .into_iter()
            .rev()
            .filter(|seen| !seen.hidden);
        Ok(shown.map(|seen| seen.title).collect())
    }

    fn click(&self, (x, y): (i32, i32)) -> Result<(), String> {
        let at = format!("cursor set {x} {y}");
        for step in [
            at.as_str(),
            "cursor press button1",
            "cursor release button1",
        ] {
            swaymsg(&["-r", &format!("seat seat0 {step}")])?;
        }
        Ok(())
    }

    fn click_where_the_pointer_is(&self) -> Result<(), String> {
        for step in ["cursor press button1", "cursor release button1"] {
            swaymsg(&["-r", &format!("seat seat0 {step}")])?;
        }
        Ok(())
    }

    fn float(&self, title: &str) -> Result<(), String> {
        tell(title, "floating enable")
    }

    fn floats(&self, title: &str) -> Result<bool, String> {
        Ok(find(title)?.0["type"] == "floating_con")
    }

    fn marks(&self, title: &str) -> Result<usize, String> {
        Ok(find(title)?.0["marks"].as_array().map_or(0, Vec::len))
    }
}

fn second_display(on: bool) -> Result<(), String> {
    let state = if on { "enable" } else { "disable" };
    swaymsg(&["-r", &format!("output HEADLESS-2 {state}")])?;
    wayland::displays_are(1 + usize::from(on), || {
        let outputs = swaymsg(&["-r", "-t", "get_outputs"])?;
        Ok(outputs
            .as_array()
            .into_iter()
            .flatten()
            .filter(|output| output["active"] == true)
            .count())
    })?;
    if on { drawn("HEADLESS-2") } else { Ok(()) }
}

/// Sway 1.9 draws a headless display it turns back on only once something on
/// it changes, and until then grim waits for that display forever. Setting
/// its background again, as `scripts/test-desktop.mjs` sets it, draws it.
fn drawn(output: &str) -> Result<(), String> {
    let mut last = String::new();
    wait_until(&format!("Sway draws {output} again"), || {
        swaymsg(&["-r", &format!("output {output} bg #3a6ea5 solid_color")])?;
        let read = wayland::capture_within(
            Command::new("grim").args(["-o", output, "-t", "ppm", "-"]),
            Duration::from_secs(1),
        );
        last = read.as_ref().err().cloned().unwrap_or_default();
        Ok(read.is_ok())
    })
    .map_err(|error| format!("{error} {last}"))
}

fn your_scratchpad(shell: &dyn Shell) -> Result<(), String> {
    let mut nimble = Nimble::start()?;
    let _windows = nimble.open_shell_windows(shell, 1)?;
    nimble.open_other_shell_app(shell)?;
    let app = title(1);
    shell.hide(&app)?;
    let cut = json!({ "kind": "run", "leaderId": "main", "keys": ["o"] });
    for _ in 0..2 {
        nimble.leader(cut.clone())?;
        wait_until("the Leader Cut shows the stashed window", || {
            let seen = shell.require(&app)?;
            Ok(!seen.hidden && seen.focused)
        })?;
        let state = find(&app)?.0["scratchpad_state"].clone();
        if state == "none" {
            return Err("The window left your scratchpad.".into());
        }
        nimble.leader(cut.clone())?;
        wait_until("the next Leader Cut stashes it again", || {
            Ok(shell.require(&app)?.hidden)
        })?;
    }
    if shell.marks(&app)? != 0 {
        return Err("Nimble marked a window it doesn't manage.".into());
    }
    Ok(())
}

fn fullscreen_and_back(shell: &dyn Shell) -> Result<(), String> {
    let nimble = Nimble::start_managed()?;
    let _windows = nimble.open_shell_windows(shell, 3)?;
    let names = wayland::numbers(3);
    let tiles = wayland::tiled(shell, &nimble, 3)?;
    tell(&title(3), "fullscreen enable")?;
    wayland::settled(
        shell,
        &wayland::numbers(2),
        "the other two windows share the display",
        |now| now[0].height.abs_diff(now[1].height) <= 3 && now[0].width > 600,
    )?;
    tell(&title(3), "fullscreen disable")?;
    wayland::settled(shell, &names, "the window rejoins the layout", |now| {
        now.iter()
            .zip(&tiles)
            .all(|(now, before)| now.near(*before, 3))
    })
    .map(drop)
}

fn fullscreen_after_switch(shell: &dyn Shell) -> Result<(), String> {
    let nimble = Nimble::start_managed()?;
    let _windows = nimble.open_shell_windows(shell, 3)?;
    wayland::tiled(shell, &nimble, 3)?;
    let covering = title(3);
    let fullscreen = || Ok(find(&covering)?.0["fullscreen_mode"] == 1);
    tell(&covering, "fullscreen enable")?;
    wait_until("Sway makes window 3 fullscreen", fullscreen)?;
    nimble.cli(&["workspace-switch", "2"])?;
    wait_until("Workspace 2 hides window 1", || {
        Ok(shell.require(&title(1))?.hidden)
    })?;
    nimble.cli(&["workspace-switch", "1"])?;
    wait_until("Workspace 1 shows window 1 and focuses window 3", || {
        Ok(!shell.require(&title(1))?.hidden && shell.require(&covering)?.focused)
    })?;
    std::thread::sleep(Duration::from_millis(500));
    if !fullscreen()? {
        return Err("Window 3 left fullscreen after the switch back.".into());
    }
    Ok(())
}

fn no_display(shell: &dyn Shell) -> Result<(), String> {
    let nimble = Nimble::start_managed_with_rules(
        "\n[[rules]]\ntitle = \"Test window 1\"\nmanage = \"float\"\n",
    )?;
    let _windows = nimble.open_shell_windows(shell, 3)?;
    let status = |tiled: usize| {
        wait_until(&format!("{tiled} windows are tiled"), || {
            Ok(nimble.cli(&["status"])?["tiledWindows"] == tiled)
        })
        .map_err(|error| wayland::explain(shell, &error))
    };
    status(2)?;
    swaymsg(&["-r", "output * disable"])?;
    std::thread::sleep(Duration::from_secs(4));
    let waiting = nimble.cli(&["status"]);
    swaymsg(&["-r", "output * enable"])?;
    drawn("HEADLESS-2")?;
    waiting?;
    status(2)?;
    wait_until("every window is back", || {
        wayland::all_shown(shell, &wayland::numbers(3))
    })
}

fn highlight_after_unplug(shell: &dyn Shell) -> Result<(), String> {
    let nimble = Nimble::start_managed()?;
    let _windows = nimble.open_shell_windows(shell, 2)?;
    wayland::tiled(shell, &nimble, 2)?;
    let shows = |number: usize| {
        let name = title(number);
        shell.focus(&name)?;
        wait_within(
            Duration::from_secs(20),
            &format!("{name} is highlighted"),
            || {
                Ok(wayland::highlighted(
                    &capture()?,
                    shell.require(&name)?.frame,
                ))
            },
        )
        .map_err(|error| wayland::explain(shell, &error))
    };
    shows(1)?;
    second_display(false)?;
    let unplugged = shows(2).and_then(|()| shows(1));
    second_display(true)?;
    unplugged?;
    shows(2)
}

fn two_displays() -> Result<(), String> {
    close_windows()?;
    let nimble = Nimble::start_managed()?;
    let _windows = nimble.open_shell_windows(&Sway, 2)?;
    wayland::tiled(&Sway, &nimble, 2)?;
    tell(&title(2), "move absolute position 1400 px 100 px")?;
    let names = wayland::numbers(2);
    wayland::settled(&Sway, &names, "each window fills its own display", |now| {
        now[0].x < 1280 && now[0].width > 1200 && now[1].x >= 1280 && now[1].width > 900
    })?;
    nimble.cli(&["workspace-send", "2"])?;
    wait_until("only the sent window is hidden", || {
        let hidden = names
            .iter()
            .map(|name| Ok(Sway.require(name)?.hidden))
            .collect::<Result<Vec<_>, String>>()?;
        Ok(hidden.iter().filter(|hidden| **hidden).count() == 1)
    })
    .map_err(|error| wayland::explain(&Sway, &error))
}

pub fn active() -> bool {
    std::env::var("NIMBLE_DESKTOP_SESSION").as_deref() == Ok("sway")
}

fn wayland_vars() -> Vec<(&'static str, String)> {
    vec![
        ("XDG_SESSION_TYPE", "wayland".into()),
        ("GDK_BACKEND", "wayland".into()),
        (
            "WAYLAND_DISPLAY",
            std::env::var("WAYLAND_DISPLAY").unwrap_or_default(),
        ),
        ("SWAYSOCK", std::env::var("SWAYSOCK").unwrap_or_default()),
    ]
}

fn start(extra: &str, more: &[(&str, &str)]) -> Result<Nimble, String> {
    let owned = wayland_vars();
    let mut vars: Vec<(&str, &str)> = owned.iter().map(|(k, v)| (*k, v.as_str())).collect();
    vars.extend_from_slice(more);
    Nimble::start_with(extra, &vars)
}

fn swaymsg(args: &[&str]) -> Result<Value, String> {
    let output = Command::new("swaymsg")
        .args(args)
        .output()
        .map_err(|error| format!("Could not run swaymsg. {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "swaymsg {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    serde_json::from_slice(&output.stdout).map_err(|error| error.to_string())
}

/// How far down the focused workspace starts: the space layer surfaces reserve.
fn reserved_top() -> Result<i64, String> {
    let workspaces = swaymsg(&["-r", "-t", "get_workspaces"])?;
    let focused = workspaces
        .as_array()
        .and_then(|all| all.iter().find(|w| w["focused"] == true))
        .ok_or("Sway reported no focused workspace.")?;
    let output = swaymsg(&["-r", "-t", "get_outputs"])?;
    let top = output
        .as_array()
        .and_then(|all| all.iter().find(|o| o["name"] == focused["output"]))
        .and_then(|o| o["rect"]["y"].as_i64())
        .unwrap_or(0);
    Ok(focused["rect"]["y"].as_i64().unwrap_or(0) - top)
}

/// One row of the screen across the focused display, read with grim.
fn row(y: i32) -> Result<Vec<[u8; 3]>, String> {
    let workspaces = swaymsg(&["-r", "-t", "get_workspaces"])?;
    let focused = workspaces
        .as_array()
        .and_then(|all| all.iter().find(|w| w["focused"] == true))
        .ok_or("Sway reported no focused workspace.")?;
    let outputs = swaymsg(&["-r", "-t", "get_outputs"])?;
    let rect = outputs
        .as_array()
        .and_then(|all| all.iter().find(|o| o["name"] == focused["output"]))
        .map(|o| &o["rect"])
        .ok_or("Sway reported no display for the workspace.")?;
    let (left, top, width) = (
        rect["x"].as_i64().unwrap_or(0),
        rect["y"].as_i64().unwrap_or(0),
        rect["width"].as_i64().unwrap_or(0),
    );
    let output = Command::new("grim")
        .args([
            "-g",
            &format!("{left},{} {width}x1", top + i64::from(y)),
            "-t",
            "ppm",
            "-",
        ])
        .output()
        .map_err(|error| format!("Could not run grim. {error}"))?;
    let width = usize::try_from(width).unwrap_or(0);
    let bytes = output.stdout;
    if !output.status.success() || width == 0 || bytes.len() < width * 3 {
        return Err("grim captured nothing.".into());
    }
    Ok(bytes[bytes.len() - width * 3..].as_chunks::<3>().0.to_vec())
}

/// One pixel of the screen, read with grim.
fn pixel(x: i32, y: i32) -> Result<[u8; 3], String> {
    let output = Command::new("grim")
        .args(["-g", &format!("{x},{y} 1x1"), "-t", "ppm", "-"])
        .output()
        .map_err(|error| format!("Could not run grim. {error}"))?;
    let bytes = output.stdout;
    if !output.status.success() || bytes.len() < 3 {
        return Err("grim captured nothing.".into());
    }
    let rgb = &bytes[bytes.len() - 3..];
    Ok([rgb[0], rgb[1], rgb[2]])
}

fn bar_reserves_space() -> Result<(), String> {
    let before = reserved_top()?;
    let nimble = start(BAR_ON, &[])?;
    wait_until("the bar reserves space at the top", || {
        Ok(reserved_top()? > before)
    })?;
    let reserved = reserved_top()?;
    if !(20..=80).contains(&reserved) {
        return Err(format!("The bar reserved {reserved} pixels."));
    }
    nimble.stop()?;
    wait_until("the reserved space is given back", || {
        Ok(reserved_top()? == before)
    })
}

/// How far the focused workspace sits in from its output's left and right.
fn reserved_sides() -> Result<(i64, i64), String> {
    let workspaces = swaymsg(&["-r", "-t", "get_workspaces"])?;
    let focused = workspaces
        .as_array()
        .and_then(|all| all.iter().find(|w| w["focused"] == true))
        .ok_or("Sway reported no focused workspace.")?;
    let outputs = swaymsg(&["-r", "-t", "get_outputs"])?;
    let output = outputs
        .as_array()
        .and_then(|all| all.iter().find(|o| o["name"] == focused["output"]))
        .ok_or("Sway reported no output for the focused workspace.")?;
    let edge = |rect: &Value, side: &str| rect[side].as_i64().unwrap_or(0);
    let (space, screen) = (&focused["rect"], &output["rect"]);
    let left = edge(space, "x") - edge(screen, "x");
    let right = edge(screen, "x") + edge(screen, "width") - edge(space, "x") - edge(space, "width");
    Ok((left, right))
}

fn rail_reserves_its_side() -> Result<(), String> {
    let (top, sides) = (reserved_top()?, reserved_sides()?);
    let nimble = start(RAIL_ON, &[])?;
    wait_until(
        "the rail reserves a side",
        || Ok(reserved_sides()? != sides),
    )?;
    let (left, right) = reserved_sides()?;
    let reserved = (left - sides.0).max(right - sides.1);
    if !(30..=80).contains(&reserved) {
        return Err(format!(
            "The rail reserved {left} and {right} pixels at the sides."
        ));
    }
    // At most its Workspace tab's row along the top, never the display's
    // whole height.
    let above = reserved_top()? - top;
    if above > 80 {
        return Err(format!("The rail reserved {above} pixels at the top."));
    }
    nimble.stop()?;
    wait_until("the reserved side is given back", || {
        Ok(reserved_sides()? == sides)
    })
}

fn fullscreen_covers_bar() -> Result<(), String> {
    let nimble = start(BAR_ON, &[])?;
    wait_until("the bar reserves space", || Ok(reserved_top()? > 0))?;
    expect_fullscreen_over_bar(nimble)
}

fn fullscreen_covers_bar_after_settings_change() -> Result<(), String> {
    let mut nimble = start(BAR_ON, &[])?;
    wait_until("the bar reserves space", || Ok(reserved_top()? > 0))?;
    nimble.request(&json!({ "probe": "barOpenPanel", "panel": "clock" }))?;
    wait_until("the panel opens", || Ok(open_panels(&mut nimble)? == 1))?;
    let settings = nimble.settings_path();
    let current = std::fs::read_to_string(&settings).map_err(|error| error.to_string())?;
    let next = nimble_lib::test_build::bar_without_percentages(&current)?;
    std::fs::write(&settings, next).map_err(|error| error.to_string())?;
    wait_until("the settings change closes the panel", || {
        Ok(open_panels(&mut nimble)? == 0)
    })?;
    wait_until("the click-away surface goes", || {
        Ok(click_away(&mut nimble)?.is_empty())
    })?;
    expect_fullscreen_over_bar(nimble)
}

fn expect_fullscreen_over_bar(nimble: Nimble) -> Result<(), String> {
    // The bar draws a pill somewhere along the reserved strip once its page
    // has loaded. Find the pixels it covers on one row of that strip.
    let y = i32::try_from(reserved_top()? / 2).unwrap_or(10);
    let desktop = pixel(5, 400)?;
    let mut bar: Vec<usize> = Vec::new();
    // Loading the page can take several seconds on a busy CI runner.
    wait_within(Duration::from_secs(20), "the bar is drawn", || {
        bar = row(y)?
            .iter()
            .enumerate()
            .filter(|(_, rgb)| **rgb != desktop)
            .map(|(x, _)| x)
            .collect();
        Ok(bar.len() > 20)
    })?;
    // The bar sits on the Top layer, which Sway hides behind fullscreen views.
    // The app runs a quiet command so no text lands on the bar's row.
    swaymsg(&["-r", "exec", "foot --title 'Fullscreen app' sleep 600"])?;
    wait_until("the app is open", || {
        Ok(swaymsg(&["-r", "-t", "get_tree"])?
            .to_string()
            .contains("Fullscreen app"))
    })?;
    swaymsg(&["-r", "[title=\"Fullscreen app\"] fullscreen enable"])?;
    wait_until("Sway makes the app fullscreen", || {
        let tree = swaymsg(&["-r", "-t", "get_tree"])?.to_string();
        Ok(tree.contains("\"fullscreen_mode\":1"))
    })?;
    // Sway reports fullscreen before it draws the next frame and before foot
    // sends its resized buffer, so keep reading until the bar's pixels turn
    // to foot's dark background.
    let mut showing = Vec::new();
    let covered = wait_until("the fullscreen app covers the bar", || {
        let now = row(y)?;
        showing = bar
            .iter()
            .copied()
            .filter(|&x| now.get(x).is_none_or(|rgb| rgb.iter().any(|&c| c >= 40)))
            .collect();
        Ok(showing.is_empty())
    });
    swaymsg(&["-r", "[title=\"Fullscreen app\"] kill"])?;
    nimble.stop()?;
    covered.map_err(|_| {
        format!(
            "{} of the bar's {} pixels on row {y} still showed over the fullscreen app.",
            showing.len(),
            bar.len()
        )
    })
}

fn fixed_frame() -> Result<(), String> {
    let mut nimble = start("", &[])?;
    let frame = json!({ "probe": "highlightFrame", "x": 300.0, "y": 200.0, "width": 400.0, "height": 300.0 });
    nimble.request(&frame)?;
    wait_until("the border is drawn left of the frame", || {
        let [r, g, b] = pixel(298, 350)?;
        Ok(r > 200 && g < 60 && b < 60)
    })?;
    let [r, g, b] = pixel(500, 350)?;
    nimble.stop()?;
    if r > 200 && g < 60 && b < 60 {
        return Err("The highlight filled the frame instead of drawing around it.".into());
    }
    Ok(())
}

fn fallback() -> Result<(), String> {
    let before = reserved_top()?;
    let mut nimble = start(BAR_ON, &[("NIMBLE_TEST_NO_LAYER_SHELL", "1")])?;
    let support = nimble.request(&json!({ "probe": "barSupport" }))?;
    if support["showsBar"] != false {
        return Err(format!(
            "The bar claimed to show without layer-shell: {support}"
        ));
    }
    let reason = support["unavailable"].as_str().unwrap_or_default();
    if !reason.contains("gtk-layer-shell") {
        return Err(format!("The reason did not name the library: {reason:?}"));
    }
    std::thread::sleep(std::time::Duration::from_secs(1));
    let after = reserved_top()?;
    nimble.stop()?;
    if after == before {
        Ok(())
    } else {
        Err(format!("Space was reserved without layer-shell: {after}."))
    }
}

/// The title of the window Sway has focused.
fn focused() -> Result<Option<String>, String> {
    fn find(node: &Value) -> Option<String> {
        if node["focused"] == true {
            return node["name"].as_str().map(str::to_owned);
        }
        ["nodes", "floating_nodes"]
            .iter()
            .filter_map(|key| node[*key].as_array())
            .flatten()
            .find_map(find)
    }
    Ok(find(&swaymsg(&["-r", "-t", "get_tree"])?))
}

/// Opens foot running a shell that appends each line typed into it to
/// `file`, so a case can prove where the keys went.
fn open_typing_app(file: &std::path::Path) -> Result<(), String> {
    let script = format!(
        "while read x; do echo \"$x\" >> \"{}\"; done",
        file.display()
    );
    swaymsg(&[
        "-r",
        "exec",
        &format!("foot --title '{PREVIOUS}' sh -c '{script}'"),
    ])?;
    wait_until("the app has focus", || {
        Ok(focused()?.as_deref() == Some(PREVIOUS))
    })
}

fn typing_file(name: &str) -> std::path::PathBuf {
    let file = std::env::temp_dir().join(format!("nimble-sway-{}-{name}", std::process::id()));
    let _ = std::fs::remove_file(&file);
    file
}

/// Types `word` and Return until the app writes it to `file`: the keyboard
/// is back with the app. Keys typed while the compositor is still moving
/// focus may be lost, so it tries again rather than failing on the first.
fn keys_reach_app(word: &str, file: &std::path::Path) -> Result<(), String> {
    wait_until("the app receives the typed keys", || {
        let status = Command::new("wtype")
            .args([word, "-k", "Return"])
            .status()
            .map_err(|error| format!("Could not run wtype. {error}"))?;
        if !status.success() {
            return Err("wtype could not type.".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
        Ok(std::fs::read_to_string(file).is_ok_and(|text| text.lines().any(|line| line == word)))
    })
}

fn click_away(nimble: &mut Nimble) -> Result<Vec<String>, String> {
    let keys = nimble.request(&json!({ "probe": "clickAway" }))?;
    Ok(keys
        .as_array()
        .map(|keys| {
            keys.iter()
                .filter_map(|k| k.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default())
}

const MS_UNTIL_WINDOW_GETS_KEYBOARD: &str = "300";

/// A key through the virtual keyboard protocol.
fn key(name: &str) -> Result<(), String> {
    let status = Command::new("wtype")
        .args(["-s", MS_UNTIL_WINDOW_GETS_KEYBOARD, "-k", name])
        .status()
        .map_err(|error| format!("Could not run wtype. {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("wtype could not press {name}."))
    }
}

const PREVIOUS: &str = "Previous app";

fn leader_menu() -> Result<(), String> {
    let mut nimble = start("", &[])?;
    let typed = typing_file("menu");
    open_typing_app(&typed)?;
    let (centre, side) = ((640, 400), (20, 400));
    // Sway focuses foot before foot's first frame is on screen, so wait for
    // its dark background under both points before reading them.
    wait_until("the app is drawn", || {
        let dark = |[r, g, b]: [u8; 3]| r < 40 && g < 40 && b < 40;
        Ok(dark(pixel(centre.0, centre.1)?) && dark(pixel(side.0, side.1)?))
    })?;
    let closed = pixel(centre.0, centre.1)?;
    let edge = pixel(side.0, side.1)?;
    let open = |nimble: &mut Nimble| -> Result<(), String> {
        nimble.leader(json!({ "kind": "open", "leaderId": "main" }))?;
        wait_until("the menu shows in the middle of the display", || {
            Ok(pixel(centre.0, centre.1)? != closed)
        })?;
        if pixel(side.0, side.1)? != edge {
            return Err("The menu reached the left edge instead of sitting in the middle.".into());
        }
        Ok(())
    };
    let gave_back = |how: &str| -> Result<(), String> {
        wait_until(&format!("the menu closes on {how}"), || {
            Ok(pixel(centre.0, centre.1)? == closed)
        })?;
        wait_until("the previous app has focus again", || {
            Ok(focused()?.as_deref() == Some(PREVIOUS))
        })
    };
    open(&mut nimble)?;
    key("Escape")?;
    gave_back("Escape")?;
    keys_reach_app("hello", &typed)?;
    // Under load the close can still be settling; reopen only once the
    // click-away surfaces are gone, so the second open starts clean.
    wait_until("the menu has finished closing", || {
        Ok(click_away(&mut nimble)?.is_empty())
    })?;
    // The click-away surface is up only while the menu is open. Clicking it
    // needs a pointer device, which the headless session lacks.
    open(&mut nimble)?;
    if click_away(&mut nimble)? != ["leader@0", "leader@1"] {
        return Err("No click-away surface sat under the open menu.".into());
    }
    key("Escape")?;
    gave_back("Escape again")?;
    wait_until("the click-away surface goes", || {
        Ok(click_away(&mut nimble)?.is_empty())
    })?;
    keys_reach_app("again", &typed)?;
    nimble.stop()
}

struct KeyboardLeftPluggedIn(std::process::Child);

impl KeyboardLeftPluggedIn {
    fn new() -> Result<Self, String> {
        Self::typing(std::iter::empty())
    }

    fn typing(symbols: impl Iterator<Item = String>) -> Result<Self, String> {
        Command::new("wtype")
            .args(["-s", "120000"])
            .args(symbols.flat_map(|symbol| ["-k".to_owned(), symbol]))
            .spawn()
            .map(Self)
            .map_err(|error| format!("Could not run wtype. {error}"))
    }
}

impl Drop for KeyboardLeftPluggedIn {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn hold(name: &str, time: Duration) -> Result<std::process::Child, String> {
    let time = time.as_millis().to_string();
    Command::new("wtype")
        .args(["-s", MS_UNTIL_WINDOW_GETS_KEYBOARD])
        .args(["-P", name, "-s", &time, "-p", name])
        .spawn()
        .map_err(|error| format!("Could not run wtype. {error}"))
}

fn recorded_key_names() -> Result<(), String> {
    const FIRST_PLACE: usize = 9;
    const GERMAN: [(usize, &[&str]); 5] = [
        (20, &["ssharp"]),
        (24, &["q", "w", "e", "r", "t", "z", "u", "i", "o", "p"]),
        (
            38,
            &["a", "s", "d", "f", "g", "h", "j", "k", "l", "odiaeresis"],
        ),
        (52, &["y", "x", "c", "v", "b", "n", "m", "comma", "period"]),
        (61, &["minus"]),
    ];
    let symbols = (FIRST_PLACE..=61).map(|place| {
        GERMAN
            .iter()
            .find_map(|(first, row)| row.get(place.checked_sub(*first)?))
            .map_or_else(|| format!("U{:04X}", 0x2800 + place), |&key| key.into())
    });
    let _keyboard = KeyboardLeftPluggedIn::typing(symbols)?;
    let mut nimble = start("", &[])?;
    let name = |keys: &Value, place: &str| keys["typed"][place][0]["name"].clone();
    wait_until("Nimble names the keys of the German keyboard", || {
        let keys = nimble.request(&json!({ "probe": "keyLayout" }))?;
        let named = ["KeyY", "Period", "Slash", "Semicolon", "Minus"].map(|key| name(&keys, key));
        if named
            == [
                json!("KeyZ"),
                json!("Period"),
                json!("Minus"),
                Value::Null,
                Value::Null,
            ]
            && keys["typed"]["Semicolon"][0]["types"] == json!(["ö"])
        {
            Ok(true)
        } else {
            Err(format!("Nimble says {}.", keys["typed"]))
        }
    })?;
    nimble.stop()
}

fn leader_menu_held_keys() -> Result<(), String> {
    let _keyboard = KeyboardLeftPluggedIn::new()?;
    let mut nimble = start("", &[])?;
    let typed = typing_file("release");
    open_typing_app(&typed)?;
    let centre = (640, 400);
    wait_until("the app is drawn", || {
        Ok(pixel(centre.0, centre.1)?.iter().all(|&shade| shade < 40))
    })?;
    let behind = pixel(centre.0, centre.1)?;
    let open = |nimble: &mut Nimble| -> Result<(), String> {
        nimble.leader(json!({ "kind": "open", "leaderId": "main" }))?;
        wait_until("the menu shows in the middle of the display", || {
            Ok(pixel(centre.0, centre.1)? != behind)
        })
    };
    let closes = |nimble: &mut Nimble, how: &str| {
        wait_until(&format!("the menu closes on {how}"), || {
            Ok(pixel(centre.0, centre.1)? == behind && click_away(nimble)?.is_empty())
        })
    };
    open(&mut nimble)?;
    hold("p", Duration::from_millis(1200))?
        .wait()
        .map_err(|error| error.to_string())?;
    let view = nimble.request(&json!({ "probe": "leaderMenuView" }))?;
    if view["path"] != json!(["Tap menu", "More choices"]) || view["status"] != "" {
        return Err(format!("A held P did not stop at its submenu: {view}."));
    }
    let mut held = hold("Escape", Duration::from_millis(1500))?;
    let closed = closes(&mut nimble, "a held Escape");
    let still_held = held
        .try_wait()
        .map_err(|error| error.to_string())?
        .is_none();
    held.wait().map_err(|error| error.to_string())?;
    closed?;
    if !still_held {
        return Err("The menu closed only after Escape was released.".into());
    }
    open(&mut nimble)?;
    hold("Escape", Duration::from_millis(50))?
        .wait()
        .map_err(|error| error.to_string())?;
    closes(&mut nimble, "a fresh Escape")?;
    nimble.stop()
}

fn open_panels(nimble: &mut Nimble) -> Result<usize, String> {
    let state = nimble.request(&json!({ "probe": "barState" }))?;
    Ok(state["open"].as_array().map_or(0, Vec::len))
}

fn bar_panel_click_away() -> Result<(), String> {
    let mut nimble = start(BAR_ON, &[])?;
    wait_until("the bar reserves space", || Ok(reserved_top()? > 0))?;
    let typed = typing_file("panel");
    open_typing_app(&typed)?;
    // Opened as a click would, so the panel takes the keyboard.
    nimble.request(&json!({ "probe": "barOpenPanel", "panel": "clock" }))?;
    wait_until("the panel opens", || Ok(open_panels(&mut nimble)? == 1))?;
    wait_until("a click-away surface sits under the panel", || {
        Ok(click_away(&mut nimble)?.len() == 2)
    })?;
    // Escape reaches the panel only if it holds the keys. The panel takes
    // them a moment after it opens, so Escape is pressed until it closes.
    wait_until("the panel closes on Escape", || {
        key("Escape")?;
        std::thread::sleep(std::time::Duration::from_millis(200));
        Ok(open_panels(&mut nimble)? == 0)
    })?;
    wait_until("the click-away surface goes", || {
        Ok(click_away(&mut nimble)?.is_empty())
    })?;
    keys_reach_app("panel", &typed)?;
    nimble.stop()
}
