use std::{sync::OnceLock, time::Duration};

use serde_json::{Value, json};

use crate::{
    login_start,
    session::{
        Frame, Image, LONG_NOTICES, Nimble, TestWindows, settled, title, wait_until, wait_within,
    },
    wayland::{self, BAR_ON, Seen, Shell},
};

type Case = fn() -> Result<(), String>;

pub const CASES: &[(&str, Case)] = &[
    (
        "GNOME: the desktop's own tile and maximise keys leave the neighbour alone",
        || on_gnome(|shell| wayland::desktop_keys(shell, tile_left, maximise)),
    ),
    ("GNOME: dragging a border shares the space", || {
        on_gnome(|shell| wayland::border_drag(shell, 2, drag))
    }),
    ("GNOME: a snippet is pasted at the cursor", || {
        on_gnome(snippet_paste)
    }),
    ("GNOME: without XWayland a snippet is copied", || {
        on_gnome(wayland::snippet_copy)
    }),
    ("GNOME: Workspace layouts", || on_gnome(wayland::layouts)),
    (
        "GNOME: the pointer follows a window focused by a key",
        || on_gnome(wayland::pointer_follows_focus),
    ),
    (
        "GNOME: only a fixed-size window with a title bar is left untiled",
        || on_gnome(wayland::fixed_size),
    ),
    (
        "GNOME: Workspace switching leaves your minimised windows alone",
        || on_gnome(wayland::switching),
    ),
    (
        "GNOME: a full screen window hides and returns with its Workspace",
        || on_gnome(wayland::full_screen_switch),
    ),
    ("GNOME: a dialog hides and returns with its app", || {
        on_gnome(wayland::dialogs_follow_their_app)
    }),
    (
        "GNOME: windows on other GNOME workspaces are left alone",
        || on_gnome(wayland::elsewhere),
    ),
    ("GNOME: a killed Nimble gets every window back", || {
        on_gnome(wayland::recovery)
    }),
    (
        "GNOME: a login start without a tray shows the main window",
        || on_gnome(|shell| login_start::without_a_tray(|| login_start::on_screen(shell))),
    ),
    ("GNOME: each display has its own Workspace", || {
        on_gnome(wayland::two_displays)
    }),
    ("GNOME: the bar names the app in front", || {
        on_gnome(wayland::front_app)
    }),
    ("GNOME: the CPU and Memory panels list the top apps", || {
        on_gnome(wayland::system_panels_list_top_apps)
    }),
    ("GNOME: the bar reserves its space", || {
        on_gnome(|shell| wayland::bar_reserves_space(shell, space_at_the_top))
    }),
    ("GNOME: the highlight follows the focused window", || {
        on_gnome(|shell| wayland::highlight(shell, capture))
    }),
    (
        "GNOME: the highlight leaves the bar its reserved space",
        || on_gnome(highlight_keeps_the_space),
    ),
    (
        "GNOME: the bar switches Workspaces and opens the Overview",
        || on_gnome(bar_workspaces),
    ),
    (
        "GNOME: a panel opens on hover and takes the keyboard on a click",
        || on_gnome(bar_panels),
    ),
    ("GNOME: the mark has the corners its preview shows", || {
        on_gnome(highlight_corners)
    }),
    ("GNOME: each display has its own bar", || {
        on_gnome(bar_on_each_display)
    }),
    (
        "GNOME: Focus the Workspace bar takes the keyboard and gives it back",
        || on_gnome(bar_focus),
    ),
    ("GNOME: the bar says when the layout changes", || {
        on_gnome(bar_notice)
    }),
    (
        "GNOME: the bar says when cycle-layout changes the layout",
        || on_gnome(bar_notice_after_cycle_layout),
    ),
];

pub const OLDER_EXTENSION_CASES: &[(&str, Case)] = &[
    ("GNOME with an older extension: Workspace layouts", || {
        on_gnome(wayland::layouts)
    }),
    (
        "GNOME with an older extension: Workspace switching leaves your minimised windows alone",
        || on_gnome(wayland::switching),
    ),
    (
        "GNOME with an older extension: the bar asks for an update and takes no space",
        || on_gnome(bar_asks_for_an_update),
    ),
    (
        "GNOME with an older extension: Nimble says it can't move the pointer",
        || on_gnome(pointer_needs_an_update),
    ),
    (
        "GNOME with an older extension: a snippet that wasn't copied asks for an update",
        || on_gnome(wayland::snippet_needs_an_update),
    ),
];

fn snippet_paste(shell: &dyn Shell) -> Result<(), String> {
    let xwayland = run("return [GLib.getenv('DISPLAY'), GLib.getenv('XAUTHORITY')];")?;
    let (Some(display), Some(authority)) = (xwayland[0].as_str(), xwayland[1].as_str()) else {
        return Err(format!("GNOME Shell has no XWayland: {xwayland}."));
    };
    wayland::snippet_paste_with(shell, &[("DISPLAY", display), ("XAUTHORITY", authority)])
}

fn pointer_needs_an_update(_shell: &dyn Shell) -> Result<(), String> {
    let nimble = Nimble::start_managed()?;
    wait_until("Nimble says the extension can't move the pointer", || {
        let status = nimble.cli(&["status"])?;
        let reason = status["pointerUnavailable"].as_str().unwrap_or_default();
        if status["capabilities"]["pointer"] == false && reason.contains("GNOME extension") {
            Ok(true)
        } else {
            Err(format!("{status}"))
        }
    })
}

const SHELL: &str = "org.gnome.Shell";
const FIRST_BAR: &str = "Workspace bar monitor-0";
const SECOND_BAR: &str = "Workspace bar monitor-1";
const DISPLAY_WIDTH: i32 = 1280;
const OVERVIEW: &str = ".bar-panel[data-panel='overview']";
const CLOCK: &str = ".bar-device-clock";
const CLOCK_PANEL: &str = ".bar-panel[data-panel='clock']";
const FIRST_WORKSPACE: &str = "[aria-label='Workspace 1']:not([aria-current])";
const SECOND_WORKSPACE: &str = "[aria-label='Workspace 2']:not([aria-current])";
const PRELUDE: &str = "const {Clutter, GLib, Meta} = imports.gi;\n\
    const every = global.get_window_actors().map(actor => actor.meta_window);\n\
    const {NORMAL, DIALOG, MODAL_DIALOG} = Meta.WindowType;\n\
    const all = every.filter(window => [NORMAL, DIALOG, MODAL_DIALOG].includes(window.get_window_type()));\n\
    const find = title => every.find(window => window.get_title() === title);\n\
    const frame = window => { const r = window.get_frame_rect(); return [r.x, r.y, r.width, r.height]; };\n\
    const here = window => window.is_on_all_workspaces() || window.get_workspace() === global.workspace_manager.get_active_workspace();\n\
    const seat = Clutter.get_default_backend().get_default_seat();\n\
    const area = index => global.workspace_manager.get_active_workspace().get_work_area_for_monitor(index);\n";

struct Gnome;

fn on_gnome(case: impl FnOnce(&dyn Shell) -> Result<(), String>) -> Result<(), String> {
    wait_within(Duration::from_secs(30), "GNOME Shell has started", || {
        run("return !Main.layoutManager._startingUp;").map(|started| started == true)
    })?;
    run(
        "global.nimbleTestPointer ??= seat.create_virtual_device(Clutter.InputDeviceType.POINTER_DEVICE);\n\
         global.nimbleTestKeys ??= seat.create_virtual_device(Clutter.InputDeviceType.KEYBOARD_DEVICE);\n\
         for (const window of all) window.delete(global.get_current_time());\n\
         Main.overview.hide();\n\
         Main.messageTray.bannerBlocked = true;\n\
         global.workspace_manager.get_workspace_by_index(0).activate(global.get_current_time());",
    )?;
    wait_until("the desktop is empty", || {
        let left = run("global.stage.queue_redraw();\n\
             return { windows: all.map(window => window.get_title()), overview: Main.overview.visible, hiding: Main.overview.animationInProgress, modal: Main.modalCount, starting: Main.layoutManager._startingUp };")?;
        if left
            == json!({ "windows": [], "overview": false, "hiding": false, "modal": 0, "starting": false })
        {
            Ok(true)
        } else {
            Err(format!("GNOME Shell has {left}."))
        }
    })?;
    pointer_to((DISPLAY_WIDTH / 2, 700))?;
    case(&Gnome)
}

fn bus() -> Result<&'static zbus::blocking::Connection, String> {
    static BUS: OnceLock<Result<zbus::blocking::Connection, String>> = OnceLock::new();
    BUS.get_or_init(|| zbus::blocking::Connection::session().map_err(|error| error.to_string()))
        .as_ref()
        .map_err(Clone::clone)
}

fn run(body: &str) -> Result<Value, String> {
    let script = format!("(() => {{\n{PRELUDE}{body}\n}})()");
    let (ran, answer): (bool, String) = bus()?
        .call_method(
            Some(SHELL),
            "/org/gnome/Shell",
            Some(SHELL),
            "Eval",
            &(script,),
        )
        .and_then(|reply| reply.body().deserialize())
        .map_err(|error| format!("GNOME Shell did not run a test script. {error}"))?;
    if !ran {
        return Err(format!(
            "GNOME Shell refused a test script: {answer} {body}"
        ));
    }
    if answer.is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(&answer).map_err(|error| error.to_string())
}

fn tell(title: &str, body: &str) -> Result<(), String> {
    let found = run(&format!(
        "const window = find({});\nif (window) {{ {body} }}\nreturn Boolean(window);",
        json!(title)
    ))?;
    if found == true {
        Ok(())
    } else {
        Err(format!("{title} is not open."))
    }
}

fn frame_of(value: &Value) -> Frame {
    let side = |at: usize| value[at].as_i64().unwrap_or(0) as i32;
    Frame {
        x: side(0),
        y: side(1),
        width: side(2),
        height: side(3),
    }
}

impl Shell for Gnome {
    fn pointer(&self) -> Result<(i32, i32), String> {
        let at = run("const [x, y] = global.get_pointer();\nreturn [x, y];")?;
        let read = |index: usize| {
            at[index]
                .as_i64()
                .and_then(|value| i32::try_from(value).ok())
                .ok_or_else(|| format!("GNOME sent no pointer: {at}"))
        };
        Ok((read(0)?, read(1)?))
    }

    fn windows(&self) -> Result<Vec<Seen>, String> {
        let Value::Array(windows) = run(
            "return all.map(window => ({ title: window.get_title() ?? '', minimised: !window.showing_on_its_workspace(),\
             active: global.display.focus_window === window, frame: frame(window) }));",
        )?
        else {
            return Err("GNOME Shell sent no windows.".into());
        };
        Ok(windows
            .iter()
            .map(|window| Seen {
                title: window["title"].as_str().unwrap_or_default().into(),
                frame: frame_of(&window["frame"]),
                hidden: window["minimised"] == true,
                focused: window["active"] == true,
            })
            .collect())
    }

    fn focus(&self, title: &str) -> Result<(), String> {
        tell(
            title,
            "Main.activateWindow(window, global.display.get_current_time_roundtrip());",
        )
    }

    fn hide(&self, title: &str) -> Result<(), String> {
        tell(title, "window.minimize();")
    }

    fn move_to(&self, title: &str, frame: Frame) -> Result<(), String> {
        tell(
            title,
            &format!(
                "window.move_resize_frame(true, {}, {}, {}, {});",
                frame.x, frame.y, frame.width, frame.height
            ),
        )
    }

    fn stacking(&self) -> Result<Vec<String>, String> {
        let shown = run(
            "return all.filter(window => !window.minimized).map(window => window.get_title() ?? '').reverse();",
        )?;
        serde_json::from_value(shown).map_err(|error| error.to_string())
    }

    fn click(&self, point: (i32, i32)) -> Result<(), String> {
        click(point)
    }

    fn send_elsewhere(&self, title: &str) -> Result<(), String> {
        tell(title, "window.change_workspace_by_index(1, true);")
    }

    fn is_elsewhere(&self, title: &str) -> Result<bool, String> {
        run(&format!(
            "const window = find({});\nreturn !here(window) && !window.minimized;",
            json!(title)
        ))
        .map(|answer| answer == true)
    }
}

fn pointer_to((x, y): (i32, i32)) -> Result<(), String> {
    for x in [x + 1, x] {
        wait_until(&format!("the pointer is at {x}, {y}"), || {
            Ok(run(&format!(
                "const [x, y] = global.get_pointer();\n\
                 if (x === {x} && y === {y}) return true;\n\
                 global.nimbleTestPointer.notify_absolute_motion(GLib.get_monotonic_time(), {x}, {y});\n\
                 return false;"
            ))? == true)
        })?;
    }
    Ok(())
}

fn click(point: (i32, i32)) -> Result<(), String> {
    pointer_to(point)?;
    for state in ["PRESSED", "RELEASED"] {
        run(&format!(
            "global.nimbleTestPointer.notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.{state});"
        ))?;
    }
    Ok(())
}

fn tile_left(_title: &str) -> Result<(), String> {
    for (key, state) in [
        ("Super_L", "PRESSED"),
        ("Left", "PRESSED"),
        ("Left", "RELEASED"),
        ("Super_L", "RELEASED"),
    ] {
        run(&format!(
            "global.nimbleTestKeys.notify_keyval(GLib.get_monotonic_time(), Clutter.KEY_{key}, Clutter.KeyState.{state});"
        ))?;
    }
    Ok(())
}

fn maximise(title: &str, on: bool) -> Result<(), String> {
    let action = if on { "maximize" } else { "unmaximize" };
    tell(title, &format!("window.{action}();"))
}

fn button(state: &str) -> Result<(), String> {
    run(&format!(
        "global.nimbleTestPointer.notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.{state});"
    ))
    .map(drop)
}

fn drag(from: (i32, i32), to: (i32, i32)) -> Result<(), String> {
    pointer_to(from)?;
    button("PRESSED")?;
    for step in 1..=12 {
        std::thread::sleep(Duration::from_millis(20));
        let along = |from: i32, to: i32| from + (to - from) * step / 12;
        pointer_to((along(from.0, to.0), along(from.1, to.1)))?;
    }
    std::thread::sleep(Duration::from_millis(100));
    button("RELEASED")
}

fn escape() -> Result<(), String> {
    for state in ["PRESSED", "RELEASED"] {
        run(&format!(
            "global.nimbleTestKeys.notify_keyval(GLib.get_monotonic_time(), Clutter.KEY_Escape, Clutter.KeyState.{state});"
        ))?;
    }
    Ok(())
}

fn space_at_the_top() -> Result<i64, String> {
    run("return area(0).y - Main.layoutManager.panelBox.height;")?
        .as_i64()
        .ok_or_else(|| "GNOME Shell sent no work area.".into())
}

fn work_areas() -> Result<Vec<Frame>, String> {
    let areas = run(
        "return Main.layoutManager.monitors.map((_, index) => { const r = area(index); return [r.x, r.y, r.width, r.height]; });",
    )?;
    Ok(areas
        .as_array()
        .map(|areas| areas.iter().map(frame_of).collect())
        .unwrap_or_default())
}

fn top_bar_height() -> Result<i32, String> {
    run("return Main.layoutManager.panelBox.height;")?
        .as_i64()
        .map(|height| height as i32)
        .ok_or_else(|| "GNOME Shell sent no top bar.".into())
}

fn focused_title() -> Result<String, String> {
    Ok(
        run("return global.display.focus_window?.get_title() ?? '';")?
            .as_str()
            .unwrap_or_default()
            .to_owned(),
    )
}

fn bar_frame(bar: &str) -> Result<Option<Frame>, String> {
    let found = run(&format!(
        "const window = find({});\nreturn window ? frame(window) : null;",
        json!(bar)
    ))?;
    Ok((!found.is_null()).then(|| frame_of(&found)))
}

pub fn capture() -> Result<Image, String> {
    let file = std::env::temp_dir().join(format!("nimble-gnome-{}.png", std::process::id()));
    let (taken, written): (bool, String) = bus()?
        .call_method(
            Some("org.gnome.Shell.Screenshot"),
            "/org/gnome/Shell/Screenshot",
            Some("org.gnome.Shell.Screenshot"),
            "Screenshot",
            &(false, false, file.to_string_lossy().as_ref()),
        )
        .and_then(|reply| reply.body().deserialize())
        .map_err(|error| format!("GNOME Shell took no screenshot. {error}"))?;
    if !taken {
        return Err("GNOME Shell took no screenshot.".into());
    }
    let decoder = png::Decoder::new(std::io::BufReader::new(
        std::fs::File::open(&written).map_err(|error| error.to_string())?,
    ));
    let mut reader = decoder.read_info().map_err(|error| error.to_string())?;
    let size = reader
        .output_buffer_size()
        .ok_or("The screenshot is too large.")?;
    let mut pixels = vec![0; size];
    let info = reader
        .next_frame(&mut pixels)
        .map_err(|error| error.to_string())?;
    let _ = std::fs::remove_file(&written);
    let channels = info.color_type.samples();
    if channels < 3 || info.bit_depth != png::BitDepth::Eight {
        return Err("The screenshot is not in colour.".into());
    }
    Ok(Image {
        width: info.width,
        height: info.height,
        scale: 1,
        rgb: pixels[..info.buffer_size()]
            .chunks_exact(channels)
            .flat_map(|pixel| [pixel[0], pixel[1], pixel[2]])
            .collect(),
    })
}

fn bar_state(nimble: &mut Nimble) -> Result<Value, String> {
    nimble.request(&json!({ "probe": "barState" }))
}

fn open_panel(nimble: &mut Nimble, label: &str) -> Result<Value, String> {
    let state = bar_state(nimble)?;
    Ok(state["panels"]
        .as_array()
        .and_then(|panels| panels.iter().find(|panel| panel["label"] == label))
        .map_or(Value::Null, |panel| panel["panel"].clone()))
}

fn label_of(nimble: &mut Nimble, bar: &str) -> Result<String, String> {
    let mut label = None;
    wait_within(Duration::from_secs(20), &format!("{bar} shows"), || {
        let state = bar_state(nimble)?;
        label = state["panels"].as_array().and_then(|panels| {
            panels
                .iter()
                .find(|panel| panel["title"] == bar)
                .and_then(|panel| panel["label"].as_str().map(str::to_owned))
        });
        Ok(label.is_some() && bar_frame(bar)?.is_some())
    })?;
    label.ok_or_else(|| format!("{bar} has no window."))
}

fn part_point(nimble: &mut Nimble, bar: &str, selector: &str) -> Result<(i32, i32), String> {
    let label = label_of(nimble, bar)?;
    settled(&format!("{bar} shows {selector}"), || {
        let window = bar_frame(bar)?.ok_or_else(|| format!("{bar} has no window."))?;
        let at = nimble
            .request(&json!({ "probe": "barPoint", "label": label, "selector": selector }))?;
        let (Some(x), Some(y)) = (at["x"].as_f64(), at["y"].as_f64()) else {
            return Err(format!("{selector} is at {at}"));
        };
        if at["moving"] != json!(false) || at["page"] != json!([window.width, window.height]) {
            return Err(format!(
                "{selector} is still settling at {at} in {window:?}"
            ));
        }
        Ok(Some((
            window.x + (x * f64::from(window.width)) as i32,
            window.y + (y * f64::from(window.height)) as i32,
        )))
    })
}

fn click_part(nimble: &mut Nimble, bar: &str, selector: &str) -> Result<(), String> {
    let point = part_point(nimble, bar, selector)?;
    click(point)
}

fn keys_with(what: &str, title: &str) -> Result<(), String> {
    wait_until(what, || {
        let now = focused_title()?;
        if now == title {
            Ok(true)
        } else {
            Err(format!("{now:?} has the keyboard."))
        }
    })
}

fn start_with_bar(shell: &dyn Shell, count: usize) -> Result<(Nimble, TestWindows), String> {
    start_with_bar_settings(shell, BAR_ON, count)
}

fn start_with_bar_settings(
    shell: &dyn Shell,
    settings: &str,
    count: usize,
) -> Result<(Nimble, TestWindows), String> {
    let mut nimble = Nimble::start_managed_with(settings)?;
    label_of(&mut nimble, FIRST_BAR)?;
    let windows = nimble.open_shell_windows(shell, count)?;
    wayland::tiled(shell, &nimble, count)?;
    // The bar's window shows before its page can answer Focus the Workspace bar.
    part_point(&mut nimble, FIRST_BAR, ".bar-slot")?;
    shell.focus(&title(1))?;
    keys_with("the first window has the keyboard", &title(1))?;
    Ok((nimble, windows))
}

fn highlight_keeps_the_space(shell: &dyn Shell) -> Result<(), String> {
    let (nimble, _windows) = start_with_bar(shell, 2)?;
    let reserved = space_at_the_top()?;
    if !(20..=80).contains(&reserved) {
        return Err(format!("The bar reserved {reserved} pixels."));
    }
    wait_within(
        Duration::from_secs(20),
        "the highlight shows on the focused tile",
        || {
            let tile = shell.require(&title(1))?.frame;
            Ok(wayland::highlighted(&capture()?, tile))
        },
    )
    .map_err(|error| wayland::explain(shell, &error))?;
    nimble.cli(&["cycle-layout"])?;
    wayland::settled(
        shell,
        &wayland::numbers(2),
        "Accordion stacks the windows",
        |now| now[0].x < now[1].x + now[1].width && now[1].x < now[0].x + now[0].width,
    )?;
    let after = space_at_the_top()?;
    if after != reserved {
        return Err(format!(
            "The bar had {reserved} pixels before the highlight and {after} after it."
        ));
    }
    let top = top_bar_height()? + reserved as i32;
    for frame in wayland::frames(shell, &wayland::numbers(2))? {
        if frame.y < top {
            return Err(format!("A window at {frame:?} sits under the bar."));
        }
    }
    Ok(())
}

fn highlight_corners(shell: &dyn Shell) -> Result<(), String> {
    const WIDTH: i64 = 4;
    const LIBADWAITA_CORNER: i64 = 15;
    let mut window = None;
    for (roundness, placement, outside) in [
        (None, "outside", WIDTH),
        (Some(16), "outside", WIDTH),
        (Some(16), "center", WIDTH / 2),
        (Some(16), "inside", 0),
    ] {
        let chosen = roundness.map_or("\"auto\"".to_owned(), |pixels: i64| pixels.to_string());
        let settings = format!(
            "{BAR_ON}\n[bar.theme.focus.monolith]\nroundness = {chosen}\nwidth = {WIDTH}\nplacement = \"{placement}\"\n"
        );
        let mut nimble = Nimble::start_managed_with(&settings)?;
        if window.is_none() {
            window = Some(nimble.open_shell_windows(shell, 1)?);
        }
        wayland::tiled(shell, &nimble, 1)?;
        shell.focus(&title(1))?;
        let support = nimble.request(&json!({ "probe": "highlightSupport" }))?;
        if support["autoRadius"].as_f64() != Some(LIBADWAITA_CORNER as f64) {
            return Err(format!(
                "The preview's automatic corners are not a GNOME app's {LIBADWAITA_CORNER} px: {support}"
            ));
        }
        let corner = roundness.unwrap_or(LIBADWAITA_CORNER);
        let wanted = json!({ "shown": true, "width": WIDTH, "radius": corner + outside });
        wait_until(
            &format!("the {placement} mark with {chosen} corners matches its preview"),
            || {
                let drawn = run("const {St} = imports.gi;\n\
                    const mark = Main.extensionManager.lookup('nimble@kerwincarpede.github.io').stateObj._highlight;\n\
                    const line = mark.get_theme_node();\n\
                    return { shown: mark.visible, width: line.get_border_width(St.Side.TOP), radius: line.get_border_radius(St.Corner.TOPLEFT) };")?;
                if drawn == wanted {
                    Ok(true)
                } else {
                    Err(format!("GNOME drew {drawn}, not {wanted}."))
                }
            },
        )?;
        nimble.stop()?;
    }
    Ok(())
}

fn bar_workspaces(shell: &dyn Shell) -> Result<(), String> {
    let (mut nimble, _windows) = start_with_bar(shell, 2)?;
    let names = wayland::numbers(2);
    let label = label_of(&mut nimble, FIRST_BAR)?;
    let row = bar_frame(FIRST_BAR)?.ok_or("The bar has no window.")?;

    click_part(&mut nimble, FIRST_BAR, SECOND_WORKSPACE)?;
    wait_until(
        "clicking Workspace 2 hides the windows in Workspace 1",
        || wayland::all_hidden(shell, &names),
    )
    .map_err(|error| wayland::explain(shell, &error))?;
    click_part(&mut nimble, FIRST_BAR, FIRST_WORKSPACE)?;
    wait_until("clicking Workspace 1 brings its windows back", || {
        wayland::all_shown(shell, &names)
    })
    .map_err(|error| wayland::explain(shell, &error))?;
    let tiles = wayland::tiled(shell, &nimble, 2)?;
    shell.focus(&title(1))?;
    keys_with("an app has the keyboard again", &title(1))?;

    nimble.request(&json!({ "probe": "barOpenPanel", "panel": "overview" }))?;
    wait_until("the Overview opens", || {
        Ok(open_panel(&mut nimble, &label)? == json!("overview"))
    })?;
    part_point(&mut nimble, FIRST_BAR, OVERVIEW)?;
    let open = bar_frame(FIRST_BAR)?.ok_or("The bar has no window.")?;
    if open.height <= row.height {
        return Err(format!(
            "The open Overview is {open:?}, the bar was {row:?}."
        ));
    }
    if wayland::frames(shell, &names)? != tiles {
        return Err("Opening the Overview moved the windows.".into());
    }
    keys_with("the Overview takes the keyboard", FIRST_BAR)?;
    click_part(
        &mut nimble,
        FIRST_BAR,
        ".bar-overview-layout-options button[value='accordion']",
    )?;
    wayland::settled(
        shell,
        &names,
        "Accordion in the Overview stacks the windows",
        |now| now[0].x < now[1].x + now[1].width && now[1].x < now[0].x + now[0].width,
    )?;
    click_part(
        &mut nimble,
        FIRST_BAR,
        ".bar-overview-layout-options button[value='tiles']",
    )?;
    wayland::settled(
        shell,
        &names,
        "Tiles in the Overview puts them side by side again",
        |now| {
            now.iter()
                .zip(&tiles)
                .all(|(now, before)| now.near(*before, 3))
        },
    )?;
    escape()?;
    wait_until("Escape closes the Overview", || {
        Ok(open_panel(&mut nimble, &label)?.is_null() && bar_frame(FIRST_BAR)? == Some(row))
    })?;
    keys_with("closing the Overview gives the keyboard back", &title(1))
}

fn bar_panels(shell: &dyn Shell) -> Result<(), String> {
    let (mut nimble, _windows) = start_with_bar(shell, 2)?;
    let label = label_of(&mut nimble, FIRST_BAR)?;
    let row = bar_frame(FIRST_BAR)?.ok_or("The bar has no window.")?;
    let tiles = wayland::frames(shell, &wayland::numbers(2))?;

    let clock = part_point(&mut nimble, FIRST_BAR, CLOCK)?;
    pointer_to(clock)?;
    wait_until("resting on the clock opens its panel", || {
        Ok(open_panel(&mut nimble, &label)? == json!("clock"))
    })?;
    part_point(&mut nimble, FIRST_BAR, CLOCK_PANEL)?;
    if focused_title()? != title(1) {
        return Err(format!(
            "A panel opened by resting on it took the keyboard for {:?}.",
            focused_title()?
        ));
    }
    if wayland::frames(shell, &wayland::numbers(2))? != tiles {
        return Err("A hover panel moved the windows.".into());
    }
    pointer_to((DISPLAY_WIDTH / 2, 700))?;
    wait_until("moving away closes the hover panel", || {
        Ok(open_panel(&mut nimble, &label)?.is_null() && bar_frame(FIRST_BAR)? == Some(row))
    })?;
    keys_with("the keyboard stays with the app", &title(1))?;

    click_part(&mut nimble, FIRST_BAR, CLOCK)?;
    wait_until("clicking the clock opens its panel", || {
        Ok(open_panel(&mut nimble, &label)? == json!("clock"))
    })?;
    keys_with("a clicked panel takes the keyboard", FIRST_BAR)?;
    let beside = shell.require(&title(2))?.frame;
    click((beside.x + beside.width / 2, beside.y + beside.height - 40))?;
    wait_until("a click on another window closes the panel", || {
        Ok(open_panel(&mut nimble, &label)?.is_null() && bar_frame(FIRST_BAR)? == Some(row))
    })?;
    keys_with("the clicked window has the keyboard", &title(2))
}

fn bar_on_each_display(shell: &dyn Shell) -> Result<(), String> {
    let (mut nimble, _windows) = start_with_bar(shell, 2)?;
    let names = wayland::numbers(2);
    let second = label_of(&mut nimble, SECOND_BAR)?;
    let top = top_bar_height()?;
    let (Some(left), Some(right)) = (bar_frame(FIRST_BAR)?, bar_frame(SECOND_BAR)?) else {
        return Err("A display has no bar.".into());
    };
    if (left.x, left.y, left.width) != (0, top, DISPLAY_WIDTH)
        || (right.x, right.y, right.width) != (DISPLAY_WIDTH, 0, DISPLAY_WIDTH)
    {
        return Err(format!("The bars are at {left:?} and {right:?}."));
    }
    let mut strip = 0;
    wait_until("each display keeps its own bar's space clear", || {
        let areas = work_areas()?;
        strip = areas.get(1).map_or(0, |area| area.y);
        if areas.len() == 2 && strip > 0 && strip <= right.height && areas[0].y == top + strip {
            Ok(true)
        } else {
            Err(format!("The work areas are {areas:?}."))
        }
    })?;
    shell.move_to(
        &names[1],
        Frame {
            x: 1400,
            y: 100,
            width: 500,
            height: 400,
        },
    )?;
    wayland::settled(shell, &names, "each window fills its own display", |now| {
        now[0].x < DISPLAY_WIDTH
            && now[0].width > 1200
            && now[0].y >= top + strip
            && now[1].x >= DISPLAY_WIDTH
            && now[1].width > 1200
            && now[1].y >= strip
    })?;
    let clock = part_point(&mut nimble, SECOND_BAR, CLOCK)?;
    click(clock)?;
    wait_until("the second display's clock opens its panel", || {
        Ok(open_panel(&mut nimble, &second)? == json!("clock"))
    })?;
    wait_until("the panel opens on the second display", || {
        let panel = bar_frame(SECOND_BAR)?.ok_or("The second bar has no window.")?;
        if panel.x >= DISPLAY_WIDTH && panel.height > right.height {
            Ok(true)
        } else {
            Err(format!("The second display's panel is at {panel:?}."))
        }
    })?;
    escape()?;
    wait_until("Escape closes the second display's panel", || {
        Ok(open_panel(&mut nimble, &second)?.is_null() && bar_frame(SECOND_BAR)? == Some(right))
    })
}

fn bar_focus(shell: &dyn Shell) -> Result<(), String> {
    let (mut nimble, _windows) = start_with_bar(shell, 2)?;
    let row = bar_frame(FIRST_BAR)?.ok_or("The bar has no window.")?;
    nimble.cli(&["bar-focus"])?;
    keys_with("the bar takes the keyboard when asked", FIRST_BAR)?;
    part_point(&mut nimble, FIRST_BAR, ".bar-slot:focus")?;
    if bar_frame(FIRST_BAR)? != Some(row) {
        return Err("Taking the keyboard moved the bar.".into());
    }
    escape()?;
    keys_with("Escape gives the keyboard back", &title(1))?;

    nimble.cli(&["bar-focus"])?;
    keys_with("the bar takes the keyboard again", FIRST_BAR)?;
    shell.focus(&title(2))?;
    keys_with("switching to an app takes the keyboard", &title(2))?;
    nimble.cli(&["bar-focus"])?;
    keys_with("the bar takes the keyboard a third time", FIRST_BAR)?;
    let [first, second] = wayland::frames(shell, &wayland::numbers(2))?[..] else {
        return Err("The windows are not tiled.".into());
    };
    let towards = if second.x < first.x { "right" } else { "left" };
    nimble.cli(&["focus", towards])?;
    keys_with(
        "a window shortcut takes the keyboard from the bar",
        &title(1),
    )
}

fn bar_notice(shell: &dyn Shell) -> Result<(), String> {
    let (mut nimble, _windows) = start_with_bar(shell, 2)?;
    let label = label_of(&mut nimble, FIRST_BAR)?;
    let row = bar_frame(FIRST_BAR)?.ok_or("The bar has no window.")?;
    let notice =
        json!({ "probe": "barLabel", "label": label, "selector": ".bar-notice[data-open]" });
    let space = space_at_the_top()?;
    let tiles = wayland::frames(shell, &wayland::numbers(2))?;
    nimble.request(&json!({ "probe": "barOpenPanel", "panel": "overview" }))?;
    part_point(&mut nimble, FIRST_BAR, OVERVIEW)?;
    click_part(
        &mut nimble,
        FIRST_BAR,
        ".bar-overview-layout-options button[value='accordion']",
    )?;
    wayland::settled(
        shell,
        &wayland::numbers(2),
        "Accordion stacks the windows",
        |now| now != tiles.as_slice(),
    )?;
    escape()?;
    wait_until("the bar says the layout is Accordion", || {
        let said = nimble.request(&notice)?;
        if said == "Layout: Accordion" {
            Ok(true)
        } else {
            Err(format!("The bar says {said}."))
        }
    })?;
    wait_until("the bar makes room for the notice", || {
        Ok(bar_frame(FIRST_BAR)?.is_some_and(|grown| grown.height > row.height))
    })?;
    if space_at_the_top()? != space {
        return Err("The notice moved the windows.".into());
    }
    keys_with("the notice leaves the keyboard with the app", &title(1))?;
    wait_within(Duration::from_secs(20), "the notice goes away", || {
        Ok(nimble.request(&notice)?.is_null() && bar_frame(FIRST_BAR)? == Some(row))
    })
}

fn bar_notice_after_cycle_layout(shell: &dyn Shell) -> Result<(), String> {
    let (mut nimble, _windows) = start_with_bar_settings(shell, LONG_NOTICES, 2)?;
    let label = label_of(&mut nimble, FIRST_BAR)?;
    nimble.cli(&["cycle-layout"])?;
    wait_until("the bar says the layout is Accordion", || {
        let said = nimble.request(
            &json!({ "probe": "barLabel", "label": label, "selector": ".bar-notice[data-open]" }),
        )?;
        if said == "Layout: Accordion" {
            Ok(true)
        } else {
            Err(format!("The bar says {said}."))
        }
    })?;
    std::thread::sleep(Duration::from_millis(500));
    Ok(())
}

fn bar_asks_for_an_update(shell: &dyn Shell) -> Result<(), String> {
    let mut nimble = Nimble::start_managed_with(BAR_ON)?;
    let _windows = nimble.open_shell_windows(shell, 2)?;
    wayland::tiled(shell, &nimble, 2)?;
    let support = nimble.request(&json!({ "probe": "barSupport" }))?;
    let reason = support["unavailable"].as_str().unwrap_or_default();
    if !reason.starts_with("Update Nimble’s GNOME extension in Settings") {
        return Err(format!("The bar's support is {support}."));
    }
    if bar_frame(FIRST_BAR)?.is_some() || space_at_the_top()? != 0 {
        return Err("An older extension placed a bar.".into());
    }
    let top = top_bar_height()?;
    for frame in wayland::frames(shell, &wayland::numbers(2))? {
        if frame.y < top {
            return Err(format!("A window at {frame:?} sits under GNOME's top bar."));
        }
    }
    Ok(())
}

pub fn active() -> bool {
    matches!(
        std::env::var("NIMBLE_DESKTOP_SESSION").as_deref(),
        Ok("gnome" | "gnome-older-extension")
    )
}

pub fn cases() -> Vec<(&'static str, Case)> {
    if std::env::var("NIMBLE_DESKTOP_SESSION").as_deref() == Ok("gnome-older-extension") {
        OLDER_EXTENSION_CASES.to_vec()
    } else {
        CASES.to_vec()
    }
}
