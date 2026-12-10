//! Cases for a headless Sway session: the layer-shell bar, the focus
//! highlight on a fixed frame and the fallback without layer-shell. They run
//! when `NIMBLE_DESKTOP_SESSION=sway`, which `scripts/test-desktop.mjs` sets
//! up. Sway can't prove Hyprland or KDE; their own sub-issues check those.

use std::process::Command;

use serde_json::{Value, json};

use crate::session::{Nimble, wait_until};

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
    // The bar sits on the Top layer, which Sway hides behind fullscreen views.
    swaymsg(&["-r", "exec", "foot --title 'Fullscreen app'"])?;
    wait_until("the app is open", || {
        Ok(swaymsg(&["-r", "-t", "get_tree"])?
            .to_string()
            .contains("Fullscreen app"))
    })?;
    swaymsg(&["-r", "[title=\"Fullscreen app\"] fullscreen enable"])?;
    wait_until("the fullscreen app covers the top edge", || {
        let tree = swaymsg(&["-r", "-t", "get_tree"])?.to_string();
        Ok(tree.contains("\"fullscreen_mode\":1"))
    })?;
    let top = pixel(10, 5)?;
    swaymsg(&["-r", "[title=\"Fullscreen app\"] kill"])?;
    nimble.stop()?;
    // foot's default background is dark; the bar's glass is lighter.
    if top.iter().all(|&c| c < 40) {
        Ok(())
    } else {
        Err(format!("The top edge was {top:?}, not the fullscreen app."))
    }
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
