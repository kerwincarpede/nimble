//! Cases for a headless Sway session: the layer-shell bar, the focus
//! highlight on a fixed frame and the fallback without layer-shell. They run
//! when `NIMBLE_DESKTOP_SESSION=sway`, which `scripts/test-desktop.mjs` sets
//! up. Sway can't prove Hyprland or KDE; their own sub-issues check those.

use std::process::Command;
use std::time::Duration;

use serde_json::{Value, json};

use crate::session::{Nimble, wait_until, wait_within};

type Case = fn() -> Result<(), String>;

pub const CASES: &[(&str, Case)] = &[
    ("Sway: the bar reserves its space", bar_reserves_space),
    (
        "Sway: a fullscreen app covers the bar",
        fullscreen_covers_bar,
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
        "Sway: a clicked bar panel takes keys, closes on Escape and gives them back",
        bar_panel_click_away,
    ),
];

pub fn active() -> bool {
    std::env::var("NIMBLE_DESKTOP_SESSION").as_deref() == Ok("sway")
}

const BAR_ON: &str = "\n[bar]\nenabled = true\n";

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

fn fullscreen_covers_bar() -> Result<(), String> {
    let nimble = start(BAR_ON, &[])?;
    wait_until("the bar reserves space", || Ok(reserved_top()? > 0))?;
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

/// A key through the virtual keyboard protocol.
fn key(name: &str) -> Result<(), String> {
    let status = Command::new("wtype")
        .args(["-k", name])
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
    if click_away(&mut nimble)? != ["leader@0"] {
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
        Ok(click_away(&mut nimble)?.len() == 1)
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
