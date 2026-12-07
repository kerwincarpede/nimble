use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

use core_graphics::event::CGEventFlags;
use serde_json::{Value, json};

use crate::{
    session::{
        Frame, HIGHLIGHT_WIDTH, LEADER_KEY, Nimble, TEST_BUNDLE_A, TEST_BUNDLE_B, allocate_home,
        nimble_cli, report_folder, title, wait_until, wait_within,
    },
    system::System,
};

type Case = fn() -> Result<(), String>;

pub const CASES: &[(&str, Case)] = &[
    ("accessibility and simulated input", smoke_access_and_keys),
    ("layouts and workspaces", layouts_and_workspaces),
    ("drag swap insert and zones", drag_swap_insert_and_zones),
    (
        "recovery after force quit and bring all back",
        recovery_and_bring_all_back,
    ),
    (
        "bench with two workspaces and landing",
        bench_two_workspaces_and_landing,
    ),
    (
        "leaders tap hold shortcut hyper and hide front",
        leaders_and_hide_front,
    ),
    (
        "bar panels fullscreen highlight readings and awake",
        bar_panels_fullscreen_highlight_and_awake,
    ),
    ("resume from login item", resume_from_login_item),
];

const LEADER_MENU: &str = "Nimble leader";
const TOLERANCE: u32 = 16;

fn write_base_config(home: &Path, bar_enabled: bool, extra_leaders: &str) -> Result<(), String> {
    let config = home.join(".config").join("nimble");
    fs::create_dir_all(&config).map_err(|error| error.to_string())?;
    let bar_block = if bar_enabled {
        "[bar]\nenabled = true\n"
    } else {
        "[bar]\nenabled = false\n"
    };
    fs::write(
        config.join("settings.toml"),
        format!(
            "version = 1\n\n{bar_block}\n[highlight]\nenabled = true\ncolor = \"#ff0000\"\nwidth = {HIGHLIGHT_WIDTH}\nplacement = \"outside\"\n"
        ),
    )
    .map_err(|error| error.to_string())?;
    fs::write(
        config.join("tiling.toml"),
        "version = 1\ninner = 8\nouter = 8\nlayout = \"tiles\"\nzoneLayout = \"halves\"\n\n[workspaces]\noverlay = \"\"\n\n[[workspaces.named]]\nname = \"1\"\n\n[[workspaces.named]]\nname = \"2\"\n",
    )
    .map_err(|error| error.to_string())?;
    fs::write(
        config.join("leaders.toml"),
        format!(
            "version = 1\n\n[leaders.main]\nname = \"Main\"\nhelpMode = \"always\"\ntrigger = {{ key = \"{LEADER_KEY}\", mode = \"tap\" }}\n\n[leaders.main.keys]\na = {{ label = \"Test App A\", app = \"{TEST_BUNDLE_A}\" }}\n{extra_leaders}"
        ),
    )
    .map_err(|error| error.to_string())?;
    Ok(())
}

fn start_managed(bar_enabled: bool, extra_leaders: &str) -> Result<(System, Nimble), String> {
    let system = System::open()?;
    let home = allocate_home()?;
    write_base_config(&home, bar_enabled, extra_leaders)?;
    let nimble = Nimble::start_in(home)?;
    wait_until("Nimble CLI answers status", || {
        nimble
            .cli(&["status"])
            .map(|status| status["host"] == "running")
    })?;
    let enabled = nimble.cli(&["enable"])?;
    if enabled["ownership"] != "manager" {
        return Err(format!("Nimble did not enter manager ownership: {enabled}"));
    }
    wait_until("Workspace isolation is ready", || {
        let status = nimble.cli(&["status"])?;
        Ok(status["ownership"] == "manager" && status["workspaceMode"] == "isolated")
    })?;
    Ok((system, nimble))
}

fn require_frame(system: &System, name: &str) -> Result<Frame, String> {
    system
        .frame(name)?
        .ok_or_else(|| format!("{name} is gone."))
}

fn is_parked(frame: Frame, bounds: Frame) -> bool {
    let right = frame.x + frame.width;
    let bottom = frame.y + frame.height;
    let bounds_right = bounds.x + bounds.width;
    let bounds_bottom = bounds.y + bounds.height;
    let overlap_w = (right.min(bounds_right) - frame.x.max(bounds.x)).max(0);
    let overlap_h = (bottom.min(bounds_bottom) - frame.y.max(bounds.y)).max(0);
    overlap_w <= 80 && overlap_h <= 80
}

fn focused_workspace(status: &Value) -> Option<String> {
    status["workspaces"].as_array()?.iter().find_map(|ws| {
        (ws["focused"] == true)
            .then(|| ws["name"].as_str().map(str::to_owned))
            .flatten()
    })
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

fn open_tap_leader(system: &System) -> Result<(), String> {
    wait_until("earlier leader menu is closed", || {
        system.shown(LEADER_MENU).map(|shown| !shown)
    })?;
    let mut opened = Ok(());
    for _ in 0..4 {
        system.tap(LEADER_KEY)?;
        opened = wait_within(Duration::from_secs(2), "the tap leader menu opens", || {
            system.shown(LEADER_MENU)
        });
        if opened.is_ok() {
            return Ok(());
        }
    }
    opened
}

fn dismiss_leader(system: &System) -> Result<(), String> {
    if !system.shown(LEADER_MENU)? {
        return Ok(());
    }
    for _ in 0..3 {
        system.tap("Escape")?;
        if wait_within(Duration::from_secs(2), "the leader menu closes", || {
            system.shown(LEADER_MENU).map(|shown| !shown)
        })
        .is_ok()
        {
            return Ok(());
        }
    }
    Err("The leader menu did not close after Escape.".into())
}

fn smoke_access_and_keys() -> Result<(), String> {
    let (system, nimble) = start_managed(false, "")?;
    let _windows = nimble.open_windows(&system, 1)?;
    let before = require_frame(&system, &title(1))?;
    let shifted = Frame {
        x: before.x + 120,
        y: before.y + 80,
        width: 440,
        height: 300,
    };
    system.set_frame(&title(1), shifted)?;
    wait_until("Nimble retiles the moved window", || {
        let now = require_frame(&system, &title(1))?;
        Ok(now.width > 500)
    })?;
    system.focus(&title(1))?;
    open_tap_leader(&system)?;
    dismiss_leader(&system)?;
    Ok(())
}

fn layouts_and_workspaces() -> Result<(), String> {
    let (system, mut nimble) = start_managed(false, "")?;
    let bounds = system.display_bounds();
    let windows = nimble.open_windows(&system, 1)?;
    wait_until("single tiled window fills width", || {
        let frame = require_frame(&system, &title(1))?;
        Ok(frame.width > bounds.width - 80)
    })?;
    let full = require_frame(&system, &title(1))?;

    windows.tell("open")?;
    wait_until("two windows tile side by side", || {
        let Some(first) = system.frame(&title(1))? else {
            return Ok(false);
        };
        let Some(second) = system.frame(&title(2))? else {
            return Ok(false);
        };
        let split = (first.width - second.width).unsigned_abs() <= TOLERANCE
            && (first.x + first.width < second.x || second.x + second.width < first.x);
        Ok(split)
    })?;

    system.focus(&title(1))?;
    let before_grow = require_frame(&system, &title(1))?;
    nimble.cli(&["resize", "grow"])?;
    wait_until("resize grow widens the focused tile", || {
        let grown = require_frame(&system, &title(1))?;
        Ok(grown.width > before_grow.width + 15)
    })?;
    nimble.cli(&["balance"])?;

    windows.tell("open")?;
    wait_until("three windows tile", || {
        let Some(third) = system.frame(&title(3))? else {
            return Ok(false);
        };
        Ok(third.width > 120 && third.width < full.width / 2)
    })?;
    windows.tell("close 3")?;
    wait_until("closing window 3 restores two tiles", || {
        if system.frame(&title(3))?.is_some() {
            return Ok(false);
        }
        let first = require_frame(&system, &title(1))?;
        let second = require_frame(&system, &title(2))?;
        Ok(first.width + second.width > full.width - 40)
    })?;

    nimble.request(&json!({ "probe": "barSetLayout", "workspace": "1", "layout": "accordion" }))?;
    system.focus(&title(1))?;
    wait_until("accordion gives the focused window the wide share", || {
        let first = require_frame(&system, &title(1))?;
        let second = require_frame(&system, &title(2))?;
        Ok(first.width > full.width * 7 / 10 && first.x != second.x)
    })?;

    nimble.request(&json!({ "probe": "barSetLayout", "workspace": "1", "layout": "zones" }))?;
    wait_until("zones layout places windows into halves", || {
        let first = require_frame(&system, &title(1))?;
        let second = require_frame(&system, &title(2))?;
        let half = full.width / 2;
        Ok(first.width.abs_diff(half) <= TOLERANCE * 2
            && second.width.abs_diff(half) <= TOLERANCE * 2
            && (first.x + first.width <= second.x + 2 || second.x + second.width <= first.x + 2))
    })?;

    nimble.request(&json!({ "probe": "barSetLayout", "workspace": "1", "layout": "tiles" }))?;
    nimble.cli(&["workspace-switch", "2"])?;
    wait_until("switching to Workspace 2 parks Workspace 1 windows", || {
        let first = require_frame(&system, &title(1))?;
        let second = require_frame(&system, &title(2))?;
        Ok(is_parked(first, bounds) && is_parked(second, bounds))
    })?;

    nimble.cli(&["workspace-switch", "1"])?;
    wait_until(
        "switching back to Workspace 1 restores both windows",
        || {
            let first = require_frame(&system, &title(1))?;
            let second = require_frame(&system, &title(2))?;
            Ok(!is_parked(first, bounds) && !is_parked(second, bounds))
        },
    )?;

    system.focus(&title(2))?;
    nimble.cli(&["workspace-send", "2"])?;
    wait_until(
        "sending window 2 leaves window 1 full width on Workspace 1",
        || {
            let first = require_frame(&system, &title(1))?;
            let second = require_frame(&system, &title(2))?;
            Ok(first.width > full.width - 40 && is_parked(second, bounds))
        },
    )?;

    nimble.cli(&["workspace-switch", "2"])?;
    wait_until("Workspace 2 shows the sent window full width", || {
        let first = require_frame(&system, &title(1))?;
        let second = require_frame(&system, &title(2))?;
        Ok(is_parked(first, bounds) && second.width > full.width - 40)
    })?;
    Ok(())
}

fn drag_swap_insert_and_zones() -> Result<(), String> {
    let (system, mut nimble) = start_managed(false, "")?;
    let _windows = nimble.open_windows(&system, 2)?;
    wait_until("two windows tile side by side", || {
        let first = require_frame(&system, &title(1))?;
        let second = require_frame(&system, &title(2))?;
        Ok((first.x - second.x).abs() > 200)
    })?;

    let first_before = require_frame(&system, &title(1))?;
    let second_before = require_frame(&system, &title(2))?;
    let (left_title, right_title, left_frame, right_frame) = if first_before.x < second_before.x {
        (title(1), title(2), first_before, second_before)
    } else {
        (title(2), title(1), second_before, first_before)
    };

    system.focus(&left_title)?;
    system.drag(
        (left_frame.x + left_frame.width / 2, left_frame.y + 12),
        (
            right_frame.x + right_frame.width / 2,
            right_frame.y + right_frame.height / 2,
        ),
        false,
        || Ok(()),
    )?;
    wait_until("drag to swap exchanges left and right tiles", || {
        let moved_left = require_frame(&system, &left_title)?;
        let moved_right = require_frame(&system, &right_title)?;
        Ok(moved_left.x > moved_right.x + 100)
    })?;

    let right_now = require_frame(&system, &left_title)?;
    let left_now = require_frame(&system, &right_title)?;
    system.focus(&left_title)?;
    system.drag(
        (right_now.x + right_now.width / 2, right_now.y + 12),
        (
            left_now.x + left_now.width / 2,
            left_now.y + left_now.height - 20,
        ),
        false,
        || Ok(()),
    )?;
    wait_until("drag to bottom edge inserts vertically", || {
        let top = require_frame(&system, &right_title)?;
        let bottom = require_frame(&system, &left_title)?;
        Ok(bottom.y > top.y + 100 && (top.x - bottom.x).unsigned_abs() <= TOLERANCE)
    })?;

    let bounds = system.display_bounds();
    let dragged_start = require_frame(&system, &left_title)?;
    let zone_target = (
        bounds.x + bounds.width * 3 / 4,
        bounds.y + bounds.height / 2,
    );
    let shot_path = report_folder().join("zone-preview.png");
    let mut saw_zones = false;
    system.focus(&left_title)?;
    system.drag(
        (
            dragged_start.x + dragged_start.width / 2,
            dragged_start.y + 12,
        ),
        zone_target,
        true,
        || {
            let result = wait_within(Duration::from_secs(3), "the zone preview appears", || {
                let states = nimble.request(&json!({ "probe": "dropzoneState" }))?;
                Ok(states
                    .as_array()
                    .is_some_and(|list| list.iter().any(|entry| !entry["zones"].is_null())))
            });
            if result.is_ok() {
                saw_zones = true;
                system.capture_to(&shot_path)?;
            }
            result
        },
    )?;
    if !saw_zones {
        return Err("The Command-drag zone preview did not appear.".into());
    }
    wait_until("Command-drag places the window in the right zone", || {
        let placed = require_frame(&system, &left_title)?;
        Ok(placed.x >= bounds.x + bounds.width / 2 - 40 && placed.height > bounds.height * 2 / 3)
    })?;
    Ok(())
}

fn recovery_and_bring_all_back() -> Result<(), String> {
    let (system, nimble) = start_managed(false, "")?;
    let bounds = system.display_bounds();
    let _windows = nimble.open_windows(&system, 2)?;
    wait_until("two windows are tiled on Workspace 1", || {
        let first = require_frame(&system, &title(1))?;
        let second = require_frame(&system, &title(2))?;
        Ok(!is_parked(first, bounds) && !is_parked(second, bounds))
    })?;

    nimble.cli(&["workspace-switch", "2"])?;
    wait_until("windows are hidden on Workspace 1", || {
        let first = require_frame(&system, &title(1))?;
        let second = require_frame(&system, &title(2))?;
        Ok(is_parked(first, bounds) && is_parked(second, bounds))
    })?;

    let home = nimble.force_quit()?;
    let relaunched = Nimble::start_in(home)?;
    wait_until("every hidden window returns after relaunch", || {
        let first = require_frame(&system, &title(1))?;
        let second = require_frame(&system, &title(2))?;
        Ok(!is_parked(first, bounds) && !is_parked(second, bounds))
    })?;

    relaunched.cli(&["enable"])?;
    wait_until("management re-enables cleanly", || {
        let status = relaunched.cli(&["status"])?;
        Ok(status["ownership"] == "manager" && status["workspaceMode"] == "isolated")
    })?;
    relaunched.cli(&["workspace-switch", "2"])?;
    wait_until("windows hide again before Bring all windows back", || {
        let first = require_frame(&system, &title(1))?;
        let second = require_frame(&system, &title(2))?;
        Ok(is_parked(first, bounds) && is_parked(second, bounds))
    })?;

    let recovered = relaunched.cli(&["bring-all-back"])?;
    if recovered["ownership"] != "disabled" {
        return Err(format!(
            "bring-all-back did not release ownership: {recovered}"
        ));
    }
    wait_until("every window returns after Bring all windows back", || {
        let first = require_frame(&system, &title(1))?;
        let second = require_frame(&system, &title(2))?;
        Ok(!is_parked(first, bounds) && !is_parked(second, bounds))
    })?;
    Ok(())
}

fn bench_two_workspaces_and_landing() -> Result<(), String> {
    let (system, mut nimble) = start_managed(false, "")?;
    let bounds = system.display_bounds();
    let _app_a = nimble.open_app(&system, "TestWindowsA", TEST_BUNDLE_A, "BenchA", 1)?;
    let _app_b = nimble.open_app(&system, "TestWindowsB", TEST_BUNDLE_B, "BenchB", 1)?;

    let displays = nimble.request(&json!({ "kind": "displays" }))?;
    let display_id = displays["displays"]
        .as_array()
        .and_then(|all| all.iter().find(|one| one["primary"] == true))
        .and_then(|one| one["id"].as_str())
        .ok_or_else(|| format!("No primary display found: {displays}"))?
        .to_owned();

    let unavailable = json!({ "type": "unavailable" });
    let bench = json!({
        "id": "two-workspaces",
        "name": "Two Workspaces",
        "landingWorkspace": "2",
        "items": [
            {
                "id": "item-a",
                "label": "Test App A",
                "targets": {
                    "windows": unavailable,
                    "linux": unavailable,
                    "macos": { "type": "app", "app": { "kind": "bundleId", "id": TEST_BUNDLE_A } }
                }
            },
            {
                "id": "item-b",
                "label": "Test App B",
                "targets": {
                    "windows": unavailable,
                    "linux": unavailable,
                    "macos": { "type": "app", "app": { "kind": "bundleId", "id": TEST_BUNDLE_B } }
                }
            }
        ],
        "layouts": [{
            "platform": "macos",
            "displays": [display_id],
            "placements": [
                {
                    "id": "place-a",
                    "itemId": "item-a",
                    "title": "BenchA 1",
                    "displayId": display_id,
                    "desk": "1",
                    "rect": { "x": 0, "y": 0, "width": 100, "height": 100 }
                },
                {
                    "id": "place-b",
                    "itemId": "item-b",
                    "title": "BenchB 1",
                    "displayId": display_id,
                    "desk": "2",
                    "rect": { "x": 0, "y": 0, "width": 100, "height": 100 }
                }
            ]
        }]
    });
    nimble.save_config(json!([bench]))?;
    nimble.cli(&["bench-switch", "Two Workspaces"])?;
    wait_until("the Bench activation finishes", || {
        let run = nimble.request(&json!({ "kind": "activation" }))?;
        Ok(run["state"] == "finished")
    })?;

    wait_until(
        "Bench lands on Workspace 2 with BenchB focused and BenchA parked",
        || {
            let status = nimble.cli(&["status"])?;
            let frame_a = require_frame(&system, "BenchA 1")?;
            let frame_b = require_frame(&system, "BenchB 1")?;
            Ok(focused_workspace(&status).as_deref() == Some("2")
                && is_parked(frame_a, bounds)
                && !is_parked(frame_b, bounds)
                && system.focused()? == "BenchB 1")
        },
    )?;

    nimble.cli(&["workspace-switch", "1"])?;
    wait_until("Workspace 1 holds BenchA", || {
        let frame_a = require_frame(&system, "BenchA 1")?;
        let frame_b = require_frame(&system, "BenchB 1")?;
        Ok(!is_parked(frame_a, bounds) && is_parked(frame_b, bounds))
    })?;
    Ok(())
}

fn leaders_and_hide_front() -> Result<(), String> {
    let home = allocate_home()?;
    let marker = home.join("hyper-ran");
    let extra_leaders = format!(
        "\n[leaders.hold]\nname = \"Hold\"\nhelpMode = \"always\"\ntrigger = {{ key = \"F10\", mode = \"hold\", holdMs = 200 }}\n\n[leaders.hold.keys]\na = {{ label = \"Test App A\", app = \"{TEST_BUNDLE_A}\" }}\n\n[leaders.shortcut]\nname = \"Shortcut\"\nhelpMode = \"always\"\ntrigger = {{ key = \"Control+Alt+F8\", mode = \"shortcut\" }}\n\n[leaders.shortcut.keys]\na = {{ label = \"Test App A\", app = \"{TEST_BUNDLE_A}\" }}\n\n[leaders.hyper]\nname = \"Hyper\"\nhelpMode = \"never\"\ntrigger = {{ key = \"\", mode = \"hyper\" }}\n\n[leaders.hyper.keys]\nk = {{ label = \"Mark Hyper\", run = \"touch '{}'\" }}\n",
        marker.display()
    );
    let system = System::open()?;
    write_base_config(&home, false, &extra_leaders)?;
    let app_data = home
        .join("Library")
        .join("Application Support")
        .join(nimble_lib::test_build::IDENTIFIER);
    fs::create_dir_all(&app_data).map_err(|error| error.to_string())?;
    fs::write(
        app_data.join("caps-lock-hyper.json"),
        json!({
            "enabled": true,
            "key": "rightControl",
            "quickPress": "none",
            "includeShift": true,
            "secureInput": true
        })
        .to_string(),
    )
    .map_err(|error| error.to_string())?;

    let nimble = Nimble::start_in(home)?;
    let _windows = nimble.open_windows(&system, 1)?;
    system.focus(&title(1))?;

    open_tap_leader(&system)?;
    if system.frontmost_bundle_id().as_deref() != Some(TEST_BUNDLE_A) {
        return Err(format!(
            "Tap leader stole app focus; frontmost is {:?}.",
            system.frontmost_bundle_id()
        ));
    }
    dismiss_leader(&system)?;

    system.focus(&title(1))?;
    system.hold("F10", Duration::from_millis(320))?;
    let hold_opened = wait_within(Duration::from_secs(2), "the hold leader menu opens", || {
        system.shown(LEADER_MENU)
    });
    let hold_front = system.frontmost_bundle_id();
    system.release("F10")?;
    hold_opened?;
    if hold_front.as_deref() != Some(TEST_BUNDLE_A) {
        return Err(format!(
            "Hold leader stole app focus; frontmost was {hold_front:?}."
        ));
    }
    dismiss_leader(&system)?;

    system.focus(&title(1))?;
    let shortcut_flags = CGEventFlags::CGEventFlagControl | CGEventFlags::CGEventFlagAlternate;
    system.shortcut("F8", shortcut_flags)?;
    wait_within(
        Duration::from_secs(2),
        "the shortcut leader menu opens",
        || system.shown(LEADER_MENU),
    )?;
    if system.frontmost_bundle_id().as_deref() != Some(TEST_BUNDLE_A) {
        return Err(format!(
            "Shortcut leader stole app focus; frontmost is {:?}.",
            system.frontmost_bundle_id()
        ));
    }
    dismiss_leader(&system)?;

    system.focus(&title(1))?;
    system.hyper_chord("K")?;
    wait_until("Hyper leader action runs", || Ok(marker.exists()))?;

    system.focus(&title(1))?;
    open_tap_leader(&system)?;
    system.tap("a")?;
    wait_until("Hide apps already in front hides Test App A", || {
        Ok(system.is_app_hidden(TEST_BUNDLE_A))
    })?;
    open_tap_leader(&system)?;
    system.tap("a")?;
    wait_until(
        "activating the leader item again unhides Test App A",
        || Ok(!system.is_app_hidden(TEST_BUNDLE_A)),
    )?;
    Ok(())
}

fn bar_panels_fullscreen_highlight_and_awake() -> Result<(), String> {
    let (system, mut nimble) = start_managed(true, "")?;
    let windows = nimble.open_windows(&system, 2)?;
    let folder = report_folder();

    wait_until("the Workspace bar is shown", || {
        let state = nimble.request(&json!({ "probe": "barState" }))?;
        Ok(state["visible"] == true
            && state["panels"]
                .as_array()
                .is_some_and(|panels| panels.iter().any(|panel| panel["shown"] == true)))
    })?;
    system.capture_to(&folder.join("bar.png"))?;

    for (focused, other) in [(1, 2), (2, 1)] {
        system.focus(&title(focused))?;
        wait_until(&format!("only {} is highlighted", title(focused)), || {
            Ok(
                highlighted(&system, require_frame(&system, &title(focused))?)?
                    && !highlighted(&system, require_frame(&system, &title(other))?)?,
            )
        })?;
    }
    system.capture_to(&folder.join("highlight.png"))?;

    nimble.request(&json!({ "probe": "barOpenPanel", "panel": "overview" }))?;
    wait_until("the Overview panel opens", || {
        let state = nimble.request(&json!({ "probe": "barState" }))?;
        Ok(state["panels"]
            .as_array()
            .is_some_and(|panels| panels.iter().any(|panel| panel["panel"] == "overview")))
    })?;
    std::thread::sleep(Duration::from_millis(250));
    system.capture_to(&folder.join("panel.png"))?;
    nimble.request(&json!({ "probe": "barClosePanel" }))?;
    wait_until("the Overview panel closes", || {
        let state = nimble.request(&json!({ "probe": "barState" }))?;
        Ok(state["panels"]
            .as_array()
            .is_some_and(|panels| panels.iter().all(|panel| panel["panel"].is_null())))
    })?;

    wait_until("CPU and memory readings are plausible", || {
        let reading = nimble.request(&json!({ "probe": "systemReading" }))?;
        let cpu_ok = reading["cpuPercent"].as_u64().is_some_and(|cpu| cpu <= 100);
        let used = reading["memory"]["usedBytes"].as_u64().unwrap_or(0);
        let total = reading["memory"]["totalBytes"].as_u64().unwrap_or(0);
        let mem_ok = used > 0 && total >= used;
        Ok(cpu_ok && mem_ok)
    })?;

    let before_awake = nimble.request(&json!({ "probe": "deviceReading" }))?;
    if !before_awake["displayAwake"].is_null() {
        return Err(format!("Display awake started enabled: {before_awake}"));
    }
    nimble.cli(&["toggle-display-awake"])?;
    wait_until("keep awake turns on", || {
        let reading = nimble.request(&json!({ "probe": "deviceReading" }))?;
        Ok(reading["displayAwake"]["sinceMs"].as_u64().unwrap_or(0) > 0)
    })?;
    nimble.cli(&["toggle-display-awake"])?;
    wait_until("keep awake turns off", || {
        let reading = nimble.request(&json!({ "probe": "deviceReading" }))?;
        Ok(reading["displayAwake"].is_null())
    })?;

    system.focus(&title(1))?;
    windows.tell("fullscreen 1 on")?;
    wait_until("the bar hides on a fullscreen space", || {
        let state = nimble.request(&json!({ "probe": "barState" }))?;
        Ok(state["panels"]
            .as_array()
            .is_some_and(|panels| panels.iter().all(|panel| panel["shown"] == false)))
    })?;
    windows.tell("fullscreen 1 off")?;
    wait_until("the bar returns after leaving fullscreen", || {
        let state = nimble.request(&json!({ "probe": "barState" }))?;
        Ok(state["panels"]
            .as_array()
            .is_some_and(|panels| panels.iter().any(|panel| panel["shown"] == true)))
    })?;
    Ok(())
}

struct LaunchAgentGuard {
    domain: String,
    plist: PathBuf,
}

impl Drop for LaunchAgentGuard {
    fn drop(&mut self) {
        let _ = Command::new("/bin/launchctl")
            .args(["bootout", &self.domain])
            .arg(&self.plist)
            .status();
        let _ = Command::new("/bin/launchctl")
            .args(["unload"])
            .arg(&self.plist)
            .status();
    }
}

fn resume_from_login_item() -> Result<(), String> {
    let _system = System::open()?;
    let home = allocate_home()?;
    write_base_config(&home, false, "")?;
    let settings_path = home.join(".config").join("nimble").join("settings.toml");
    let mut settings = fs::read_to_string(&settings_path).map_err(|error| error.to_string())?;
    settings.push_str("\nstartAtLogin = true\n");
    fs::write(&settings_path, settings).map_err(|error| error.to_string())?;

    let app_data = home
        .join("Library")
        .join("Application Support")
        .join(nimble_lib::test_build::IDENTIFIER);
    fs::create_dir_all(&app_data).map_err(|error| error.to_string())?;
    fs::write(
        app_data.join("resume-window-management-at-login.json"),
        "true",
    )
    .map_err(|error| error.to_string())?;

    let agents = home.join("Library").join("LaunchAgents");
    fs::create_dir_all(&agents).map_err(|error| error.to_string())?;
    let label = nimble_lib::test_build::NAME;
    let plist_path = agents.join(format!("{label}.plist"));
    let plist = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n<key>Label</key><string>{label}</string>\n<key>ProgramArguments</key><array><string>{}</string><string>--nimble-login-item</string></array>\n<key>EnvironmentVariables</key><dict><key>HOME</key><string>{}</string></dict>\n<key>RunAtLoad</key><true/>\n</dict></plist>\n",
        env!("CARGO_BIN_EXE_nimble"),
        home.display()
    );
    fs::write(&plist_path, plist).map_err(|error| error.to_string())?;

    let uid = unsafe { libc::geteuid() };
    let domain = format!("gui/{uid}");
    let _guard = LaunchAgentGuard {
        domain: domain.clone(),
        plist: plist_path.clone(),
    };
    let status = Command::new("/bin/launchctl")
        .args(["bootstrap", &domain])
        .arg(&plist_path)
        .status()
        .map_err(|error| format!("Could not run launchctl bootstrap: {error}"))?;
    if !status.success() {
        return Err(format!("launchctl bootstrap failed with {status}."));
    }

    wait_within(
        Duration::from_secs(15),
        "Nimble resumes window management from the login item",
        || match nimble_cli(&home, &["status"]) {
            Ok(snapshot) => Ok(snapshot["ownership"] == "manager"),
            Err(_) => Ok(false),
        },
    )?;
    Ok(())
}
