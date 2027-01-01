use std::{
    fs,
    io::{BufRead, Write},
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

use serde_json::{Value, json};

use crate::{
    resize_limits, scrolling,
    session::{
        Frame, HIGHLIGHT_WIDTH, Image, LEADER_KEY, LOGIN_ARG, Nimble, SNIPPET, TEST_BUNDLE_A,
        TEST_BUNDLE_B, WAIT, add_snippet, allocate_home, nimble_cli,
        offers_the_front_app_s_snippets, report_folder, settled, title, wait_until, wait_within,
    },
    system::{System, announce_menu_bar_change},
};

type Case = fn() -> Result<(), String>;

pub const CASES: &[(&str, Case)] = &[
    ("accessibility and simulated input", smoke_access_and_keys),
    ("layouts and workspaces", layouts_and_workspaces),
    (
        "Scrolling keeps four windows in their places",
        scrolling_four_windows,
    ),
    (
        "a title rule floats only the window it names",
        title_rule_window,
    ),
    ("drag swap insert and zones", drag_swap_insert_and_zones),
    (
        "a move-key resize past an app's size limits holds the far edges",
        resize_past_the_size_limits,
    ),
    (
        "recovery after force quit and bring all back",
        recovery_and_bring_all_back,
    ),
    (
        "bench with two workspaces, landing and reapply",
        bench_two_workspaces_and_landing,
    ),
    (
        "leaders tap hold shortcut hyper and hide front",
        leaders_and_hide_front,
    ),
    (
        "a closing leader menu gives the keyboard back before it has faded",
        leader_menu_gives_the_keyboard_back,
    ),
    (
        "bar panels fullscreen highlight readings and awake",
        bar_panels_fullscreen_highlight_and_awake,
    ),
    (
        "bar clicks keep the app in front",
        bar_clicks_keep_the_app_in_front,
    ),
    (
        "hiding Nimble keeps the bar and highlight and not its window",
        hiding_nimble_keeps_the_bar_and_highlight,
    ),
    (
        "a click just above a bottom bar reaches the window there",
        click_above_a_bottom_bar,
    ),
    (
        "a snippet is pasted at the cursor and the clipboard restored",
        snippet_paste,
    ),
    ("resume from login item", resume_from_login_item),
    (
        "a login item starts Nimble without its window",
        login_item_starts_without_the_window,
    ),
    (
        "the pointer follows a window focused by a key",
        pointer_follows_focus,
    ),
    (
        "full screen and hiding an app leave other Workspaces hidden",
        windows_macos_puts_back_hide_again,
    ),
    (
        "Stage Manager leaves the chosen Workspace alone",
        stage_manager_keeps_the_workspace,
    ),
    ("an Open panel is not tiled", open_panel_is_not_tiled),
    (
        "a picture-in-picture video is not tiled or hidden",
        picture_in_picture_is_left_alone,
    ),
    (
        "floating windows stay above a tile that gets focus",
        floating_windows_stay_above_tiles,
    ),
];

const LEADER_MENU: &str = "Nimble leader";
const TOLERANCE: u32 = 6;
const GAP: i32 = 8;
const ACCORDION_PADDING: i32 = 30;
const STABLE: Duration = Duration::from_millis(350);
const HOVER_PANEL_CLOSES_WITHIN: Duration = Duration::from_secs(1);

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
        "version = 1\ninner = 8\nouter = 8\nlayout = \"tiles\"\nzoneLayout = \"thirds\"\naccordionPadding = 30\n\n[workspaces]\noverlay = \"\"\n\n[[workspaces.named]]\nname = \"1\"\n\n[[workspaces.named]]\nname = \"2\"\n",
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
    start_managed_with_tiling(bar_enabled, extra_leaders, "")
}

/// Like [`start_managed`], adding `extra_tiling` to the end of `tiling.toml`.
fn start_managed_with_tiling(
    bar_enabled: bool,
    extra_leaders: &str,
    extra_tiling: &str,
) -> Result<(System, Nimble), String> {
    let home = allocate_home()?;
    write_base_config(&home, bar_enabled, extra_leaders)?;
    if !extra_tiling.is_empty() {
        let tiling = home.join(".config").join("nimble").join("tiling.toml");
        let base = fs::read_to_string(&tiling).map_err(|error| error.to_string())?;
        fs::write(
            &tiling,
            format!(
                "{base}
{extra_tiling}"
            ),
        )
        .map_err(|error| error.to_string())?;
    }
    start_managed_in(home)
}

fn start_managed_in(home: PathBuf) -> Result<(System, Nimble), String> {
    let system = System::open()?;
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

pub fn observe_windows() -> Result<(), String> {
    let system = System::open()?;
    let bounds = system.display_bounds();
    let as_array = |frame: Frame| [frame.x, frame.y, frame.width, frame.height];
    let mut out = std::io::stdout().lock();
    for request in std::io::stdin().lock().lines() {
        request.map_err(|error| error.to_string())?;
        let frames =
            [title(1), title(2)].map(|name| system.frame(&name).ok().flatten().map(as_array));
        writeln!(
            out,
            "{}",
            json!({ "display": as_array(bounds), "windows": frames })
        )
        .and_then(|()| out.flush())
        .map_err(|error| error.to_string())?;
    }
    Ok(())
}

pub fn capture_comparison(binary: &Path, dest: &Path) -> Result<(), String> {
    let menu = MenuBarPreferences::hide()?;
    let system = System::open()?;
    menu.wait_hidden(&system)?;
    let home = allocate_home()?;
    write_base_config(&home, true, "")?;
    let nimble = Nimble::start_binary(home.clone(), binary)?;
    wait_until("the comparison build is answering CLI requests", || {
        nimble
            .cli(&["status"])
            .map(|status| status["host"] == "running")
    })?;
    nimble.cli(&["enable"])?;
    nimble.cli(&["workspace-switch", "1"])?;
    let _windows = nimble.open_windows(&system, 2)?;
    let bounds = system.display_bounds();
    let bar = wait_for_painted_bar(&system)?;
    fs::create_dir_all(dest).map_err(|error| error.to_string())?;
    system.capture_to(&dest.join("bar.png"))?;

    nimble.cli(&["choose-layout"])?;
    wait_stable("the native bar opens its Overview panel", || {
        Ok(system
            .visible_frame("Workspace bar", 1, bar.height + 40)
            .is_some())
    })
    .inspect_err(|_| {
        let _ = system.capture_to(&dest.join("panel-missing.png"));
    })?;
    system.capture_to(&dest.join("panel.png"))?;
    system.tap("Escape")?;
    wait_stable("the Overview panel closes", || {
        Ok(system
            .visible_frame("Workspace bar", 1, 1)
            .is_some_and(|frame| frame.near(bar, TOLERANCE)))
    })?;

    system.focus(&title(1))?;
    let first = require_frame(&system, &title(1))?;
    wait_until("the first fixture window has the red focus outline", || {
        highlighted(&system, first)
    })?;
    system.capture_to(&dest.join("highlight.png"))?;

    let colour = |x, y| -> Result<[u8; 3], String> {
        system
            .capture()?
            .pixel(x, y)
            .ok_or_else(|| "The screenshot is too small.".into())
    };
    let plain = colour(first.x + first.width / 2, first.y + first.height / 2)?;
    let drop = (
        bounds.x + bounds.width * 5 / 6,
        bounds.y + bounds.height / 2,
    );
    system.drag(
        (first.x + first.width / 2, first.y + 12),
        drop,
        true,
        || {
            let shown = wait_stable("the zone preview tints the target zone", || {
                let now = colour(drop.0, drop.1 + bounds.height / 4)?;
                if now[2].abs_diff(plain[2]) > 12 && now[2] > 100 {
                    Ok(true)
                } else {
                    Err(format!("{plain:?} became {now:?}."))
                }
            });
            system.capture_to(&dest.join("zone-preview.png"))?;
            shown
        },
    )
}

/// Captures the light and dark bar and panel gallery from a fresh session.
/// It relaunches the build for every layout, so the runner gives it a longer
/// limit than `capture_comparison`.
pub fn capture_gallery(binary: &Path, dest: &Path) -> Result<(), String> {
    let menu = MenuBarPreferences::hide()?;
    let system = System::open()?;
    menu.wait_hidden(&system)?;
    let home = allocate_home()?;
    write_base_config(&home, true, "")?;
    let nimble = Nimble::start_binary(home.clone(), binary)?;
    wait_until("the gallery build is answering CLI requests", || {
        nimble
            .cli(&["status"])
            .map(|status| status["host"] == "running")
    })?;
    nimble.cli(&["enable"])?;
    nimble.cli(&["workspace-switch", "1"])?;
    let _windows = nimble.open_windows(&system, 2)?;
    wait_for_painted_bar(&system)?;
    fs::create_dir_all(dest).map_err(|error| error.to_string())?;
    capture_bar_gallery(nimble, binary, &system, &home, dest)
}

const BAR_LAYOUTS: [&str; 4] = ["capsules", "full", "rail-left", "rail-right"];
const BAR_PANELS: [&str; 7] = [
    "overview", "cpu", "memory", "aiUsage", "battery", "volume", "clock",
];

/// Captures every bar layout, and every panel from the full bar, in light
/// and dark, as `bar-<appearance>-<layout>.png` and
/// `panel-<appearance>-<panel>.png`. Rails also show their notch tab.
fn capture_bar_gallery(
    mut nimble: Nimble,
    binary: &Path,
    system: &System,
    home: &Path,
    dest: &Path,
) -> Result<(), String> {
    let state = nimble.request(&json!({ "probe": "barState" }))?;
    let display = state["panels"]
        .as_array()
        .and_then(|panels| panels.iter().find(|panel| panel["primary"] == true))
        .and_then(|panel| panel["displayId"].as_str())
        .ok_or("No primary Workspace bar to capture.")?
        .to_owned();
    let appearance = Appearance::remember()?;
    let mut missing = Vec::new();
    for layout in BAR_LAYOUTS {
        nimble = relaunch_with_layout(nimble, binary, system, home, dest, &display, layout)?;
        for dark in [false, true] {
            appearance.set(dark)?;
            prepare_gallery_shot(system)?;
            let shot = dest.join(format!("bar-{}-{layout}.png", shade(dark)));
            if let Err(error) = take_gallery_shot(system, &shot) {
                missing.push(format!("{} {layout} bar: {error}", shade(dark)));
            }
        }
    }
    nimble = relaunch_with_layout(nimble, binary, system, home, dest, &display, "full")?;
    for dark in [false, true] {
        appearance.set(dark)?;
        prepare_gallery_shot(system)?;
        for panel in BAR_PANELS {
            let shot = dest.join(format!("panel-{}-{panel}.png", shade(dark)));
            let opened = nimble
                .request(&json!({ "probe": "barOpenPanel", "panel": panel }))
                .and_then(|_| {
                    wait_stable(&format!("the {panel} panel opens"), || {
                        let state = nimble.request(&json!({ "probe": "barState" }))?;
                        Ok(state["panels"]
                            .as_array()
                            .is_some_and(|panels| panels.iter().any(|open| open["panel"] == panel)))
                    })
                })
                .and_then(|()| take_gallery_shot(system, &shot));
            if let Err(error) = opened {
                if !shot.exists() {
                    let _ = system.capture_to(&shot);
                }
                missing.push(format!("{} {panel} panel: {error}", shade(dark)));
            }
            let _ = nimble.request(&json!({ "probe": "barClosePanel" }));
        }
    }
    if !missing.is_empty() {
        return Err(format!(
            "Some gallery captures are not trustworthy: {}",
            missing.join("; ")
        ));
    }
    Ok(())
}

/// Readies the screen for gallery captures after a relaunch or an
/// appearance change: the bar holds still, both fixture windows have
/// repainted, and Test window 1 has focus, so base and branch captures show
/// the same window focused. Finder comes to the front first, so the fixture
/// app always activates afresh and the bar's front app widget shows it,
/// whichever app was in front when the build started.
fn prepare_gallery_shot(system: &System) -> Result<(), String> {
    wait_for_settled_bar(system)?;
    wait_stable_within(
        Duration::from_secs(30),
        "both fixture windows repaint",
        || {
            let image = system.capture()?;
            Ok(fixtures_painted(system, &image)?.is_ok())
        },
    )
    .inspect_err(|_| {
        let _ = system.capture_to(&report_folder().join("gallery-unpainted.png"));
    })
    .map_err(|error| format!("{error} On-screen windows: {}", system.describe_windows()))?;
    activate_finder(system)?;
    system.focus(&title(1))?;
    wait_until("the test app is the front app", || {
        Ok(system.frontmost_bundle_id().as_deref() == Some(TEST_BUNDLE_A))
    })?;
    system.pointer_away_from_bar()?;
    // Let the bar repaint its front app widget for the activation.
    std::thread::sleep(Duration::from_millis(500));
    Ok(())
}

fn activate_finder(system: &System) -> Result<(), String> {
    let status = Command::new("/usr/bin/osascript")
        .args(["-e", "tell application \"Finder\" to activate"])
        .status()
        .map_err(|error| error.to_string())?;
    if !status.success() {
        return Err("Could not bring Finder to the front.".into());
    }
    wait_until("Finder is the front app", || {
        Ok(system.frontmost_bundle_id().as_deref() == Some("com.apple.finder"))
    })
}

/// Saves the screen to `shot` once it holds a trustworthy gallery picture:
/// the menu bar hidden, the bar on screen and painted, both fixture windows
/// painted rather than hidden under a blank surface, and the focus outline
/// around Test window 1. The last capture stays at `shot` either way.
fn take_gallery_shot(system: &System, shot: &Path) -> Result<(), String> {
    let mut problem = String::new();
    wait_stable_within(
        Duration::from_secs(20),
        &format!("a settled capture for {}", shot.display()),
        || {
            let image = system.capture_kept(shot)?;
            let verdict = gallery_problem(system, &image)?;
            problem = verdict.clone().unwrap_or_default();
            Ok(verdict.is_none())
        },
    )
    .map_err(|error| format!("{error} Last problem: {problem}"))
}

fn gallery_problem(system: &System, image: &Image) -> Result<Option<String>, String> {
    if system.menu_bar_visible() {
        return Ok(Some("the menu bar is showing".into()));
    }
    let Some(bar) = system.visible_frame("Workspace bar", 1, 1) else {
        return Ok(Some("the Workspace bar is not on screen".into()));
    };
    if !painted(image, bar) {
        return Ok(Some(format!(
            "the Workspace bar at {bar:?} is one flat colour"
        )));
    }
    if let Err(problem) = fixtures_painted(system, image)? {
        return Ok(Some(problem));
    }
    let first = require_frame(system, &title(1))?;
    if outlined_sides(image, first) < 3 {
        return Ok(Some(format!("{} has no focus outline", title(1))));
    }
    Ok(None)
}

/// Checks that each fixture window shows its blue body in the lower part of
/// its frame, which no bar panel reaches. A blank surface over the screen,
/// or a window not yet repainted, fails it.
fn fixtures_painted(system: &System, image: &Image) -> Result<Result<(), String>, String> {
    for number in [1, 2] {
        let name = title(number);
        let frame = require_frame(system, &name)?;
        let points = [
            (frame.x + frame.width / 4, frame.y + frame.height * 3 / 4),
            (frame.x + frame.width / 2, frame.y + frame.height * 3 / 4),
            (
                frame.x + frame.width * 3 / 4,
                frame.y + frame.height * 3 / 4,
            ),
        ];
        let blue = points.into_iter().all(|(x, y)| {
            image.pixel(x, y).is_some_and(|[red, green, blue]| {
                blue > green.saturating_add(20) && green > red.saturating_add(20)
            })
        });
        if !blue {
            return Ok(Err(format!("{name} at {frame:?} is not painted on screen")));
        }
    }
    Ok(Ok(()))
}

/// Whether the bar's frame shows anything besides one flat colour. It
/// scans every point, because a rail layout's top frame is mostly
/// transparent and holds only the small Workspace pill.
fn painted(image: &Image, frame: Frame) -> bool {
    let distance = |a: [u8; 3], b: [u8; 3]| -> u32 {
        a.iter()
            .zip(b)
            .map(|(&one, other)| u32::from(one.abs_diff(other)))
            .sum()
    };
    let mut seen = None;
    for y in frame.y..frame.y + frame.height {
        for x in frame.x..frame.x + frame.width {
            let Some(colour) = image.pixel(x, y) else {
                continue;
            };
            match seen {
                None => seen = Some(colour),
                Some(first) if distance(first, colour) > 60 => return true,
                Some(_) => {}
            }
        }
    }
    false
}

/// How many sides of `around` carry the red focus outline. A panel may
/// cover one side.
fn outlined_sides(image: &Image, around: Frame) -> usize {
    let out = HIGHLIGHT_WIDTH / 2;
    let (middle, centre) = (around.x + around.width / 2, around.y + around.height / 2);
    [
        (middle, around.y - out),
        (middle, around.y + around.height + out - 1),
        (around.x - out, centre),
        (around.x + around.width + out - 1, centre),
    ]
    .into_iter()
    .filter(|&(x, y)| {
        image
            .pixel(x, y)
            .is_some_and(|[red, green, blue]| red > 200 && green < 80 && blue < 80)
    })
    .count()
}

fn shade(dark: bool) -> &'static str {
    if dark { "dark" } else { "light" }
}

/// Waits until the bar's window holds still on screen with the menu bar
/// hidden. Unlike `wait_for_painted_bar`, it checks nothing about the test
/// windows, which a relaunch may have moved, or about how a layout shows
/// Workspaces.
fn wait_for_settled_bar(system: &System) -> Result<(), String> {
    system.pointer_away_from_bar()?;
    let mut last = None;
    wait_stable_within(
        Duration::from_secs(30),
        "the Workspace bar holds still on screen",
        || {
            if system.menu_bar_visible() {
                last = None;
                return Ok(false);
            }
            let now = system.visible_frame("Workspace bar", 1, 1);
            let settled = now.is_some() && now == last;
            last = now;
            Ok(settled)
        },
    )
    .inspect_err(|_| {
        let _ = system.capture_to(&report_folder().join("bar-missing.png"));
    })
    .map_err(|error| format!("{error} On-screen windows: {}", system.describe_windows()))?;
    // Let the page paint the layout the window has just taken.
    std::thread::sleep(Duration::from_millis(500));
    Ok(())
}

/// Quits `nimble`, saves `layout` for `display` with the AI usage widget on
/// so its panel can open, and starts the build again. Nimble has moved its
/// settings under `[settings]` by now, so the change edits the file it wrote
/// rather than writing the first-launch shape, which it would reject and
/// replace with the last good copy. Base and branch builds read it alike. On failure
/// it saves a screenshot, the settings file and the last bar state.
fn relaunch_with_layout(
    nimble: Nimble,
    binary: &Path,
    system: &System,
    home: &Path,
    dest: &Path,
    display: &str,
    layout: &str,
) -> Result<Nimble, String> {
    nimble.stop()?;
    let settings = home.join(".config").join("nimble").join("settings.toml");
    let current = fs::read_to_string(&settings).map_err(|error| error.to_string())?;
    let next = nimble_lib::test_build::bar_layout_settings(&current, display, layout)?;
    fs::write(&settings, next).map_err(|error| error.to_string())?;
    let mut nimble = Nimble::start_binary(home.to_owned(), binary)?;
    wait_until("the relaunched build is answering CLI requests", || {
        nimble
            .cli(&["status"])
            .map(|status| status["host"] == "running")
    })?;
    nimble.cli(&["enable"])?;
    nimble.cli(&["workspace-switch", "1"])?;
    let mut last = Value::Null;
    let switched = wait_stable_within(
        Duration::from_secs(30),
        &format!("the bar opens in the {layout} layout"),
        || {
            last = nimble.request(&json!({ "probe": "barState" }))?;
            Ok(last["panels"].as_array().is_some_and(|panels| {
                panels
                    .iter()
                    .any(|panel| panel["displayId"] == display && panel["layout"] == layout)
            }))
        },
    );
    if let Err(error) = switched {
        let _ = system.capture_to(&dest.join(format!("layout-{layout}-missing.png")));
        let _ = fs::copy(
            &settings,
            dest.join(format!("layout-{layout}-settings.toml")),
        );
        let _ = fs::write(
            dest.join(format!("layout-{layout}-bar-state.json")),
            serde_json::to_string_pretty(&last).unwrap_or_default(),
        );
        return Err(error);
    }
    Ok(nimble)
}

/// The system's light or dark appearance, put back when dropped.
struct Appearance(bool);

impl Appearance {
    fn remember() -> Result<Self, String> {
        Ok(Self(Self::dark()?))
    }

    fn dark() -> Result<bool, String> {
        let output = Command::new("/usr/bin/osascript")
            .args([
                "-e",
                "tell application \"System Events\" to tell appearance preferences to get dark mode",
            ])
            .output()
            .map_err(|error| error.to_string())?;
        Ok(String::from_utf8_lossy(&output.stdout).trim() == "true")
    }

    fn set(&self, dark: bool) -> Result<(), String> {
        let status = Command::new("/usr/bin/osascript")
            .args([
                "-e",
                &format!(
                    "tell application \"System Events\" to tell appearance preferences to set dark mode to {dark}"
                ),
            ])
            .status()
            .map_err(|error| error.to_string())?;
        if !status.success() {
            return Err(format!(
                "Could not switch to {} mode.",
                if dark { "dark" } else { "light" }
            ));
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
        Ok(())
    }
}

impl Drop for Appearance {
    fn drop(&mut self) {
        let _ = self.set(self.0);
    }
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
    overlap_w == 0
        || overlap_h == 0
        || (overlap_w <= 64 && overlap_h <= bounds.height / 4 && overlap_w * overlap_h <= 64 * 64)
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
    system.tap(LEADER_KEY)?;
    wait_until("the tap leader menu opens after one tap", || {
        system.shown(LEADER_MENU)
    })
}

fn dismiss_leader(system: &System) -> Result<(), String> {
    if !system.shown(LEADER_MENU)? {
        return Ok(());
    }
    system.tap("Escape")?;
    wait_until("the leader menu closes after one Escape", || {
        system.shown(LEADER_MENU).map(|shown| !shown)
    })
}

fn wait_for_input(nimble: &mut Nimble) -> Result<(), String> {
    wait_until("Nimble has an active keyboard event tap", || {
        let status = nimble
            .request(&json!({ "probe": "leaderRequest", "request": { "kind": "status" } }))?;
        if status["nativeInput"] == true && status["error"].is_null() {
            Ok(true)
        } else {
            Err(format!("Input status: {status}"))
        }
    })
}

fn smoke_access_and_keys() -> Result<(), String> {
    let (system, mut nimble) = start_managed(false, "")?;
    wait_for_input(&mut nimble)?;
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

fn wait_stable(what: &str, check: impl FnMut() -> Result<bool, String>) -> Result<(), String> {
    wait_stable_within(WAIT, what, check)
}

fn wait_stable_within(
    limit: Duration,
    what: &str,
    mut check: impl FnMut() -> Result<bool, String>,
) -> Result<(), String> {
    let mut matched_since = None;
    wait_within(limit, what, || match check() {
        Ok(true) => Ok(matched_since
            .get_or_insert_with(std::time::Instant::now)
            .elapsed()
            >= STABLE),
        other => {
            matched_since = None;
            other
        }
    })
}

fn wait_frames(system: &System, what: &str, expected: &[(&str, Frame)]) -> Result<(), String> {
    wait_stable(what, || {
        for (name, frame) in expected {
            let actual = require_frame(system, name)?;
            if !actual.near(*frame, TOLERANCE) {
                return Err(format!("{name}: expected {frame:?}, found {actual:?}"));
            }
        }
        Ok(true)
    })
}

fn split_frames(area: Frame, count: i32, vertical: bool) -> Vec<Frame> {
    let span = if vertical { area.height } else { area.width };
    let available = span - (count - 1) * GAP;
    (0..count)
        .map(|index| {
            let start = available * index / count;
            let length = available * (index + 1) / count - start;
            let offset = start + index * GAP;
            if vertical {
                Frame {
                    y: area.y + offset,
                    height: length,
                    ..area
                }
            } else {
                Frame {
                    x: area.x + offset,
                    width: length,
                    ..area
                }
            }
        })
        .collect()
}

fn wait_slots(
    system: &System,
    what: &str,
    names: &[String],
    expected: &[Frame],
) -> Result<(), String> {
    wait_stable(what, || {
        let actual = names
            .iter()
            .map(|name| require_frame(system, name))
            .collect::<Result<Vec<_>, _>>()?;
        let mut remaining = expected.to_vec();
        for frame in &actual {
            let Some(index) = remaining
                .iter()
                .position(|expected| expected.near(*frame, TOLERANCE))
            else {
                return Err(format!("Expected {expected:?}, found {actual:?}"));
            };
            remaining.swap_remove(index);
        }
        Ok(remaining.is_empty())
    })
}

fn layouts_and_workspaces() -> Result<(), String> {
    let (system, mut nimble) = start_managed(false, "")?;
    let bounds = system.display_bounds();
    let windows = nimble.open_windows(&system, 1)?;
    wait_stable("single tiled window fills the display work area", || {
        let frame = require_frame(&system, &title(1))?;
        Ok(frame.width > bounds.width - 80 && frame.height > bounds.height - 160)
    })?;
    let full = require_frame(&system, &title(1))?;
    if std::env::var("NIMBLE_MACOS_LAYOUT_NEGATIVE_CONTROL").as_deref() == Ok("1") {
        nimble.request(
            &json!({ "probe": "barSetLayout", "workspace": "1", "layout": "accordion" }),
        )?;
    }

    let pair = [title(1), title(2)];
    let halves = split_frames(full, 2, false);
    let thirds = split_frames(full, 3, false);
    windows.tell("open")?;
    wait_slots(
        &system,
        "two tiles fill the width with the configured gap",
        &pair,
        &halves,
    )?;

    system.focus(&pair[0])?;
    let mut first = require_frame(&system, &pair[0])?;
    let mut second = require_frame(&system, &pair[1])?;
    first.width += 50;
    second.width -= 50;
    if first.x < second.x {
        second.x += 50;
    } else {
        first.x -= 50;
    }
    nimble.cli(&["resize", "grow"])?;
    wait_frames(
        &system,
        "resize transfers fifty points between tiles",
        &[(&pair[0], first), (&pair[1], second)],
    )?;
    nimble.cli(&["balance"])?;
    wait_slots(&system, "balance restores both halves", &pair, &halves)?;

    windows.tell("open")?;
    wait_slots(
        &system,
        "three tiles fill the work area",
        &[title(1), title(2), title(3)],
        &thirds,
    )?;
    system.focus(&title(3))?;
    nimble.cli(&["close-window"])?;
    wait_until("the third tile closes", || {
        Ok(system.frame(&title(3))?.is_none())
    })?;
    wait_slots(
        &system,
        "closing a tile restores both halves",
        &pair,
        &halves,
    )?;

    nimble.request(&json!({ "probe": "barSetLayout", "workspace": "1", "layout": "accordion" }))?;
    let accordion_pair = [
        Frame {
            width: full.width - ACCORDION_PADDING,
            ..full
        },
        Frame {
            x: full.x + ACCORDION_PADDING,
            width: full.width - ACCORDION_PADDING,
            ..full
        },
    ];
    wait_slots(
        &system,
        "both accordion windows overlap with exposed edges",
        &pair,
        &accordion_pair,
    )?;
    windows.tell("open")?;
    wait_stable(
        "a third accordion window joins the stack without tiling",
        || {
            let frames = [title(1), title(2), title(4)].map(|name| require_frame(&system, &name));
            let [a, b, c] = frames;
            let mut frames = [a?, b?, c?];
            frames.sort_by_key(|frame| (frame.x, frame.width));
            let has_edge = |edge: Frame| frames.iter().any(|frame| frame.near(edge, TOLERANCE));
            Ok(accordion_pair.into_iter().all(has_edge)
                && frames.into_iter().any(|frame| {
                    (0..=2).any(|offset| {
                        frame.near(
                            Frame {
                                x: full.x + offset * ACCORDION_PADDING,
                                width: full.width - 2 * ACCORDION_PADDING,
                                ..full
                            },
                            TOLERANCE,
                        )
                    })
                }))
        },
    )?;
    windows.tell("close 4")?;
    wait_until("the third accordion window closes", || {
        Ok(system.frame(&title(4))?.is_none())
    })?;
    wait_slots(
        &system,
        "closing an accordion window restores its two frames",
        &pair,
        &accordion_pair,
    )?;
    let accordion = require_frame(&system, &pair[0])?;
    system.set_frame(
        &pair[0],
        Frame {
            width: accordion.width - 100,
            ..accordion
        },
    )?;
    wait_frames(
        &system,
        "a hand resize snaps back in Accordion",
        &[(&pair[0], accordion)],
    )?;

    nimble.request(&json!({ "probe": "barSetLayout", "workspace": "1", "layout": "zones" }))?;
    wait_slots(
        &system,
        "two windows occupy the first two thirds, not two tiles",
        &pair,
        &thirds[..2],
    )?;
    windows.tell("open")?;
    wait_slots(
        &system,
        "opening a window fills the third zone",
        &[title(1), title(2), title(5)],
        &thirds,
    )?;
    windows.tell("close 5")?;
    wait_until("the third zone window closes", || {
        Ok(system.frame(&title(5))?.is_none())
    })?;
    wait_slots(
        &system,
        "closing a zone window leaves its zone empty",
        &pair,
        &thirds[..2],
    )?;
    let zoned = require_frame(&system, &pair[0])?;
    system.set_frame(
        &pair[0],
        Frame {
            width: zoned.width + 100,
            ..zoned
        },
    )?;
    wait_frames(
        &system,
        "a hand resize snaps back to the zone",
        &[(&pair[0], zoned)],
    )?;

    nimble.request(&json!({ "probe": "barSetLayout", "workspace": "1", "layout": "tiles" }))?;
    wait_slots(
        &system,
        "tiles are restored before switching Workspaces",
        &pair,
        &halves,
    )?;
    let tiled = [
        require_frame(&system, &pair[0])?,
        require_frame(&system, &pair[1])?,
    ];
    windows.freeze(Duration::from_millis(800))?;
    nimble.cli(&["workspace-switch", "2"])?;
    wait_until("switching to Workspace 2 parks Workspace 1 windows", || {
        let first = require_frame(&system, &title(1))?;
        let second = require_frame(&system, &title(2))?;
        Ok(is_parked(first, bounds) && is_parked(second, bounds))
    })?;

    nimble.cli(&["workspace-switch", "1"])?;
    wait_frames(
        &system,
        "switching back restores both tile frames",
        &[(&pair[0], tiled[0]), (&pair[1], tiled[1])],
    )?;

    system.focus(&title(2))?;
    nimble.cli(&["workspace-send", "2"])?;
    wait_until(
        "sending window 2 leaves window 1 full width on Workspace 1",
        || {
            let first = require_frame(&system, &title(1))?;
            let second = require_frame(&system, &title(2))?;
            Ok(first.near(full, TOLERANCE) && is_parked(second, bounds))
        },
    )?;

    nimble.cli(&["workspace-switch", "2"])?;
    wait_until("Workspace 2 shows the sent window full width", || {
        let first = require_frame(&system, &title(1))?;
        let second = require_frame(&system, &title(2))?;
        Ok(is_parked(first, bounds) && second.near(full, TOLERANCE))
    })?;
    Ok(())
}

fn scrolling_four_windows() -> Result<(), String> {
    let (system, mut nimble) = start_managed(false, "")?;
    let bounds = system.display_bounds();
    let _windows = nimble.open_windows(&system, 4)?;
    wait_until("Nimble tiles the four windows", || {
        Ok(nimble.cli(&["status"])?["tiledWindows"] == 4)
    })?;
    nimble.request(&json!({ "probe": "barSetLayout", "workspace": "1", "layout": "scrolling" }))?;
    scrolling::four_windows(&system, nimble, TOLERANCE, |name| {
        Ok(is_parked(require_frame(&system, name)?, bounds))
    })
}

/// A rule that names a title floats that window and leaves the app's other
/// windows tiled.
fn title_rule_window() -> Result<(), String> {
    let (system, nimble) = start_managed_with_tiling(
        false,
        "",
        &format!(
            "[[rules]]\ntitleRegex = \"^{}$\"\nmanage = \"float\"\n",
            title(3)
        ),
    )?;
    let windows = nimble.open_windows(&system, 2)?;
    nimble.keeps_tiling(2)?;
    windows.tell("open")?;
    wait_until("the window the rule names opens", || {
        Ok(system.frame(&title(3))?.is_some())
    })?;
    nimble.keeps_tiling(2)?;
    windows.tell("open")?;
    wait_until("a fourth window opens", || {
        Ok(system.frame(&title(4))?.is_some())
    })?;
    nimble.keeps_tiling(3)
}

fn wait_dragged(system: &System, name: &str, from: Frame, to_x: i32) -> Result<(), String> {
    wait_stable(&format!("{name} follows the pointer"), || {
        let now = require_frame(system, name)?;
        if (now.x + now.width / 2).abs_diff(to_x) <= 100 {
            Ok(true)
        } else {
            Err(format!("{from:?} became {now:?}."))
        }
    })
}

fn resize_past_the_size_limits() -> Result<(), String> {
    let (system, nimble) = start_managed_with_tiling(false, "", &resize_limits::float_rule())?;
    let windows = nimble.open_windows(&system, 1)?;
    resize_limits::far_edges_stay(&system, &nimble, &windows)
}

fn drag_swap_insert_and_zones() -> Result<(), String> {
    let (system, mut nimble) = start_managed(false, "")?;
    let _windows = nimble.open_windows(&system, 2)?;
    let bounds = system.display_bounds();
    wait_stable("two windows occupy level side-by-side tiles", || {
        let first = require_frame(&system, &title(1))?;
        let second = require_frame(&system, &title(2))?;
        Ok(
            (first.width + second.width + GAP).abs_diff(bounds.width - 2 * GAP) <= TOLERANCE
                && first.y.abs_diff(second.y) <= TOLERANCE
                && first.height.abs_diff(second.height) <= TOLERANCE
                && (first.x - second.x).abs() > 200,
        )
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
        || {
            let to_x = right_frame.x + right_frame.width / 2;
            wait_dragged(&system, &left_title, left_frame, to_x)
        },
    )?;
    wait_frames(
        &system,
        "drag to swap exchanges the complete tile frames",
        &[(&left_title, right_frame), (&right_title, left_frame)],
    )?;

    let area = Frame {
        width: right_frame.x + right_frame.width - left_frame.x,
        ..left_frame
    };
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
        || {
            let to_x = left_now.x + left_now.width / 2;
            wait_dragged(&system, &left_title, right_now, to_x)
        },
    )?;
    let rows = split_frames(area, 2, true);
    wait_frames(
        &system,
        "edge insertion settles into two full-width rows",
        &[(&right_title, rows[0]), (&left_title, rows[1])],
    )?;

    let dragged_start = require_frame(&system, &left_title)?;
    let thirds = split_frames(area, 3, false);
    let right_zone = thirds[2];
    let zone_target = (
        right_zone.x + right_zone.width / 2,
        area.y + area.height / 2,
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
    wait_frames(
        &system,
        "Command-drag settles in the right third and assigns the other window to the first zone",
        &[(&left_title, right_zone), (&right_title, thirds[0])],
    )?;
    Ok(())
}

fn recovery_and_bring_all_back() -> Result<(), String> {
    let (system, nimble) = start_managed(false, "")?;
    let bounds = system.display_bounds();
    let _windows = nimble.open_windows(&system, 2)?;
    let names = [title(1), title(2)];
    wait_stable("both windows fill Workspace 1 in two tiles", || {
        let first = require_frame(&system, &names[0])?;
        let second = require_frame(&system, &names[1])?;
        Ok(!is_parked(first, bounds)
            && !is_parked(second, bounds)
            && (first.width + second.width + GAP).abs_diff(bounds.width - 2 * GAP) <= TOLERANCE)
    })?;
    let tiled = [
        require_frame(&system, &names[0])?,
        require_frame(&system, &names[1])?,
    ];

    nimble.cli(&["workspace-switch", "2"])?;
    wait_stable("windows are hidden on Workspace 1", || {
        let first = require_frame(&system, &title(1))?;
        let second = require_frame(&system, &title(2))?;
        Ok(is_parked(first, bounds) && is_parked(second, bounds))
    })?;

    let home = nimble.force_quit()?;
    let relaunched = Nimble::start_in(home)?;
    wait_frames(
        &system,
        "relaunch restores both windows to their tiles",
        &[(&names[0], tiled[0]), (&names[1], tiled[1])],
    )?;

    relaunched.cli(&["disable"])?;
    let restored = [
        require_frame(&system, &names[0])?,
        require_frame(&system, &names[1])?,
    ];
    relaunched.cli(&["enable"])?;
    relaunched.cli(&["workspace-switch", "1"])?;
    wait_until("management re-enables cleanly", || {
        let status = relaunched.cli(&["status"])?;
        Ok(status["ownership"] == "manager" && status["workspaceMode"] == "isolated")
    })?;
    relaunched.cli(&["workspace-switch", "2"])?;
    wait_stable("windows hide again before Bring all windows back", || {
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
    wait_frames(
        &system,
        "Bring all windows back restores both unowned frames",
        &[(&names[0], restored[0]), (&names[1], restored[1])],
    )?;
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
    wait_until("Nimble can switch with both new apps open", || {
        nimble.cli(&["workspace-switch", "1"]).map(|_| true)
    })?;
    wait_stable("both Bench apps are tiled on Workspace 1", || {
        let first = require_frame(&system, "BenchA 1")?;
        let second = require_frame(&system, "BenchB 1")?;
        Ok(!is_parked(first, bounds)
            && !is_parked(second, bounds)
            && (first.width + second.width + GAP).abs_diff(bounds.width - 2 * GAP) <= TOLERANCE)
    })?;
    let started = nimble.activate_bench("two-workspaces")?;
    let run_id = &started["id"];
    wait_until("the requested Bench activation finishes", || {
        let run = nimble.request(&json!({ "kind": "activation" }))?;
        if !run_id.is_null() && run["id"] == *run_id && run["state"] == "finished" {
            Ok(true)
        } else {
            Err(format!("Started: {started}; current activation: {run}"))
        }
    })?;

    wait_until(
        "Bench lands on Workspace 2 with BenchB focused and BenchA parked",
        || {
            let status = nimble.cli(&["status"])?;
            let frame_a = require_frame(&system, "BenchA 1")?;
            let frame_b = require_frame(&system, "BenchB 1")?;
            let front = system.focused()?;
            if focused_workspace(&status).as_deref() == Some("2")
                && is_parked(frame_a, bounds)
                && !is_parked(frame_b, bounds)
                && front == "BenchB 1"
            {
                Ok(true)
            } else {
                Err(format!(
                    "BenchA: {frame_a:?}, BenchB: {frame_b:?}, front: {front:?}, status: {status}"
                ))
            }
        },
    )?;

    nimble.cli(&["workspace-switch", "1"])?;
    wait_until("Workspace 1 holds BenchA", || {
        let frame_a = require_frame(&system, "BenchA 1")?;
        let frame_b = require_frame(&system, "BenchB 1")?;
        Ok(!is_parked(frame_a, bounds) && is_parked(frame_b, bounds))
    })?;

    // Bring BenchB to Workspace 1 with focus, so Reapply hides the focused window.
    nimble.cli(&["workspace-switch", "2"])?;
    system.focus("BenchB 1")?;
    nimble.cli(&["workspace-send-and-follow", "1"])?;
    wait_until("BenchB joins BenchA on Workspace 1 with focus", || {
        let status = nimble.cli(&["status"])?;
        let frame_a = require_frame(&system, "BenchA 1")?;
        let frame_b = require_frame(&system, "BenchB 1")?;
        let front = system.focused()?;
        if focused_workspace(&status).as_deref() == Some("1")
            && !is_parked(frame_a, bounds)
            && !is_parked(frame_b, bounds)
            && front == "BenchB 1"
        {
            Ok(true)
        } else {
            Err(format!(
                "BenchA: {frame_a:?}, BenchB: {frame_b:?}, front: {front:?}, status: {status}"
            ))
        }
    })?;

    nimble.cli(&["bench-reapply"])?;
    wait_until(
        "Reapply parks the focused BenchB on Workspace 2 and focuses BenchA",
        || {
            let run = nimble.request(&json!({ "kind": "activation" }))?;
            let status = nimble.cli(&["status"])?;
            let frame_a = require_frame(&system, "BenchA 1")?;
            let frame_b = require_frame(&system, "BenchB 1")?;
            let front = system.focused()?;
            let front_app = system.frontmost_bundle_id();
            if run["state"] == "finished"
                && focused_workspace(&status).as_deref() == Some("1")
                && !is_parked(frame_a, bounds)
                && is_parked(frame_b, bounds)
                && front == "BenchA 1"
                && front_app.as_deref() == Some(TEST_BUNDLE_A)
            {
                Ok(true)
            } else {
                Err(format!(
                    "BenchA: {frame_a:?}, BenchB: {frame_b:?}, front: {front:?} ({front_app:?}), run: {run}, status: {status}"
                ))
            }
        },
    )?;
    Ok(())
}

fn leader_menu_gives_the_keyboard_back() -> Result<(), String> {
    const FADE: u64 = 400;
    const TRIES: usize = 4;
    let home = allocate_home()?;
    let marker = home.join("cut-ran");
    write_base_config(
        &home,
        false,
        &format!(
            "m = {{ label = \"Mark\", run = \"touch '{}'\" }}\n",
            marker.display()
        ),
    )?;
    let (system, mut nimble) = start_managed_in(home)?;
    let bounds = system.display_bounds();
    let mut windows = nimble.open_windows(&system, 1)?;
    wait_for_input(&mut nimble)?;
    wait_stable("the test window is tiled", || {
        Ok(require_frame(&system, &title(1))?.width > bounds.width - 80)
    })?;
    system.focus(&title(1))?;
    system.tap("s")?;
    wait_until("the test window gets a key", || {
        let field = windows.field(1)?;
        if field["text"] == "s" {
            Ok(true)
        } else {
            Err(format!(
                "Its field is {field}, and {:?} is in front.",
                system.frontmost_bundle_id()
            ))
        }
    })?;

    let closing = [
        json!({ "kind": "dismiss", "leaveMs": FADE }),
        json!({ "kind": "run", "leaderId": "main", "keys": ["m"], "leaveMs": FADE }),
    ];
    for request in closing {
        let mut early = false;
        let mut seen = Vec::new();
        for _ in 0..TRIES {
            let before = windows.field(1)?["text"].clone();
            let _ = fs::remove_file(&marker);
            open_tap_leader(&system)?;
            let started = std::time::Instant::now();
            nimble.request(&json!({ "probe": "leaderRequest", "request": request }))?;
            while !early && started.elapsed() < Duration::from_millis(FADE) {
                system.tap("s")?;
                let typed = windows.field(1)?["text"] != before;
                let shown = system.shown(LEADER_MENU)?;
                let ran = request["kind"] == "dismiss" || marker.exists();
                let left = if request["kind"] == "dismiss" {
                    shown
                } else {
                    ran && !shown
                };
                let elapsed = started.elapsed();
                early = typed && left && elapsed < Duration::from_millis(FADE);
                seen.push(format!(
                    "typed {typed}, ran {ran}, menu shown {shown} after {elapsed:?}"
                ));
            }
            wait_until("the leader menu has faded", || {
                system.shown(LEADER_MENU).map(|shown| !shown)
            })?;
            if early {
                break;
            }
        }
        if !early {
            return Err(format!(
                "After {request} the keyboard or the menu did not leave in time: {}.",
                seen.join("; ")
            ));
        }
    }
    Ok(())
}

fn pasteboard(program: &str, text: &str) -> Result<String, String> {
    use std::io::Write;
    let mut child = std::process::Command::new(program)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .map_err(|error| format!("Could not run {program}. {error}"))?;
    if let Some(mut input) = child.stdin.take() {
        input
            .write_all(text.as_bytes())
            .map_err(|error| error.to_string())?;
    }
    let output = child
        .wait_with_output()
        .map_err(|error| error.to_string())?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn snippet_paste() -> Result<(), String> {
    const BEFORE: &str = "copied-before";
    let (system, mut nimble) = start_managed(false, "")?;
    let mut windows = nimble.open_windows(&system, 1)?;
    add_snippet(nimble.home())?;
    wait_for_input(&mut nimble)?;
    pasteboard("pbcopy", BEFORE)?;
    wait_until("the clipboard holds the text copied first", || {
        let now = pasteboard("pbpaste", "")?;
        if now == BEFORE {
            Ok(true)
        } else {
            Err(format!("It holds {now:?}."))
        }
    })?;
    settled("the test window is in its place", || {
        require_frame(&system, &title(1)).map(Some)
    })?;
    system.focus(&title(1))?;
    wait_until("the snippets for the app in front are offered", || {
        offers_the_front_app_s_snippets(&mut nimble)
    })?;
    open_tap_leader(&system)?;
    let paste = json!({ "kind": "pasteSnippet", "name": SNIPPET, "leaveMs": 0 });
    nimble.request(&json!({ "probe": "leaderRequest", "request": paste }))?;
    let mut expect = |text: &str| {
        wait_until(&format!("the test window holds {text}"), || {
            let field = windows.field(1)?;
            if field["text"] == text {
                Ok(true)
            } else {
                Err(format!(
                    "Its field is {field}, {:?} has focus and the leader menu is shown: {:?}.",
                    system.focused(),
                    system.shown(LEADER_MENU)
                ))
            }
        })
    };
    let clipboard_is_back = || {
        wait_until("the clipboard holds what it did before", || {
            let now = pasteboard("pbpaste", "")?;
            if now == BEFORE {
                Ok(true)
            } else {
                Err(format!("It holds {now:?}."))
            }
        })
    };
    expect("abcd")?;
    clipboard_is_back()?;
    system.tap("s")?;
    expect("abscd")?;
    open_tap_leader(&system)?;
    let cut = json!({ "kind": "run", "leaderId": "text", "keys": ["e"], "leaveMs": 0 });
    nimble.request(&json!({ "probe": "leaderRequest", "request": cut }))?;
    expect("absabcdcd")?;
    clipboard_is_back()?;
    system.tap("t")?;
    expect("absabtcdcd")?;
    open_tap_leader(&system)?;
    let filled = json!({ "kind": "run", "leaderId": "text", "keys": ["c"], "leaveMs": 0 });
    nimble.request(&json!({ "probe": "leaderRequest", "request": filled }))?;
    expect("absabt<copied-before>cdcd")?;
    clipboard_is_back()
}

fn leaders_and_hide_front() -> Result<(), String> {
    let home = allocate_home()?;
    let marker = home.join("hyper-ran");
    let extra_leaders = format!(
        "\n[leaders.hold]\nname = \"Hold\"\nhelpMode = \"always\"\ntrigger = {{ key = \"F10\", mode = \"hold\", holdMs = 200 }}\n\n[leaders.hold.keys]\na = {{ label = \"Test App A\", app = \"{TEST_BUNDLE_A}\" }}\n\n[leaders.shortcut]\nname = \"Shortcut\"\nhelpMode = \"always\"\ntrigger = {{ key = \"Control+Alt+L\", mode = \"shortcut\" }}\n\n[leaders.shortcut.keys]\na = {{ label = \"Test App A\", app = \"{TEST_BUNDLE_A}\" }}\n\n[leaders.hyper]\nname = \"Hyper\"\nhelpMode = \"never\"\ntrigger = {{ key = \"\", mode = \"hyper\" }}\n\n[leaders.hyper.keys]\nk = {{ label = \"Mark Hyper\", run = \"touch '{}'\" }}\n",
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

    let settings = home.join(".config").join("nimble").join("settings.toml");
    let mut nimble = Nimble::start_in(home)?;
    wait_until("Nimble saves the display's name", || {
        nimble.cli(&["status"])?;
        fs::read_to_string(&settings)
            .map(|text| text.contains("knownDisplays"))
            .map_err(|error| error.to_string())
    })?;
    let bounds = system.display_bounds();
    let _windows = nimble.open_windows(&system, 1)?;
    wait_for_input(&mut nimble)?;
    wait_stable("the test window is tiled", || {
        Ok(require_frame(&system, &title(1))?.width > bounds.width - 80)
    })?;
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
    let hold_opened = wait_until("the hold leader menu opens", || system.shown(LEADER_MENU));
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
    system.control_option("L")?;
    wait_until("the shortcut leader menu opens", || {
        system.shown(LEADER_MENU)
    })?;
    if system.frontmost_bundle_id().as_deref() != Some(TEST_BUNDLE_A) {
        return Err(format!(
            "Shortcut leader stole app focus; frontmost is {:?}.",
            system.frontmost_bundle_id()
        ));
    }
    dismiss_leader(&system)?;

    system.focus(&title(1))?;
    system.hyper_chord("K")?;
    wait_until("Hyper leader action runs without stealing focus", || {
        Ok(marker.exists() && system.frontmost_bundle_id().as_deref() == Some(TEST_BUNDLE_A))
    })?;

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
        || {
            Ok(
                system.frontmost_bundle_id().as_deref() == Some(TEST_BUNDLE_A)
                    && system.focused()? == title(1),
            )
        },
    )?;
    Ok(())
}

fn has_awake_assertion(pid: u32) -> Result<bool, String> {
    let report = Command::new("/usr/bin/pmset")
        .args(["-g", "assertions"])
        .output()
        .map_err(|error| error.to_string())?;
    if !report.status.success() {
        return Err(format!("pmset -g assertions exited with {}", report.status));
    }
    let owner = format!("pid {pid}(");
    Ok(String::from_utf8_lossy(&report.stdout).lines().any(|line| {
        line.trim_start().starts_with(&owner) && line.contains("Nimble: Keep the display awake")
    }))
}

struct MenuBarPreferences(Vec<(&'static str, Option<bool>)>);

impl MenuBarPreferences {
    fn set(key: &str, value: Option<bool>) -> Result<(), String> {
        let mut command = Command::new("/usr/bin/defaults");
        if let Some(value) = value {
            command.args([
                "write",
                "-g",
                key,
                "-bool",
                if value { "true" } else { "false" },
            ]);
        } else {
            command.args(["delete", "-g", key]);
        }
        let output = command.output().map_err(|error| error.to_string())?;
        if output.status.success() {
            Ok(())
        } else {
            Err(format!(
                "Could not update {key}: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ))
        }
    }

    fn refresh() {
        announce_menu_bar_change();
        for process in ["Dock", "SystemUIServer"] {
            if let Err(error) = Command::new("/usr/bin/killall").arg(process).output() {
                eprintln!("Could not refresh {process}: {error}");
            }
        }
    }

    fn hide() -> Result<Self, String> {
        let mut saved = Self(Vec::new());
        for (key, target) in [
            ("_HIHideMenuBar", true),
            ("AppleMenuBarVisibleInFullscreen", false),
        ] {
            let current = Command::new("/usr/bin/defaults")
                .args(["read", "-g", key])
                .output()
                .map_err(|error| error.to_string())?;
            let previous = if current.status.success() {
                match String::from_utf8_lossy(&current.stdout).trim() {
                    "1" => Some(true),
                    "0" => Some(false),
                    value => return Err(format!("Unexpected value for {key}: {value}")),
                }
            } else {
                let error = String::from_utf8_lossy(&current.stderr);
                if !error.contains("does not exist") {
                    return Err(format!("Could not read {key}: {error}"));
                }
                None
            };
            if previous != Some(target) {
                Self::set(key, Some(target))?;
                saved.0.push((key, previous));
            }
        }
        if !saved.0.is_empty() {
            Self::refresh();
        }
        Ok(saved)
    }

    fn wait_hidden(&self, system: &System) -> Result<(), String> {
        system.pointer_away_from_bar()?;
        wait_stable("the macOS menu bar auto-hides", || {
            Ok(!system.menu_bar_visible())
        })
        .map_err(|error| format!("{error} On-screen windows: {}", system.describe_windows()))
    }
}

impl Drop for MenuBarPreferences {
    fn drop(&mut self) {
        if self.0.is_empty() {
            return;
        }
        for (key, old) in &self.0 {
            if let Err(error) = Self::set(key, *old) {
                eprintln!("{error}");
            }
        }
        Self::refresh();
    }
}

fn any_workspace_number_painted(image: &Image, bar: Frame) -> bool {
    let sum = |x, y| {
        image
            .pixel(x, y)
            .map_or(0, |[r, g, b]| u16::from(r) + u16::from(g) + u16::from(b))
    };
    let middle = (bar.x + bar.width / 3)..(bar.x + bar.width * 2 / 3);
    let rows = (bar.y + 6..bar.y + 34).step_by(2);
    for row in rows {
        for (block, digit) in [
            (
                &(|v: u16| v > 660) as &dyn Fn(u16) -> bool,
                &(|v: u16| v < 330) as &dyn Fn(u16) -> bool,
            ),
            (&|v: u16| v < 120, &|v: u16| v > 390),
        ] {
            let mut x = middle.start;
            while x < middle.end {
                if !block(sum(x, row)) {
                    x += 1;
                    continue;
                }
                let left = x;
                while x < middle.end && block(sum(x, row)) {
                    x += 1;
                }
                let right = x;
                let wide = (14..=40).contains(&(right - left));
                let numbered = wide
                    && (left + 3..right - 3).any(|x| (row - 6..row + 8).any(|y| digit(sum(x, y))));
                if numbered {
                    return true;
                }
            }
        }
    }
    false
}

fn current_workspace_point(nimble: &mut Nimble, bar: Frame) -> Result<(i32, i32), String> {
    let mut point = None;
    wait_until("the current Workspace's button is ready to click", || {
        let state = nimble.request(&json!({ "probe": "barState" }))?;
        let label = state["panels"]
            .as_array()
            .and_then(|panels| panels.iter().find(|panel| panel["shown"] == true))
            .ok_or_else(|| format!("No Workspace bar is shown: {state}"))?["label"]
            .clone();
        let at = nimble.request(&json!({
            "probe": "barPoint",
            "label": label,
            "selector": ".bar-workspace[aria-current]",
        }))?;
        let (Some(x), Some(y), Some(false)) =
            (at["x"].as_f64(), at["y"].as_f64(), at["moving"].as_bool())
        else {
            return Err(format!("The button is at {at}."));
        };
        point = Some((
            bar.x + (x * f64::from(bar.width)) as i32,
            bar.y + (y * f64::from(bar.height)) as i32,
        ));
        Ok(true)
    })?;
    point.ok_or("The current Workspace button is not in the bar.".into())
}

fn wait_for_painted_bar(system: &System) -> Result<Frame, String> {
    system.pointer_away_from_bar()?;
    let bounds = system.display_bounds();
    let mut bar = None;
    wait_stable_within(
        Duration::from_secs(30),
        "both fixture tiles and the painted Workspace bar are visible",
        || {
            let first = require_frame(system, &title(1))?;
            let second = require_frame(system, &title(2))?;
            let mut tiles = [first, second];
            tiles.sort_by_key(|frame| frame.x);
            let [left, right] = tiles;
            if left.width <= bounds.width / 3
                || right.width <= bounds.width / 3
                || left.y.abs_diff(right.y) > TOLERANCE
                || left.height.abs_diff(right.height) > TOLERANCE
                || (left.x + left.width + GAP).abs_diff(right.x) > TOLERANCE
                || system.menu_bar_visible()
            {
                return Ok(false);
            }
            let Some(panel) = system.visible_frame("Workspace bar", 1, 1) else {
                return Ok(false);
            };
            let image = system.capture()?;
            let fixture_blue = |frame: Frame| {
                image
                    .pixel(frame.x + frame.width / 2, frame.y + frame.height / 2)
                    .is_some_and(|[red, green, blue]| {
                        blue > green.saturating_add(20) && green > red.saturating_add(20)
                    })
            };
            if !fixture_blue(first) || !fixture_blue(second) {
                return Ok(false);
            }
            if !any_workspace_number_painted(&image, panel) {
                return Ok(false);
            }
            bar = Some(panel);
            Ok(true)
        },
    )
    .inspect_err(|_| {
        let _ = system.capture_to(&report_folder().join("bar-missing.png"));
    })
    .map_err(|error| format!("{error} On-screen windows: {}", system.describe_windows()))?;
    bar.ok_or("No painted Workspace bar.".into())
}

fn bar_panels_fullscreen_highlight_and_awake() -> Result<(), String> {
    let menu = MenuBarPreferences::hide()?;
    let (system, mut nimble) = start_managed(true, "")?;
    menu.wait_hidden(&system)?;
    let windows = nimble.open_windows(&system, 2)?;
    let folder = report_folder();
    let closed_bar = wait_for_painted_bar(&system)?;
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
        Ok(system
            .visible_frame("Workspace bar", 1, closed_bar.height + 40)
            .is_some()
            && state["panels"]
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
    if !before_awake["displayAwake"].is_null() || has_awake_assertion(nimble.pid)? {
        return Err(format!("Display awake started enabled: {before_awake}"));
    }
    nimble.cli(&["toggle-display-awake"])?;
    wait_until("keep awake turns on", || {
        let reading = nimble.request(&json!({ "probe": "deviceReading" }))?;
        Ok(reading["displayAwake"]["sinceMs"].as_u64().unwrap_or(0) > 0
            && has_awake_assertion(nimble.pid)?)
    })?;
    nimble.cli(&["toggle-display-awake"])?;
    wait_until("keep awake turns off", || {
        let reading = nimble.request(&json!({ "probe": "deviceReading" }))?;
        Ok(reading["displayAwake"].is_null() && !has_awake_assertion(nimble.pid)?)
    })?;

    system.focus(&title(1))?;
    windows.tell("fullscreen 1 on")?;
    wait_stable(
        "macOS enters fullscreen and the bar leaves the screen",
        || Ok(system.fullscreen(&title(1))? && !system.shown("Workspace bar")?),
    )?;
    windows.tell("fullscreen 1 off")?;
    wait_stable("macOS leaves fullscreen and the bar returns", || {
        Ok(!system.fullscreen(&title(1))? && system.shown("Workspace bar")?)
    })?;

    windows.tell("close 2")?;
    system.focus(&title(1))?;
    let mut last = None;
    wait_stable("the last window is highlighted", || {
        let frame = require_frame(&system, &title(1))?;
        last = Some(frame);
        highlighted(&system, frame)
    })?;
    let last = last.ok_or("The last window has no frame.")?;
    windows.tell("close 1")?;
    wait_until("the highlight leaves with the last window", || {
        highlighted(&system, last).map(|shown| !shown)
    })
}

fn bar_clicks_keep_the_app_in_front() -> Result<(), String> {
    let menu = MenuBarPreferences::hide()?;
    let (system, mut nimble) = start_managed(true, "")?;
    menu.wait_hidden(&system)?;
    let _windows = nimble.open_windows(&system, 2)?;
    let bar = wait_for_painted_bar(&system)?;
    system.focus(&title(1))?;
    let button = current_workspace_point(&mut nimble, bar)?;
    system.click(button)?;
    system.pointer_away_from_bar()?;
    std::thread::sleep(HOVER_PANEL_CLOSES_WITHIN);
    wait_stable(
        "a click on the bar opens the Overview panel and keeps it open",
        || {
            let front = system.frontmost_bundle_id();
            if system
                .visible_frame("Workspace bar", 1, bar.height + 40)
                .is_some()
                && front.as_deref() == Some(TEST_BUNDLE_A)
            {
                Ok(true)
            } else {
                Err(format!("Frontmost app: {front:?}"))
            }
        },
    )
}

fn hiding_nimble_keeps_the_bar_and_highlight() -> Result<(), String> {
    let menu = MenuBarPreferences::hide()?;
    let (system, nimble) = start_managed(true, "")?;
    menu.wait_hidden(&system)?;
    let _windows = nimble.open_windows(&system, 2)?;
    wait_for_painted_bar(&system)?;
    let pid = i32::try_from(nimble.pid).map_err(|error| error.to_string())?;
    let home = nimble.home().to_path_buf();
    open_nimble_again(&home, &[])?;
    wait_until("Nimble shows its window", || {
        Ok(system.normal_windows(pid) > 0)
    })?;

    system.bring_forward(pid)?;
    system.command("H")?;
    wait_until("⌘H hides Nimble", || Ok(system.is_process_hidden(pid)))?;
    wait_until("hiding Nimble puts its window away", || {
        Ok(system.normal_windows(pid) == 0)
    })?;
    for number in [1, 2, 1] {
        system.focus(&title(number))?;
        wait_until(&format!("{} is highlighted", title(number)), || {
            highlighted(&system, require_frame(&system, &title(number))?)
        })?;
        std::thread::sleep(STABLE);
        if !system.shown("Workspace bar")? {
            return Err("Hiding Nimble hid the Workspace bar.".into());
        }
        if system.normal_windows(pid) > 0 {
            return Err("Moving the highlight brought Nimble's window back.".into());
        }
    }
    if !system.has_dock_icon(pid) {
        return Err("Hiding Nimble took its Dock icon away.".into());
    }

    open_nimble_again(&home, &[])?;
    wait_until("opening Nimble again brings its window back", || {
        Ok(system.normal_windows(pid) > 0)
    })
}

fn click_above_a_bottom_bar() -> Result<(), String> {
    const INTO_THE_SHADOW: i32 = 6;
    let menu = MenuBarPreferences::hide()?;
    let home = allocate_home()?;
    write_base_config(&home, true, "")?;
    let settings = home.join(".config").join("nimble").join("settings.toml");
    let base = fs::read_to_string(&settings).map_err(|error| error.to_string())?;
    let rules = ["notched", "builtin", "external", "ultrawide"]
        .map(|kind| format!("{kind} = \"monolith:bottom\"\n"))
        .concat();
    fs::write(&settings, format!("{base}\n[bar.rules]\n{rules}"))
        .map_err(|error| error.to_string())?;
    let (system, nimble) = start_managed_in(home)?;
    menu.wait_hidden(&system)?;
    let _windows = nimble.open_windows(&system, 2)?;
    let bounds = system.display_bounds();
    let mut spot = None;
    wait_stable("both windows stand just above a bottom bar", || {
        let Some(bar) = system.visible_frame("Workspace bar", 1, 1) else {
            return Ok(false);
        };
        let tile = require_frame(&system, &title(1))?;
        let y = bar.y + INTO_THE_SHADOW;
        spot = Some((tile.x + tile.width / 2, y));
        if bar.y > bounds.y + bounds.height / 2 && y < tile.y + tile.height {
            Ok(true)
        } else {
            Err(format!("The bar is at {bar:?}, the window at {tile:?}."))
        }
    })?;
    let spot = spot.ok_or("The bottom bar has no place.")?;
    system.focus(&title(2))?;
    system.click(spot)?;
    wait_until("the click reaches the window above the bar", || {
        let focused = system.focused()?;
        if focused == title(1) {
            Ok(true)
        } else {
            Err(format!("{focused:?} has focus after a click at {spot:?}."))
        }
    })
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
    }
}

fn resume_from_login_item() -> Result<(), String> {
    System::open()?;
    check_login_item(false)?;
    check_login_item(true)
}

fn check_login_item(resume: bool) -> Result<(), String> {
    let home = allocate_home()?;
    write_base_config(&home, false, "")?;
    let settings_path = home.join(".config").join("nimble").join("settings.toml");
    let settings = fs::read_to_string(&settings_path).map_err(|error| error.to_string())?;
    fs::write(&settings_path, format!("startAtLogin = true\n{settings}"))
        .map_err(|error| error.to_string())?;

    let app_data = home
        .join("Library")
        .join("Application Support")
        .join(nimble_lib::test_build::IDENTIFIER);
    fs::create_dir_all(&app_data).map_err(|error| error.to_string())?;
    fs::write(
        app_data.join("resume-window-management-at-login.json"),
        resume.to_string(),
    )
    .map_err(|error| error.to_string())?;

    let _guard = start_login_item(&home)?;
    wait_within(
        Duration::from_secs(15),
        "Nimble honours the resume preference from a real launchd login job",
        || {
            let snapshot = nimble_cli(&home, &["status"])?;
            let matched = if resume {
                snapshot["ownership"] == "manager" && snapshot["loginManagementReason"].is_null()
            } else {
                snapshot["ownership"] == "disabled"
                    && snapshot["loginManagementReason"]
                        == "Resume window management at login is off."
            };
            if matched {
                Ok(true)
            } else {
                Err(format!("resume={resume}: {snapshot}"))
            }
        },
    )?;
    Ok(())
}

fn start_login_item(home: &Path) -> Result<LaunchAgentGuard, String> {
    let agents = home.join("Library").join("LaunchAgents");
    fs::create_dir_all(&agents).map_err(|error| error.to_string())?;
    let label = nimble_lib::test_build::NAME;
    let plist_path = agents.join(format!("{label}.plist"));
    let plist = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n<key>Label</key><string>{label}</string>\n<key>ProgramArguments</key><array><string>{}</string><string>{LOGIN_ARG}</string></array>\n<key>EnvironmentVariables</key><dict><key>HOME</key><string>{}</string></dict>\n<key>RunAtLoad</key><true/>\n</dict></plist>\n",
        env!("CARGO_BIN_EXE_nimble"),
        home.display()
    );
    fs::write(&plist_path, plist).map_err(|error| error.to_string())?;

    let uid = unsafe { libc::geteuid() };
    let domain = format!("gui/{uid}");
    let guard = LaunchAgentGuard {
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
    Ok(guard)
}

fn login_item_starts_without_the_window() -> Result<(), String> {
    let system = System::open()?;
    let home = allocate_home()?;
    write_base_config(&home, false, "")?;
    let guard = start_login_item(&home)?;
    let mut pid = None;
    wait_within(Duration::from_secs(15), "launchd starts Nimble", || {
        pid = login_item_pid()?;
        Ok(pid.is_some())
    })?;
    let pid = pid.ok_or("launchd did not start Nimble.")?;
    let window = || system.normal_windows(pid) > 0;
    let stays_away = |what: &str, ready: &mut dyn FnMut() -> bool| -> Result<(), String> {
        let deadline = std::time::Instant::now() + Duration::from_secs(15);
        let mut quiet_until = None;
        loop {
            if window() {
                return Err(format!("{what} opened the main window."));
            }
            let now = std::time::Instant::now();
            if quiet_until.is_none() && ready() {
                quiet_until = Some(now + Duration::from_secs(3));
            }
            match quiet_until {
                Some(until) if now >= until => return Ok(()),
                None if now >= deadline => {
                    return Err(format!("{what} did not finish within 15 seconds."));
                }
                _ => std::thread::sleep(Duration::from_millis(20)),
            }
        }
    };
    let mut answers = || nimble_cli(&home, &["status"]).is_ok();
    stays_away("The login item", &mut answers)?;
    wait_until("Nimble has no Dock icon while its window is closed", || {
        Ok(!system.has_dock_icon(pid))
    })?;

    open_nimble_again(&home, &[LOGIN_ARG])?;
    stays_away("A second login start", &mut || true)?;

    open_nimble_again(&home, &[])?;
    wait_until(
        "opening Nimble again shows its window and Dock icon",
        || Ok(window() && system.has_dock_icon(pid)),
    )?;
    drop(guard);
    Ok(())
}

fn login_item_pid() -> Result<Option<i32>, String> {
    let output = Command::new("/bin/launchctl")
        .arg("list")
        .output()
        .map_err(|error| format!("Could not run launchctl list: {error}"))?;
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| {
            let mut fields = line.splitn(3, '\t');
            Some((fields.next()?, fields.nth(1)?))
        })
        .find(|(_, label)| *label == nimble_lib::test_build::NAME)
        .and_then(|(pid, _)| pid.parse().ok()))
}

fn open_nimble_again(home: &Path, args: &[&str]) -> Result<(), String> {
    let status = Command::new(env!("CARGO_BIN_EXE_nimble"))
        .args(args)
        .env("HOME", home)
        .stdin(std::process::Stdio::null())
        .status()
        .map_err(|error| format!("Could not open Nimble again: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("The second Nimble ended with {status}."))
    }
}

fn pointer_follows_focus() -> Result<(), String> {
    let home = allocate_home()?;
    write_base_config(&home, false, "")?;
    let tiling = home.join(".config").join("nimble").join("tiling.toml");
    let base = fs::read_to_string(&tiling).map_err(|error| error.to_string())?;
    fs::write(
        &tiling,
        format!("pointer = {{ followsFocus = \"window\" }}\n{base}"),
    )
    .map_err(|error| error.to_string())?;
    let (system, nimble) = start_managed_in(home)?;
    let _windows = nimble.open_windows(&system, 2)?;
    wait_until("Nimble tiles the two windows", || {
        Ok(nimble.cli(&["status"])?["tiledWindows"] == 2)
    })?;
    let (first, second) = (title(1), title(2));
    wait_stable("the two windows sit side by side", || {
        let (one, two) = (
            require_frame(&system, &first)?,
            require_frame(&system, &second)?,
        );
        Ok(one.x + one.width <= two.x + GAP || two.x + two.width <= one.x + GAP)
    })?;
    let (one, two) = (
        require_frame(&system, &first)?,
        require_frame(&system, &second)?,
    );
    let inside = |frame: Frame, (x, y): (i32, i32)| {
        (frame.x..frame.x + frame.width).contains(&x)
            && (frame.y..frame.y + frame.height).contains(&y)
    };
    let pointer_in = |what: &str, frame: Frame| {
        wait_until(what, || {
            let at = system.pointer()?;
            if inside(frame, at) {
                Ok(true)
            } else {
                Err(format!("The pointer is at {at:?}, outside {frame:?}."))
            }
        })
    };
    system.focus(&first)?;
    pointer_in("the pointer comes to window 1", one)?;
    let spot = (one.x + 40, one.y + 60);
    system.click(spot)?;
    std::thread::sleep(STABLE);
    let (there, back) = if one.x < two.x {
        ("right", "left")
    } else {
        ("left", "right")
    };
    nimble.cli(&["focus", there])?;
    pointer_in("the pointer follows the focus to window 2", two)?;
    nimble.cli(&["focus", back])?;
    wait_until("the pointer returns to where it left window 1", || {
        let at = system.pointer()?;
        if at.0.abs_diff(spot.0) <= TOLERANCE && at.1.abs_diff(spot.1) <= TOLERANCE {
            Ok(true)
        } else {
            Err(format!("The pointer is at {at:?}, not {spot:?}."))
        }
    })
}

const LONGER_THAN_HIDING_AGAIN: Duration = Duration::from_secs(4);

fn wait_lasting(
    what: &str,
    lasting: Duration,
    mut check: impl FnMut() -> Result<(), String>,
) -> Result<(), String> {
    let mut since = None;
    wait_within(lasting + 2 * WAIT, what, || match check() {
        Ok(()) => Ok(since.get_or_insert_with(std::time::Instant::now).elapsed() >= lasting),
        Err(error) => {
            since = None;
            Err(error)
        }
    })
}

fn expect(good: bool, problem: impl FnOnce() -> String) -> Result<(), String> {
    if good { Ok(()) } else { Err(problem()) }
}

fn on_workspace(nimble: &Nimble, name: &str) -> Result<(), String> {
    let status = nimble.cli(&["status"])?;
    expect(focused_workspace(&status).as_deref() == Some(name), || {
        format!("Expected Workspace {name}: {status}")
    })
}

fn windows_macos_puts_back_hide_again() -> Result<(), String> {
    let (system, nimble) = start_managed(false, "")?;
    let bounds = system.display_bounds();
    let windows = nimble.open_windows(&system, 2)?;
    nimble.keeps_tiling(2)?;
    system.focus(&title(2))?;
    nimble.cli(&["workspace-send", "2"])?;
    let stays_hidden = |after: &str| {
        wait_lasting(
            &format!("Workspace 2 stays hidden after {after}"),
            LONGER_THAN_HIDING_AGAIN,
            || {
                on_workspace(&nimble, "1")?;
                let shown = require_frame(&system, &title(1))?;
                let hidden = require_frame(&system, &title(2))?;
                expect(
                    !is_parked(shown, bounds) && is_parked(hidden, bounds),
                    || format!("{shown:?}, {hidden:?}"),
                )
            },
        )
    };
    stays_hidden("sending a window there")?;

    system.focus(&title(1))?;
    windows.tell("fullscreen 1 on")?;
    wait_stable("the window enters full screen", || {
        system.fullscreen(&title(1))
    })?;
    windows.tell("fullscreen 1 off")?;
    wait_stable("the window leaves full screen", || {
        system.fullscreen(&title(1)).map(|full| !full)
    })?;
    stays_hidden("full screen")?;

    system.hide_app(TEST_BUNDLE_A, true)?;
    std::thread::sleep(STABLE);
    system.hide_app(TEST_BUNDLE_A, false)?;
    stays_hidden("hiding and showing the app")?;

    nimble.cli(&["workspace-switch", "2"])?;
    wait_until("Workspace 2 still shows its window", || {
        let hidden = require_frame(&system, &title(1))?;
        let shown = require_frame(&system, &title(2))?;
        Ok(is_parked(hidden, bounds) && !is_parked(shown, bounds))
    })
}

struct StageManager;

impl StageManager {
    fn set(on: bool) -> Result<(), String> {
        let status = Command::new("/usr/bin/defaults")
            .args([
                "write",
                "com.apple.WindowManager",
                "GloballyEnabled",
                "-bool",
                if on { "true" } else { "false" },
            ])
            .status()
            .map_err(|error| error.to_string())?;
        std::thread::sleep(Duration::from_millis(1800));
        expect(status.success(), || {
            "Could not change Stage Manager.".to_owned()
        })
    }

    fn turn_on() -> Result<Self, String> {
        Self::set(true).map(|()| Self)
    }
}

impl Drop for StageManager {
    fn drop(&mut self) {
        if let Err(error) = Self::set(false) {
            eprintln!("{error}");
        }
    }
}

fn stage_manager_keeps_the_workspace() -> Result<(), String> {
    let _stage = StageManager::turn_on()?;
    let (system, nimble) = start_managed(false, "")?;
    let _windows = nimble.open_windows(&system, 1)?;
    let _others = nimble.open_app(&system, "TestWindowsB", TEST_BUNDLE_B, "Other", 1)?;
    nimble.keeps_tiling(2)?;
    nimble.cli(&["workspace-send", "2"])?;
    for name in ["2", "1", "2", "1"] {
        nimble.cli(&["workspace-switch", name])?;
        let until = std::time::Instant::now() + LONGER_THAN_HIDING_AGAIN;
        while std::time::Instant::now() < until {
            on_workspace(&nimble, name)?;
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    Ok(())
}

struct Closed(&'static str);

impl Drop for Closed {
    fn drop(&mut self) {
        let _ = Command::new("/usr/bin/pkill")
            .args(["-KILL", "-x", self.0])
            .status();
    }
}

fn open_panel_is_not_tiled() -> Result<(), String> {
    const TEXT_EDIT: &str = "TextEdit";
    let (system, nimble) = start_managed(false, "")?;
    let _windows = nimble.open_windows(&system, 1)?;
    let note = nimble.home().join("note.txt");
    fs::write(&note, "A note").map_err(|error| error.to_string())?;
    let _closed = Closed(TEXT_EDIT);
    let opened = Command::new("/usr/bin/open")
        .args(["-a", TEXT_EDIT])
        .arg(&note)
        .status()
        .map_err(|error| error.to_string())?;
    expect(opened.success(), || {
        "TextEdit did not open the note.".to_owned()
    })?;
    nimble.keeps_tiling(2)?;
    let document = system
        .on_screen(TEXT_EDIT, "note")
        .ok_or_else(|| format!("No note is open. {}", system.describe_windows()))?;
    system.click((document.x + document.width / 2, document.y + 100))?;
    let tile = require_frame(&system, &title(1))?;
    let mut asked = None;
    wait_within(2 * WAIT, "the Open panel opens", || {
        if system.on_screen(TEXT_EDIT, "Open").is_some() {
            return Ok(true);
        }
        if asked.is_none_or(|at: std::time::Instant| at.elapsed() > Duration::from_secs(4)) {
            asked = Some(std::time::Instant::now());
            system.command("O")?;
        }
        Err(system.describe_windows())
    })?;
    nimble.keeps_tiling(2)?;
    let now = require_frame(&system, &title(1))?;
    system.capture_to(&report_folder().join("open-panel.png"))?;
    system.tap("Escape")?;
    expect(now.near(tile, TOLERANCE), || {
        format!("The Open panel moved a tile from {tile:?} to {now:?}.")
    })
}

fn tiled_windows(system: &System, nimble: &Nimble) -> Result<u64, String> {
    let mut last = None;
    wait_lasting(
        "the number of tiled windows settles",
        Duration::from_secs(2),
        || {
            let status = nimble.cli(&["status"])?;
            let tiled = status["tiledWindows"].as_u64();
            expect(last.replace(tiled) == Some(tiled), || {
                format!("{status} {}", system.describe_windows())
            })
        },
    )?;
    last.flatten()
        .ok_or("Nimble reports no tiled windows.".into())
}

fn picture_in_picture_is_left_alone() -> Result<(), String> {
    const CHROME: &str = "Google Chrome";
    const SMALL: &str = "Picture in picture";
    let (system, nimble) = start_managed(false, "")?;
    let _windows = nimble.open_windows(&system, 1)?;
    let page = nimble.home().join("page.html");
    let film = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../nimble-docs/public/videos/bar-overview.mp4");
    fs::copy(film, nimble.home().join("film.mp4")).map_err(|error| error.to_string())?;
    fs::write(
        &page,
        "<title>Film</title><body style='margin:0;height:100vh' onclick='document.pictureInPictureElement||v.requestPictureInPicture()'><video id=v src=film.mp4 muted autoplay loop style='width:200px;pointer-events:none'></video>",
    )
    .map_err(|error| error.to_string())?;
    let _closed = Closed(CHROME);
    let _chrome = Command::new("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome")
        .args([
            "--no-first-run",
            "--no-default-browser-check",
            "--use-mock-keychain",
            "--disable-background-networking",
        ])
        .arg(format!(
            "--user-data-dir={}",
            nimble.home().join("chrome").display()
        ))
        .arg(format!("file://{}", page.display()))
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|error| error.to_string())?;
    wait_within(4 * WAIT, "Chrome shows the film", || {
        Ok(system.on_screen(CHROME, "Film").is_some())
    })?;
    let tiled = tiled_windows(&system, &nimble)?;
    let small = || {
        system
            .on_screen(CHROME, SMALL)
            .or_else(|| system.on_screen(CHROME, "Picture in Picture"))
    };
    let mut asked = None;
    wait_within(2 * WAIT, "the small video opens", || {
        if small().is_some() {
            return Ok(true);
        }
        if asked.is_none_or(|at: std::time::Instant| at.elapsed() > Duration::from_secs(4)) {
            asked = Some(std::time::Instant::now());
            let page = system.on_screen(CHROME, "Film").ok_or("The film closed.")?;
            system.click((page.x + page.width / 2, page.y + page.height - 120))?;
        }
        Err(system.describe_windows())
    })?;
    let with_video = tiled_windows(&system, &nimble)?;
    expect(with_video == tiled, || {
        format!(
            "Tiled windows went from {tiled} to {with_video}. {}",
            system.describe_windows()
        )
    })?;
    let before = small().ok_or("The small video closed.")?;
    system.capture_to(&report_folder().join("picture-in-picture.png"))?;
    nimble.cli(&["workspace-switch", "2"])?;
    wait_lasting(
        "the small video stays in view on Workspace 2",
        Duration::from_secs(2),
        || {
            let now = small().ok_or_else(|| system.describe_windows())?;
            expect(now.near(before, TOLERANCE), || {
                format!("It moved from {before:?} to {now:?}.")
            })
        },
    )
}

fn floating_windows_stay_above_tiles() -> Result<(), String> {
    let other = "Other 1";
    let (system, nimble) = start_managed_with_tiling(
        false,
        "",
        &format!(
            "[[rules]]\ntitleRegex = \"^({}|{other})$\"\nmanage = \"float\"\n",
            title(3)
        ),
    )?;
    let _windows = nimble.open_windows(&system, 3)?;
    let _others = nimble.open_app(&system, "TestWindowsB", TEST_BUNDLE_B, "Other", 1)?;
    nimble.keeps_tiling(2)?;
    let bounds = system.display_bounds();
    let same_app = title(3);
    for (name, y) in [(other, 170), (same_app.as_str(), 400)] {
        let frame = require_frame(&system, name)?;
        system.set_frame(
            name,
            Frame {
                x: bounds.x + (bounds.width - frame.width) / 2,
                y: bounds.y + y,
                ..frame
            },
        )?;
    }
    let stays = |tile: &str, above: bool| {
        wait_lasting(
            &format!("the floating window is above {tile}: {above}"),
            Duration::from_secs(2),
            || {
                let stacking = system.stacking()?;
                let at = |name: &str| stacking.iter().position(|window| window == name);
                let focused = system.focused()?;
                expect(
                    focused == tile
                        && at(tile).is_some()
                        && at(other).is_some()
                        && (at(other) < at(tile)) == above,
                    || format!("Focus: {focused:?}, front to back: {stacking:?}"),
                )
            },
        )
    };
    for tile in [1, 2, 2, 1] {
        system.focus(&title(tile))?;
        stays(&title(tile), true)?;
    }
    nimble.cli(&["focus", "right"])?;
    wait_until("the focus moves to the other tile", || {
        Ok(system.focused()? == title(2))
    })?;
    stays(&title(2), true)?;
    nimble.cli(&["toggle-fullscreen"])?;
    stays(&title(2), false)
}
