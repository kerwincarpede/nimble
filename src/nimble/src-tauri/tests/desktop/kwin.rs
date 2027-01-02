use std::{
    process::Command,
    sync::{Arc, Condvar, Mutex, OnceLock},
    time::Duration,
};

use serde_json::{Value, json};

use crate::{
    login_start,
    session::{Frame, Image, Nimble, OTHER_WINDOW, wait_until},
    wayland::{self, Seen, Shell},
};

type Case = fn() -> Result<(), String>;

pub const CASES: &[(&str, Case)] = &[
    (
        "KDE: the desktop's own tile and maximise keys leave the neighbour alone",
        || on_kwin(|shell| wayland::desktop_keys(shell, tile_left, maximise)),
    ),
    ("KDE Plasma: Workspace layouts", || {
        on_kwin(wayland::layouts)
    }),
    (
        "KDE Plasma: only a fixed-size window with a title bar is left untiled",
        || on_kwin(wayland::fixed_size),
    ),
    (
        "KDE Plasma: Workspace switching leaves your minimised windows alone",
        || on_kwin(wayland::switching),
    ),
    (
        "KDE Plasma: a full screen window hides and returns with its Workspace",
        || on_kwin(wayland::full_screen_switch),
    ),
    (
        "KDE Plasma: a dialog hides and returns with its app",
        || on_kwin(wayland::dialogs_follow_their_app),
    ),
    (
        "KDE Plasma: windows on other virtual desktops are left alone",
        || on_kwin(wayland::elsewhere),
    ),
    ("KDE Plasma: a killed Nimble gets every window back", || {
        on_kwin(wayland::recovery)
    }),
    (
        "KDE Plasma: a login start without a tray shows the main window",
        || on_kwin(|shell| login_start::without_a_tray(|| login_start::on_screen(shell))),
    ),
    (
        "KDE Plasma: a login start stays in a tray that starts after Nimble",
        || on_kwin(|shell| login_start::tray_after_nimble(|| login_start::on_screen(shell))),
    ),
    ("KDE Plasma: each display has its own Workspace", || {
        on_kwin(wayland::two_displays)
    }),
    (
        "KDE Plasma: the script is removed on quit and loaded again when KWin drops it",
        || on_kwin(script),
    ),
    (
        "KDE Plasma: a Bench captures windows and places them, also late ones",
        || on_kwin(wayland::bench),
    ),
    (
        "KDE Plasma: a Bench fills two Workspaces and lands in one",
        || on_kwin(wayland::bench_workspaces),
    ),
    (
        "KDE Plasma: a Bench sends a late window to its Workspace",
        || on_kwin(wayland::bench_late_workspace),
    ),
    (
        "KDE Plasma: a Leader Cut follows its app to its Workspace",
        || on_kwin(wayland::leader_workspaces),
    ),
    ("KDE Plasma: a Leader Cut focuses and hides an app", || {
        on_kwin(wayland::leader)
    }),
    ("KDE Plasma: the bar names the app in front", || {
        on_kwin(wayland::front_app)
    }),
    (
        "KDE Plasma: the CPU and Memory panels list the top apps",
        || on_kwin(wayland::system_panels_list_top_apps),
    ),
    (
        "KDE Plasma: the bar's keyboard commands say the bar can't take the keyboard",
        || on_kwin(wayland::bar_keyboard_commands_say_why),
    ),
    ("KDE Plasma: the bar reserves its space", || {
        on_kwin(|shell| wayland::bar_reserves_space(shell, space_at_the_top))
    }),
    ("KDE Plasma: the zone editor covers a display", || {
        on_kwin(wayland::zone_editor)
    }),
    (
        "KDE Plasma: another virtual desktop and back keeps tile order and sizes",
        || on_kwin(desktop_and_back),
    ),
];

pub const DRAWN_CASES: &[(&str, Case)] = &[
    ("KDE: dragging a border shares the space", || {
        on_kwin(|shell| wayland::border_drag(shell, 1, drag))
    }),
    (
        "KDE Plasma: a snippet is copied when Nimble can't press keys",
        || on_kwin(wayland::snippet_copy),
    ),
    (
        "KDE Plasma: the highlight follows the focused window",
        || on_kwin(|shell| wayland::highlight(shell, capture)),
    ),
    (
        "KDE Plasma: Scrolling keeps four windows in their places",
        || on_kwin(|shell| wayland::scrolling(shell, capture, second_display)),
    ),
    (
        "KDE Plasma: the leader menu opens and gives focus back",
        || on_kwin(|shell| wayland::leader_menu(shell, capture, escape)),
    ),
    (
        "KDE Plasma: a Leader Cut from the menu puts away the app in front",
        || on_kwin(|shell| wayland::leader_hides_the_app_in_front_from_the_menu(shell, press)),
    ),
    (
        "KDE Plasma: closing a bar panel gives the app its keyboard back",
        || on_kwin(|shell| wayland::bar_panel_gives_the_keyboard_back(shell, capture, press)),
    ),
    (
        "KDE Plasma: three tiled windows with the bar and the highlight",
        || on_kwin(|shell| wayland::showcase(shell, capture)),
    ),
];

struct KWin;

fn on_kwin(case: impl FnOnce(&dyn Shell) -> Result<(), String>) -> Result<(), String> {
    wait_until("KWin answers", || run("").map(|_| true))?;
    run("for (const window of all) window.closeWindow();")?;
    wait_until("windows from earlier cases close", || {
        Ok(KWin.windows()?.is_empty())
    })?;
    if drawn() {
        pointer_to(640, 400)?;
    }
    case(&KWin)
}

const PATH: &str = "/com/kerwincarpede/nimble/Tests";
const NAME: &str = "org.kde.KWin";

#[derive(Clone, Default)]
struct Answers {
    waiting: Arc<(Mutex<Option<String>>, Condvar)>,
}

#[zbus::interface(name = "com.kerwincarpede.nimble.Tests")]
impl Answers {
    fn answer(&self, json: String) {
        *self.waiting.0.lock().unwrap() = Some(json);
        self.waiting.1.notify_all();
    }
}

struct Bus {
    connection: zbus::blocking::Connection,
    answers: Answers,
    turn: Mutex<()>,
}

fn bus() -> Result<&'static Bus, String> {
    static BUS: OnceLock<Result<Bus, String>> = OnceLock::new();
    BUS.get_or_init(|| {
        let answers = Answers::default();
        let connection = zbus::blocking::connection::Builder::session()
            .and_then(|builder| builder.serve_at(PATH, answers.clone()))
            .and_then(zbus::blocking::connection::Builder::build)
            .map_err(|error| error.to_string())?;
        Ok(Bus {
            connection,
            answers,
            turn: Mutex::default(),
        })
    })
    .as_ref()
    .map_err(Clone::clone)
}

impl Bus {
    fn call<B, R>(&self, path: &str, interface: &str, method: &str, body: &B) -> Result<R, String>
    where
        B: serde::Serialize + zbus::zvariant::DynamicType,
        R: serde::de::DeserializeOwned + zbus::zvariant::Type,
    {
        self.connection
            .call_method(Some(NAME), path, Some(interface), method, body)
            .and_then(|reply| reply.body().deserialize())
            .map_err(|error| format!("KWin did not answer {method}. {error}"))
    }

    fn scripting<R>(&self, method: &str, script: &str) -> Result<R, String>
    where
        R: serde::de::DeserializeOwned + zbus::zvariant::Type,
    {
        self.call("/Scripting", "org.kde.kwin.Scripting", method, &(script,))
    }
}

fn run(body: &str) -> Result<Value, String> {
    const SCRIPT: &str = "nimble-desktop-tests";
    let bus = bus()?;
    let _turn = bus.turn.lock().unwrap();
    let name = bus.connection.unique_name().ok_or("No bus name.")?;
    let source = format!(
        "const all = workspace.windowList().filter((window) => window.normalWindow && !window.deleted);\n\
         const find = (title) => all.find((window) => window.caption === title);\n\
         let answer = null;\n{body}\n\
         callDBus('{name}', '{PATH}', 'com.kerwincarpede.nimble.Tests', 'Answer', JSON.stringify(answer));\n"
    );
    let file = std::env::temp_dir().join(format!("{SCRIPT}-{}.js", std::process::id()));
    std::fs::write(&file, source).map_err(|error| error.to_string())?;
    *bus.answers.waiting.0.lock().unwrap() = None;
    let _: bool = bus.scripting("unloadScript", SCRIPT)?;
    let _: i32 = bus.call(
        "/Scripting",
        "org.kde.kwin.Scripting",
        "loadScript",
        &(file.to_string_lossy().as_ref(), SCRIPT),
    )?;
    let () = bus.call("/Scripting", "org.kde.kwin.Scripting", "start", &())?;
    let (lock, changed) = &*bus.answers.waiting;
    let (answer, timed_out) = changed
        .wait_timeout_while(lock.lock().unwrap(), Duration::from_secs(5), |answer| {
            answer.is_none()
        })
        .unwrap();
    if timed_out.timed_out() {
        return Err(format!("KWin did not answer a test script: {body}"));
    }
    serde_json::from_str(answer.as_deref().unwrap_or("null")).map_err(|error| error.to_string())
}

fn tell(title: &str, body: &str) -> Result<(), String> {
    let found = run(&format!(
        "const window = find({});\nif (window) {{ {body} }}\nanswer = Boolean(window);",
        json!(title)
    ))?;
    if found == true {
        Ok(())
    } else {
        Err(format!("{title} is not open."))
    }
}

impl Shell for KWin {
    fn windows(&self) -> Result<Vec<Seen>, String> {
        let Value::Array(windows) = run(
            "answer = all.map((window) => ({ title: window.caption, minimised: window.minimized, active: window.active,\
             frame: [window.frameGeometry.x, window.frameGeometry.y, window.frameGeometry.width, window.frameGeometry.height] }));",
        )?
        else {
            return Err("KWin sent no windows.".into());
        };
        Ok(windows
            .iter()
            .map(|window| {
                let side = |at: usize| window["frame"][at].as_f64().unwrap_or(0.0).round() as i32;
                Seen {
                    title: window["title"].as_str().unwrap_or_default().into(),
                    frame: Frame {
                        x: side(0),
                        y: side(1),
                        width: side(2),
                        height: side(3),
                    },
                    hidden: window["minimised"] == true,
                    focused: window["active"] == true,
                }
            })
            .collect())
    }

    fn focus(&self, title: &str) -> Result<(), String> {
        tell(title, "workspace.activeWindow = window;")
    }

    fn hide(&self, title: &str) -> Result<(), String> {
        tell(title, "window.minimized = true;")
    }

    fn move_to(&self, title: &str, frame: Frame) -> Result<(), String> {
        tell(
            title,
            &format!(
                "window.frameGeometry = {{ x: {}, y: {}, width: {}, height: {} }};",
                frame.x, frame.y, frame.width, frame.height
            ),
        )
    }

    fn stacking(&self) -> Result<Vec<String>, String> {
        let shown = run(
            "answer = Array.from(workspace.stackingOrder).filter((window) => all.includes(window) && !window.minimized).map((window) => window.caption).reverse();",
        )?;
        serde_json::from_value(shown).map_err(|error| error.to_string())
    }

    fn click(&self, (x, y): (i32, i32)) -> Result<(), String> {
        pointer_to(x, y)?;
        xdotool(&["click", "1"])
    }

    fn send_elsewhere(&self, title: &str) -> Result<(), String> {
        run("if (workspace.desktops.length < 2) workspace.createDesktop(1, 'Away');")?;
        tell(title, "window.desktops = [workspace.desktops[1]];")
    }

    fn is_elsewhere(&self, title: &str) -> Result<bool, String> {
        run(&format!(
            "const window = find({});\nanswer = Array.from(window.desktops).indexOf(workspace.currentDesktop) < 0 && !window.minimized;",
            json!(title)
        ))
        .map(|answer| answer == true)
    }
}

fn script(shell: &dyn Shell) -> Result<(), String> {
    const EVENTS: &str = "nimble-events";
    let loaded = || bus()?.scripting::<bool>("isScriptLoaded", EVENTS);
    let nimble = Nimble::start_managed()?;
    let _windows = nimble.open_shell_windows(shell, 2)?;
    wayland::tiled(shell, &nimble, 2)?;
    if !loaded()? {
        return Err("Nimble manages windows without its script.".into());
    }
    let _: bool = bus()?.scripting("unloadScript", EVENTS)?;
    wait_until("Nimble loads its script again", loaded)?;
    nimble.open_other_shell_app(shell)?;
    wait_until("a window opened afterwards is tiled too", || {
        Ok(nimble.cli(&["status"])?["tiledWindows"] == 3)
    })
    .map_err(|error| wayland::explain(shell, &error))?;
    nimble.stop()?;
    wait_until("quitting removes the script", || Ok(!loaded()?))?;
    if shell.require(OTHER_WINDOW)?.hidden {
        return Err("Quitting left a window hidden.".into());
    }
    Ok(())
}

fn desktop_and_back(shell: &dyn Shell) -> Result<(), String> {
    let nimble = Nimble::start_managed()?;
    let _windows = nimble.open_shell_windows(shell, 4)?;
    let names = wayland::numbers(4);
    let first = wayland::tiled(shell, &nimble, 4)?;
    let leftmost = first
        .iter()
        .enumerate()
        .min_by_key(|(_, frame)| (frame.x, frame.y))
        .map_or(0, |(index, _)| index);
    shell.focus(&names[leftmost])?;
    nimble.cli(&["move", "right"])?;
    let moved = wayland::settled(shell, &names, "the move settles", |now| {
        now != first.as_slice() && wayland::apart(now)
    })?;
    shell.focus(&names[leftmost])?;
    nimble.cli(&["resize", "grow"])?;
    let before = wayland::settled(shell, &names, "the grow settles", |now| {
        now != moved.as_slice() && wayland::apart(now)
    })?;
    run(
        "if (workspace.desktops.length < 2) workspace.createDesktop(1, 'Away');\n\
         workspace.currentDesktop = workspace.desktops[1];",
    )?;
    // On another virtual desktop KWin stops listing the windows, so Nimble
    // tiles none until they come back.
    wait_until("Nimble lets go of the windows on the other desktop", || {
        Ok(nimble.cli(&["status"])?["tiledWindows"] == 0)
    })
    .map_err(|error| wayland::explain(shell, &error))?;
    run("workspace.currentDesktop = workspace.desktops[0];")?;
    wait_until("Nimble tiles the windows again", || {
        Ok(nimble.cli(&["status"])?["tiledWindows"] == 4)
    })
    .map_err(|error| wayland::explain(shell, &error))?;
    let after = wayland::settled(shell, &names, "the windows settle again", wayland::apart)?;
    if after != before {
        return Err(format!(
            "Coming back changed the layout. Before {before:?}, after {after:?}."
        ));
    }
    Ok(())
}

fn second_display(on: bool) -> Result<(), String> {
    let state = if on { "enable" } else { "disable" };
    static SECOND: OnceLock<String> = OnceLock::new();
    let right = run(
        "const right = Array.from(workspace.screens).find((screen) => screen.geometry.x > 0);\nanswer = right ? right.name : null;",
    )?;
    let second = SECOND.get_or_init(|| right.as_str().unwrap_or_default().to_owned());
    let output = Command::new("kscreen-doctor")
        .arg(format!("output.{second}.{state}"))
        .output()
        .map_err(|error| format!("Could not run kscreen-doctor. {error}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    wayland::displays_are(1 + usize::from(on), || {
        Ok(run("answer = workspace.screens.length;")?
            .as_u64()
            .unwrap_or(0) as usize)
    })
}

fn space_at_the_top() -> Result<i64, String> {
    run("const area = workspace.clientArea(KWin.MaximizeArea, workspace.screens[0], workspace.currentDesktop);\nanswer = Math.round(area.y);")?
        .as_i64()
        .ok_or_else(|| "KWin sent no work area.".into())
}

fn on_screen(program: &str) -> Command {
    let mut command = Command::new(program);
    command.env(
        "DISPLAY",
        std::env::var("NIMBLE_DESKTOP_SCREEN").unwrap_or_default(),
    );
    command
}

pub fn capture() -> Result<Image, String> {
    wayland::capture(on_screen("import").args(["-window", "root", "-depth", "8", "ppm:-"]))
}

fn drawn() -> bool {
    std::env::var_os("NIMBLE_DESKTOP_SCREEN").is_some()
}

fn pointer_to(x: i32, y: i32) -> Result<(), String> {
    xdotool(&["mousemove", &(x + 1).to_string(), &y.to_string()])?;
    xdotool(&["mousemove", &x.to_string(), &y.to_string()])
}

fn xdotool(args: &[&str]) -> Result<(), String> {
    let status = on_screen("xdotool")
        .args(args)
        .status()
        .map_err(|error| format!("Could not run xdotool. {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("xdotool {} failed.", args.join(" ")))
    }
}

fn press(key: &str) -> Result<(), String> {
    xdotool(&["key", key])
}

fn tile_left(title: &str) -> Result<(), String> {
    tell(
        title,
        "workspace.activeWindow = window;\nworkspace.slotWindowQuickTileLeft();",
    )
}

fn maximise(title: &str, on: bool) -> Result<(), String> {
    tell(title, &format!("window.setMaximize({on}, {on});"))
}

fn drag(from: (i32, i32), to: (i32, i32)) -> Result<(), String> {
    pointer_to(from.0, from.1)?;
    xdotool(&["mousedown", "1"])?;
    for step in 1..=12 {
        std::thread::sleep(Duration::from_millis(20));
        let along = |from: i32, to: i32| from + (to - from) * step / 12;
        pointer_to(along(from.0, to.0), along(from.1, to.1))?;
    }
    std::thread::sleep(Duration::from_millis(100));
    xdotool(&["mouseup", "1"])
}

fn escape() -> Result<(), String> {
    xdotool(&["mousemove", "640", "790", "key", "Escape"])
}

pub fn active() -> bool {
    std::env::var("NIMBLE_DESKTOP_SESSION").as_deref() == Ok("kwin")
}

pub fn cases() -> Vec<(&'static str, Case)> {
    let drawn: &[(&str, Case)] = if drawn() { DRAWN_CASES } else { &[] };
    CASES.iter().chain(drawn).copied().collect()
}
