use std::process::Command;

use serde_json::Value;

use crate::{
    session::{Frame, Image, Nimble, OTHER_WINDOW, title, wait_until},
    wayland::{self, BAR_ON, Seen, Shell},
};

type Case = fn() -> Result<(), String>;

pub const CASES: &[(&str, Case)] = &[
    ("Hyprland: a snippet is pasted at the cursor", || {
        on_hyprland(wayland::snippet_paste)
    }),
    ("Hyprland: Workspace layouts", || {
        on_hyprland(wayland::layouts)
    }),
    (
        "Hyprland: the pointer follows a window focused by a key",
        || on_hyprland(wayland::pointer_follows_focus),
    ),
    (
        "Hyprland: Scrolling keeps four windows in their places",
        || on_hyprland(|shell| wayland::scrolling(shell, capture, second_display)),
    ),
    (
        "Hyprland: Workspace switching leaves your hidden windows alone",
        || on_hyprland(wayland::switching),
    ),
    (
        "Hyprland: windows on other Hyprland workspaces are left alone",
        || on_hyprland(wayland::elsewhere),
    ),
    ("Hyprland: a killed Nimble gets every window back", || {
        on_hyprland(wayland::recovery)
    }),
    (
        "Hyprland: turning management off tiles windows again",
        || on_hyprland(wayland::tiles_again),
    ),
    ("Hyprland: each display has its own Workspace", || {
        on_hyprland(wayland::two_displays)
    }),
    (
        "Hyprland: a Bench captures windows and places them, also late ones",
        || on_hyprland(wayland::bench),
    ),
    (
        "Hyprland: a Bench fills two Workspaces and lands in one",
        || on_hyprland(wayland::bench_workspaces),
    ),
    (
        "Hyprland: a Bench sends a late window to its Workspace",
        || on_hyprland(wayland::bench_late_workspace),
    ),
    (
        "Hyprland: a Leader Cut follows its app to its Workspace",
        || on_hyprland(wayland::leader_workspaces),
    ),
    ("Hyprland: a Leader Cut focuses and hides an app", || {
        on_hyprland(wayland::leader)
    }),
    ("Hyprland: the bar names the app in front", || {
        on_hyprland(wayland::front_app)
    }),
    (
        "Hyprland: the CPU and Memory panels list the top apps",
        || on_hyprland(wayland::system_panels_list_top_apps),
    ),
    (
        "Hyprland: the bar's keyboard commands say the bar can't take the keyboard",
        || on_hyprland(wayland::bar_keyboard_commands_say_why),
    ),
    ("Hyprland: the bar reserves its space", || {
        on_hyprland(|shell| wayland::bar_reserves_space(shell, space_at_the_top))
    }),
    ("Hyprland: the zone editor covers a display", || {
        on_hyprland(wayland::zone_editor)
    }),
    ("Hyprland: a fullscreen window is left alone", || {
        on_hyprland(fullscreen_stays_alone)
    }),
    (
        "Hyprland: a full screen window hides and returns with its Workspace",
        || on_hyprland(wayland::full_screen_switch),
    ),
    (
        "Hyprland: a maximised window comes back maximised with its Workspace",
        || on_hyprland(maximised_and_back),
    ),
    ("Hyprland: a dialog hides and returns with its app", || {
        on_hyprland(wayland::dialogs_follow_their_app)
    }),
    ("Hyprland: a dialog stays above the tiles you click", || {
        on_hyprland(wayland::dialogs_stay_above_tiles)
    }),
    (
        "Hyprland: Nimble's own window stays above the tiles",
        || on_hyprland(wayland::main_window_stays_above_tiles),
    ),
    (
        "Hyprland: the windows of an unplugged display move to the one that is left",
        || on_hyprland(|shell| wayland::unplugged_display(shell, second_display)),
    ),
    ("Hyprland: the highlight follows the focused window", || {
        on_hyprland(|shell| wayland::highlight(shell, capture))
    }),
    (
        "Hyprland: the leader menu opens and gives focus back",
        || on_hyprland(|shell| wayland::leader_menu(shell, capture, escape)),
    ),
    (
        "Hyprland: three tiled windows with the bar and the highlight",
        || on_hyprland(|shell| wayland::showcase(shell, capture)),
    ),
];

struct Hyprland;

fn on_hyprland(case: impl FnOnce(&dyn Shell) -> Result<(), String>) -> Result<(), String> {
    for client in clients()? {
        dispatch("window.close", &client, "")?;
    }
    wait_until("windows from earlier cases close", || {
        Ok(clients()?.is_empty())
    })?;
    lua("hl.dispatch(hl.dsp.focus({ workspace = \"1\" }))")?;
    case(&Hyprland)
}

fn hyprctl(args: &[&str]) -> Result<String, String> {
    let output = Command::new("hyprctl")
        .args(args)
        .output()
        .map_err(|error| format!("Could not run hyprctl. {error}"))?;
    let answer = String::from_utf8_lossy(&output.stdout).into_owned();
    if output.status.success() {
        Ok(answer)
    } else {
        Err(format!("hyprctl {} failed: {answer}", args.join(" ")))
    }
}

fn read(what: &str) -> Result<Vec<Value>, String> {
    serde_json::from_str(&hyprctl(&["-j", what])?).map_err(|error| error.to_string())
}

fn lua(source: &str) -> Result<(), String> {
    let answer = hyprctl(&["eval", source])?;
    if answer.trim() == "ok" {
        Ok(())
    } else {
        Err(format!("Hyprland refused {source}: {answer}"))
    }
}

fn clients() -> Result<Vec<Value>, String> {
    let mut clients = read("clients")?;
    clients.retain(|client| client["mapped"] == true);
    Ok(clients)
}

fn client(title: &str) -> Result<Value, String> {
    clients()?
        .into_iter()
        .find(|client| client["title"] == title)
        .ok_or_else(|| format!("{title} is not open."))
}

fn dispatch(action: &str, client: &Value, fields: &str) -> Result<(), String> {
    lua(&format!(
        "hl.dispatch(hl.dsp.{action}({{ {fields} window = \"address:{}\" }}))",
        client["address"].as_str().unwrap_or_default()
    ))
}

fn tell(title: &str, action: &str, fields: &str) -> Result<(), String> {
    dispatch(action, &client(title)?, fields)
}

fn special(client: &Value) -> bool {
    client["workspace"]["name"]
        .as_str()
        .is_some_and(|name| name.starts_with("special"))
}

impl Shell for Hyprland {
    fn pointer(&self) -> Result<(i32, i32), String> {
        let answer: Value = serde_json::from_str(&hyprctl(&["-j", "cursorpos"])?)
            .map_err(|error| format!("hyprctl sent an unreadable cursor position. {error}"))?;
        let read = |axis: &str| {
            answer[axis]
                .as_f64()
                .map(|value| value.round() as i32)
                .ok_or_else(|| format!("hyprctl sent no {axis}: {answer}"))
        };
        Ok((read("x")?, read("y")?))
    }

    fn windows(&self) -> Result<Vec<Seen>, String> {
        let active: Value = serde_json::from_str(&hyprctl(&["-j", "activewindow"])?)
            .map_err(|error| error.to_string())?;
        Ok(clients()?
            .iter()
            .map(|client| {
                let side = |pair: &str, at: usize| client[pair][at].as_i64().unwrap_or(0) as i32;
                Seen {
                    title: client["title"].as_str().unwrap_or_default().into(),
                    frame: Frame {
                        x: side("at", 0),
                        y: side("at", 1),
                        width: side("size", 0),
                        height: side("size", 1),
                    },
                    hidden: special(client),
                    focused: client["address"] == active["address"],
                }
            })
            .collect())
    }

    fn focus(&self, title: &str) -> Result<(), String> {
        tell(title, "focus", "")
    }

    fn hide(&self, title: &str) -> Result<(), String> {
        tell(
            title,
            "window.move",
            "workspace = \"special:yours\", follow = false,",
        )
    }

    fn move_to(&self, title: &str, frame: Frame) -> Result<(), String> {
        self.float(title)?;
        let size = format!("x = {}, y = {},", frame.width, frame.height);
        tell(title, "window.resize", &size)?;
        let position = format!("x = {}, y = {},", frame.x, frame.y);
        tell(title, "window.move", &position)
    }

    fn send_elsewhere(&self, title: &str) -> Result<(), String> {
        tell(title, "window.move", "workspace = \"9\", follow = false,")
    }

    fn is_elsewhere(&self, title: &str) -> Result<bool, String> {
        Ok(client(title)?["workspace"]["id"] == 9)
    }

    fn stacking(&self) -> Result<Vec<String>, String> {
        let shown = self
            .windows()?
            .into_iter()
            .rev()
            .filter(|seen| !seen.hidden);
        Ok(shown.map(|seen| seen.title).collect())
    }

    fn float(&self, title: &str) -> Result<(), String> {
        tell(title, "window.float", "action = \"enable\",")
    }

    fn floats(&self, title: &str) -> Result<bool, String> {
        Ok(client(title)?["floating"] == true)
    }

    fn marks(&self, title: &str) -> Result<usize, String> {
        Ok(client(title)?["tags"].as_array().map_or(0, Vec::len))
    }
}

fn second_display(on: bool) -> Result<(), String> {
    let state = if on {
        "mode = \"1280x800\", position = \"1280x0\", scale = 1, disabled = false"
    } else {
        "disabled = true"
    };
    lua(&format!(
        "hl.monitor({{ output = \"HEADLESS-1\", {state} }})"
    ))?;
    wayland::displays_are(1 + usize::from(on), || Ok(read("monitors")?.len()))
}

fn space_at_the_top() -> Result<i64, String> {
    read("monitors")?
        .iter()
        .find(|monitor| monitor["x"] == 0)
        .and_then(|monitor| monitor["reserved"][1].as_i64())
        .ok_or_else(|| "Hyprland sent no reserved space.".into())
}

fn fullscreen_stays_alone(shell: &dyn Shell) -> Result<(), String> {
    let nimble = Nimble::start_managed_with(BAR_ON)?;
    let _windows = nimble.open_shell_windows(shell, 2)?;
    nimble.open_other_shell_app(shell)?;
    tell(OTHER_WINDOW, "window.fullscreen", "mode = \"fullscreen\",")?;
    wayland::settled(
        shell,
        &wayland::numbers(2),
        "the other windows share the display",
        |now| now[0].y > 0 && now[0].height.abs_diff(now[1].height) <= 3,
    )?;
    let covering = shell.require(OTHER_WINDOW)?.frame;
    if (covering.x, covering.y, covering.width) != (0, 0, 1280) {
        return Err(wayland::explain(shell, "Nimble moved a fullscreen window."));
    }
    tell(OTHER_WINDOW, "window.fullscreen", "mode = \"fullscreen\",")
}

fn maximised_and_back(shell: &dyn Shell) -> Result<(), String> {
    let nimble = Nimble::start_managed()?;
    let _windows = nimble.open_shell_windows(shell, 2)?;
    let names = wayland::numbers(2);
    wayland::tiled(shell, &nimble, 2)?;
    let large = title(1);
    shell.focus(&large)?;
    tell(&large, "window.fullscreen", "mode = \"maximized\",")?;
    let maximised = || Ok(client(&large)?["fullscreen"] == 1);
    wait_until("Hyprland maximises window 1", maximised)?;
    for _ in 0..2 {
        nimble.cli(&["workspace-switch", "2"])?;
        wait_until("both windows are hidden", || {
            wayland::all_hidden(shell, &names)
        })
        .map_err(|error| wayland::explain(shell, &error))?;
        nimble.cli(&["workspace-switch", "1"])?;
        wait_until("both windows are back and window 1 is maximised", || {
            Ok(wayland::all_shown(shell, &names)? && maximised()?)
        })
        .map_err(|error| wayland::explain(shell, &error))?;
    }
    Ok(())
}

pub fn capture() -> Result<Image, String> {
    wayland::capture(Command::new("grim").args(["-t", "ppm", "-"]))
}

fn escape() -> Result<(), String> {
    let status = Command::new("wtype")
        .args(["-k", "Escape"])
        .status()
        .map_err(|error| format!("Could not run wtype. {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err("wtype failed.".into())
    }
}

pub fn active() -> bool {
    std::env::var("NIMBLE_DESKTOP_SESSION").as_deref() == Ok("hyprland")
}
