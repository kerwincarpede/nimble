use std::{
    io::{Read, Write},
    os::unix::net::UnixListener,
};

use serde_json::{Value, json};

use super::*;

struct Fake {
    monitors: Mutex<Value>,
    clients: Mutex<Vec<Value>>,
    active: Mutex<Option<usize>>,
    sent: Mutex<Vec<String>>,
    version: &'static str,
    eval: &'static str,
    shares: &'static str,
    devices: Value,
}

impl Ipc for Fake {
    fn request(&self, request: &str) -> Result<String, String> {
        Ok(match request {
            "j/getoption input:virtualkeyboard:share_states" => self.shares.into(),
            "j/devices" => self.devices.to_string(),
            "j/monitors" => self.monitors.lock().unwrap().to_string(),
            "j/clients" => json!(*self.clients.lock().unwrap()).to_string(),
            "j/activewindow" => match *self.active.lock().unwrap() {
                Some(at) => self.clients.lock().unwrap()[at].to_string(),
                None => "{}".into(),
            },
            "j/cursorpos" => r#"{ "x": 640, "y": 400 }"#.into(),
            "j/version" => json!({ "version": self.version, "tag": "v0.57.2" }).to_string(),
            _ => {
                let lua = request.strip_prefix("/eval ").expect("an eval request");
                self.sent.lock().unwrap().push(lua.into());
                self.eval.into()
            }
        })
    }
}

fn workspace(id: i64) -> Value {
    json!({ "address": id.to_string(), "id": id, "type": "normal", "name": id.to_string() })
}

fn special(name: &str) -> Value {
    json!({ "address": name, "type": "special", "name": name })
}

fn client(number: u64, on: Value, floating: bool, tags: &[&str]) -> Value {
    json!({
        "address": format!("0x{:x}", 0x55bd_0000_0000_u64 + number * 16),
        "mapped": true, "hidden": false, "at": [10, 30], "size": [400, 300],
        "workspace": on, "floating": floating, "monitor": 0, "class": "foot",
        "title": format!("Window {number}"), "initialClass": "foot", "pid": 40 + number,
        "xwayland": false, "pinned": false, "fullscreen": 0, "tags": tags, "focusHistoryID": 0,
    })
}

fn id(number: u64) -> WindowId {
    super::number(&format!("0x{:x}", 0x55bd_0000_0000_u64 + number * 16)).unwrap()
}

fn monitors() -> Value {
    json!([
        { "id": 1, "name": "DP-2", "make": "Dell Inc.", "model": "U2723", "width": 2160, "height": 3840,
          "x": 1280, "y": 0, "activeWorkspace": workspace(2), "specialWorkspace": special(""),
          "reserved": [0, 0, 0, 0], "scale": 2.0, "transform": 1, "disabled": false },
        { "id": 0, "name": "eDP-1", "make": "", "model": "", "width": 1280, "height": 800,
          "x": 0, "y": 0, "activeWorkspace": workspace(1), "specialWorkspace": special(""),
          "reserved": [0, 34, 0, 6], "scale": 1.0, "transform": 0, "disabled": false },
        { "id": 2, "name": "HDMI-A-1", "width": 800, "height": 600, "x": 0, "y": 900, "disabled": true },
    ])
}

fn hyprland(clients: Vec<Value>) -> (Arc<Fake>, Hyprland) {
    let fake = Arc::new(fake(clients));
    (
        fake.clone(),
        Hyprland::new(fake, PathBuf::from("/nowhere"), 77),
    )
}

fn fake(clients: Vec<Value>) -> Fake {
    Fake {
        monitors: Mutex::new(monitors()),
        clients: Mutex::new(clients),
        active: Mutex::new(Some(0)),
        sent: Mutex::default(),
        version: "0.57.2",
        eval: "ok",
        shares: "",
        devices: json!({}),
    }
}

fn sent(fake: &Fake) -> Vec<String> {
    let calls = std::mem::take(&mut *fake.sent.lock().unwrap());
    calls
        .iter()
        .flat_map(|call| call.split("hl.dispatch(hl.dsp."))
        .map(|step| step.trim().trim_end_matches(" }))").replace("({ ", " "))
        .map(|step| step.replace("window = \"address:0x55bd000000", "on \""))
        .filter(|step| !step.is_empty())
        .collect()
}

const FRAME: Rect = Rect {
    x: 5,
    y: 40,
    width: 600,
    height: 500,
};

#[test]
fn reads_displays_left_to_right_in_logical_pixels() {
    let (_, hyprland) = hyprland(vec![]);
    let displays = hyprland.displays().unwrap();
    let names: Vec<_> = displays
        .iter()
        .map(|display| (display.id.as_str(), display.name.as_str(), display.primary))
        .collect();
    assert_eq!(
        names,
        [("eDP-1", "eDP-1", true), ("DP-2", "Dell Inc. U2723", false)]
    );
    assert_eq!(
        Rect::from(displays[0].work_area),
        Rect {
            x: 0,
            y: 34,
            width: 1280,
            height: 760
        }
    );
    assert_eq!(
        Rect::from(displays[1].frame),
        Rect {
            x: 1280,
            y: 0,
            width: 1920,
            height: 1080
        }
    );
}

#[test]
fn tells_managed_hidden_foreign_and_away_windows_apart() {
    let mut dialog = client(4, workspace(1), true, &[]);
    dialog["pid"] = json!(41);
    let mut behind = client(7, workspace(1), false, &[]);
    behind["hidden"] = json!(true);
    let mut unmapped = client(8, workspace(1), false, &[]);
    unmapped["mapped"] = json!(false);
    let (fake, hyprland) = hyprland(vec![
        client(1, workspace(1), false, &[]),
        client(
            2,
            special("special:nimble"),
            true,
            &["nimble_tile", "nimble_hidden"],
        ),
        client(3, special("special:notes"), true, &[]),
        dialog,
        client(5, workspace(2), true, &[]),
        client(6, workspace(9), false, &[]),
        behind,
        unmapped,
    ]);
    let windows = hyprland.windows().unwrap();
    let find = |number| {
        windows
            .iter()
            .find(|window| window.id == id(number))
            .unwrap()
    };
    assert_eq!(windows.len(), 7);
    assert!(find(1).manageable() && find(1).on_current_workspace());
    assert!(find(2).hidden_by_nimble && find(2).minimised && find(2).on_current_workspace());
    assert!(!find(3).minimised && !find(3).on_current_workspace());
    assert!(find(4).transient);
    assert!(!find(5).transient && find(5).on_current_workspace());
    assert!(!find(6).on_current_workspace());
    assert_eq!(find(7).shown, Some(false));
    assert!(find(7).left_alone());
    assert_eq!(hyprland.focused().unwrap(), id(1));
    assert_eq!(
        hyprland.focused_window().unwrap().unwrap().title,
        "Window 1"
    );
    assert_eq!(hyprland.pointer().unwrap(), (640, 400));
    assert_eq!(hyprland.session_started(), 77);
    *fake.active.lock().unwrap() = None;
    assert_eq!(hyprland.focused().unwrap(), 0);
    assert!(hyprland.focused_window().unwrap().is_none());
}

#[test]
fn your_special_workspace_and_pinned_windows_are_left_alone_while_they_show() {
    let mut pinned = client(2, workspace(1), true, &[]);
    pinned["pinned"] = json!(true);
    let (fake, hyprland) = hyprland(vec![
        client(1, special("special:notes"), true, &[]),
        pinned,
        client(3, workspace(1), false, &[]),
    ]);
    fake.monitors.lock().unwrap()[1]["specialWorkspace"] = special("special:notes");
    let windows = hyprland.windows().unwrap();
    let left_alone: Vec<bool> = windows.iter().map(Window::left_alone).collect();
    assert_eq!(left_alone, [true, true, false]);
}

#[test]
fn managed_windows_float_and_remember_to_tile_again() {
    let mut maximised = client(3, workspace(1), false, &[]);
    maximised["fullscreen"] = json!(1);
    let (fake, hyprland) = hyprland(vec![
        client(1, workspace(1), false, &[]),
        client(5, workspace(1), true, &[]),
        client(
            2,
            special("special:nimble"),
            true,
            &["nimble_tile", "nimble_hidden"],
        ),
        maximised,
    ]);
    let moves = [1, 2, 5, 99].map(|number| Move {
        id: id(number),
        frame: FRAME,
    });
    hyprland.move_windows(&moves).unwrap();
    assert_eq!(
        sent(&fake),
        [
            "window.float action = \"enable\", on \"10\"",
            "window.tag tag = \"+nimble_tile\", on \"10\"",
            "window.resize x = 600, y = 500, on \"10\"",
            "window.move x = 5, y = 40, on \"10\"",
            "window.tag tag = \"+nimble_free\", on \"50\"",
            "window.resize x = 600, y = 500, on \"50\"",
            "window.move x = 5, y = 40, on \"50\"",
        ]
    );
    let windows = hyprland.windows().unwrap();
    let hidden = windows.iter().find(|window| window.id == id(2)).unwrap();
    assert_eq!(Rect::from(hidden.frame), FRAME);
    hyprland.keep(&[id(2), id(3)]).unwrap();
    assert_eq!(
        sent(&fake),
        [
            "window.fullscreen_state internal = 0, client = 0, on \"30\"",
            "window.float action = \"enable\", on \"30\"",
            "window.tag tag = \"+nimble_tile\", on \"30\"",
        ]
    );
}

#[test]
fn a_bench_floats_only_the_windows_it_places() {
    let (fake, hyprland) = hyprland(vec![client(1, workspace(1), false, &[])]);
    hyprland.place_bench_window(id(1), FRAME).unwrap();
    assert_eq!(
        sent(&fake),
        [
            "window.float action = \"enable\", on \"10\"",
            "window.tag tag = \"+nimble_bench\", on \"10\"",
            "window.resize x = 600, y = 500, on \"10\"",
            "window.move x = 5, y = 40, on \"10\"",
        ]
    );
    assert!(hyprland.place_bench_window(id(99), FRAME).is_err());
}

#[test]
fn a_hidden_window_comes_back_where_it_was() {
    let (fake, hyprland) = hyprland(vec![client(1, workspace(1), true, &["nimble_tile"])]);
    hyprland.set_minimised(id(1), false).unwrap();
    assert!(sent(&fake).is_empty());
    hyprland.set_minimised(id(1), true).unwrap();
    assert_eq!(
        sent(&fake),
        [
            "window.tag tag = \"+nimble_hidden\", on \"10\"",
            "window.move workspace = \"special:nimble\", follow = false, on \"10\"",
        ]
    );
    let mut away = client(
        1,
        special("special:nimble"),
        true,
        &["nimble_tile", "nimble_hidden"],
    );
    away["at"] = json!([1500, 90]);
    *fake.clients.lock().unwrap() = vec![away];
    hyprland.set_minimised(id(1), false).unwrap();
    assert_eq!(
        sent(&fake),
        [
            "window.move workspace = \"1\", follow = false, on \"10\"",
            "window.resize x = 400, y = 300, on \"10\"",
            "window.move x = 10, y = 30, on \"10\"",
            "window.tag tag = \"-nimble_hidden\", on \"10\"",
        ]
    );
}

#[test]
fn a_workspace_hides_its_windows_in_one_request() {
    let (fake, hyprland) = hyprland(vec![
        client(1, workspace(1), true, &["nimble_tile"]),
        client(2, workspace(1), true, &["nimble_tile"]),
    ]);
    hyprland.set_all_minimised(&[id(1), id(2)], true).unwrap();
    assert_eq!(fake.sent.lock().unwrap().len(), 1);
    assert_eq!(sent(&fake).len(), 4);
    assert!(hyprland.set_all_minimised(&[id(1), id(99)], true).is_err());
    assert!(sent(&fake).is_empty());
}

#[test]
fn a_tiled_window_a_leader_cut_hid_tiles_again_when_it_shows() {
    let (fake, hyprland) = hyprland(vec![client(1, workspace(1), false, &[])]);
    hyprland.hide_for_user(id(1)).unwrap();
    assert_eq!(
        sent(&fake),
        [
            "window.tag tag = \"+nimble_cut\", on \"10\"",
            "window.move workspace = \"special:nimble\", follow = false, on \"10\"",
        ]
    );
    *fake.clients.lock().unwrap() =
        vec![client(1, special("special:nimble"), false, &["nimble_cut"])];
    let windows = hyprland.windows().unwrap();
    assert!(windows[0].minimised && !windows[0].hidden_by_nimble);
    hyprland.focus(id(1)).unwrap();
    assert_eq!(
        sent(&fake),
        [
            "window.move workspace = \"1\", follow = false, on \"10\"",
            "window.tag tag = \"-nimble_cut\", on \"10\"",
            "focus on \"10\"",
        ]
    );
}

#[test]
fn focusing_a_floating_window_raises_it() {
    let (fake, hyprland) = hyprland(vec![client(1, workspace(1), true, &[])]);
    hyprland.focus(id(1)).unwrap();
    hyprland.close(id(1)).unwrap();
    assert_eq!(
        sent(&fake),
        [
            "focus on \"10\"",
            "window.alter_zorder mode = \"top\", on \"10\"",
            "window.close on \"10\"",
        ]
    );
}

#[test]
fn a_managed_window_comes_to_the_front_when_hyprland_focuses_it() {
    let (fake, hyprland) = hyprland(vec![
        client(1, workspace(1), true, &["nimble_tile*"]),
        client(2, workspace(1), true, &[]),
        client(3, special("special:nimble"), true, &["nimble_tile"]),
    ]);
    for active in [None, Some(1), Some(2), Some(0)] {
        *fake.active.lock().unwrap() = active;
        hyprland.raise_focused().unwrap();
    }
    assert_eq!(
        sent(&fake),
        ["window.alter_zorder mode = \"top\", on \"10\""]
    );
}

#[test]
fn raising_a_window_leaves_focus_and_hidden_windows_alone() {
    let (fake, hyprland) = hyprland(vec![
        client(1, workspace(1), true, &[]),
        client(2, workspace(1), false, &[]),
        client(3, special("special:nimble"), true, &["nimble_hidden"]),
    ]);
    for number in 1..=3 {
        hyprland.raise(id(number)).unwrap();
    }
    assert_eq!(
        sent(&fake),
        ["window.alter_zorder mode = \"top\", on \"10\""]
    );
    assert!(hyprland.raise(id(9)).is_err());
}

#[test]
fn turning_management_off_gives_every_window_back() {
    let (fake, hyprland) = hyprland(vec![
        client(1, workspace(1), true, &["nimble_tile", "nimble_bench"]),
        client(
            2,
            special("special:nimble"),
            true,
            &["nimble_tile", "nimble_hidden"],
        ),
        client(
            3,
            special("special:nimble"),
            true,
            &["nimble_tile", "nimble_cut"],
        ),
        client(5, workspace(1), true, &["nimble_free"]),
        client(6, workspace(1), true, &["nimble_bench"]),
        client(7, workspace(1), true, &["yours"]),
    ]);
    hyprland.release(Some(&[id(1)])).unwrap();
    let given_back = [
        "window.float action = \"disable\", on \"10\"",
        "window.tag tag = \"-nimble_tile\", on \"10\"",
        "window.tag tag = \"-nimble_bench\", on \"10\"",
    ];
    assert_eq!(sent(&fake), given_back);
    hyprland.release(None).unwrap();
    let steps = sent(&fake);
    assert_eq!(steps[..3], given_back);
    assert_eq!(
        steps[3..],
        [
            "window.move workspace = \"1\", follow = false, on \"20\"",
            "window.resize x = 400, y = 300, on \"20\"",
            "window.move x = 10, y = 30, on \"20\"",
            "window.tag tag = \"-nimble_hidden\", on \"20\"",
            "window.float action = \"disable\", on \"20\"",
            "window.tag tag = \"-nimble_tile\", on \"20\"",
            "window.float action = \"disable\", on \"30\"",
            "window.tag tag = \"-nimble_tile\", on \"30\"",
            "window.tag tag = \"-nimble_free\", on \"50\"",
        ]
    );
}

#[test]
fn a_named_workspace_is_found_by_name() {
    let named = json!({ "id": -1337, "name": "mail \"and\" chat" });
    let place: Place = serde_json::from_value(named).unwrap();
    assert_eq!(place.selector(), "name:mail \"and\" chat");
    assert_eq!(quoted("a \"b\" \\ c\nd"), r#""a \"b\" \\ c\nd""#);
}

#[test]
fn only_hyprland_with_a_lua_config_is_supported() {
    let reason = |version, eval| {
        supported(&Fake {
            version,
            eval,
            ..fake(vec![])
        })
        .err()
        .map(|refusal| match refusal {
            Refusal::Unsupported(reason) => reason,
            Refusal::Unreachable(reason) => panic!("{reason}"),
        })
    };
    assert_eq!(reason("0.57.2", "ok"), None);
    assert_eq!(reason("0.55.0", "ok\n"), None);
    assert!(reason("0.54.3", "ok").unwrap().contains("0.54"));
    let hyprlang = "eval is only supported with the lua config manager";
    assert!(reason("0.57.2", hyprlang).unwrap().contains("Lua"));
}

#[test]
fn a_refused_request_explains_itself() {
    let fake = Arc::new(Fake {
        eval: "error: [string]:1: attempt to index a nil value",
        ..fake(vec![client(1, workspace(1), false, &[])])
    });
    let hyprland = Hyprland::new(fake, PathBuf::new(), 0);
    let refused = hyprland.close(id(1)).unwrap_err();
    assert!(refused.contains("attempt to index"), "{refused}");
}

#[test]
fn both_sockets_speak_hyprlands_format() {
    let folder = tempfile::tempdir().unwrap();
    let commands = folder.path().join(".socket.sock");
    let events = folder.path().join(".socket2.sock");
    let answering = UnixListener::bind(&commands).unwrap();
    let telling = UnixListener::bind(&events).unwrap();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = answering.accept().unwrap();
        let mut request = [0; 64];
        let length = stream.read(&mut request).unwrap();
        stream.write_all(br#"{ "x": 12, "y": 34 }"#).unwrap();
        drop(stream);
        let (mut stream, _) = telling.accept().unwrap();
        stream
            .write_all(
                b"openwindow>>55bd00000010,1,foot,Window>>1\nwindowtitle>>55bd00000010\nfocusedmon>>DP-2,2\nmonitoradded>>DP-3\n",
            )
            .unwrap();
        String::from_utf8_lossy(&request[..length]).into_owned()
    });
    let hyprland = Hyprland::new(Arc::new(Socket { path: commands }), events, 0);
    assert_eq!(hyprland.pointer().unwrap(), (12, 34));
    let heard = Mutex::new(Vec::new());
    let closed = hyprland.follow(&|event| heard.lock().unwrap().push(event));
    assert_eq!(closed, Err("Hyprland closed.".into()));
    assert_eq!(
        *heard.lock().unwrap(),
        [
            Event::Displays,
            Event::Windows,
            Event::Focus,
            Event::Focus,
            Event::Displays,
        ]
    );
    assert_eq!(server.join().unwrap(), "j/cursorpos");
}

#[test]
fn a_workspace_switch_takes_its_windows_away_and_back_together() {
    use crate::{
        backoff::fake::FakeClock,
        tiling::{Desktop, Observed},
        wayland::desktop::WaylandDesktop,
    };

    let mut clients: Vec<Value> = (1..=4)
        .map(|number| {
            let mut tiled = client(number, workspace(1), false, &[]);
            tiled["at"] = json!([10 + 300 * (number as i32 - 1), 40]);
            tiled["size"] = json!([280 + 20 * number as i32, 500]);
            tiled
        })
        .collect();
    clients.push(client(5, workspace(2), false, &[]));
    let fake = Arc::new(fake(clients));
    let mut desktop = WaylandDesktop::with_clock(
        Arc::new(Hyprland::new(fake.clone(), PathBuf::from("/nowhere"), 77)),
        Box::new(FakeClock::new()),
    );
    let read = |desktop: &mut WaylandDesktop| -> Vec<(WindowId, Rect)> {
        let windows: Vec<Observed> = desktop.windows().unwrap();
        windows
            .iter()
            .map(|window| (window.id, window.frame))
            .collect()
    };
    let show_on_edp = |number: i64| {
        fake.monitors.lock().unwrap()[1]["activeWorkspace"] = workspace(number);
    };

    let before = read(&mut desktop);
    assert_eq!(
        before.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
        [1, 2, 3, 4, 5].map(id)
    );

    show_on_edp(3);
    let away = read(&mut desktop);
    assert_eq!(away.iter().map(|(id, _)| *id).collect::<Vec<_>>(), [id(5)]);

    show_on_edp(1);
    assert_eq!(read(&mut desktop), before);
}

#[test]
fn held_modifiers_reach_a_paste_unless_hyprland_keeps_keyboards_apart() {
    for (shares, mixes) in [
        (
            r#"{"option": "input:virtualkeyboard:share_states", "int": 2, "set": false }"#,
            true,
        ),
        (
            r#"{"option": "input:virtualkeyboard:share_states", "int": 1, "set": true }"#,
            true,
        ),
        (
            r#"{"option": "input:virtualkeyboard:share_states", "int": 0, "set": true }"#,
            false,
        ),
        ("no such option", true),
    ] {
        let fake = Arc::new(Fake {
            shares,
            ..fake(vec![])
        });
        let hyprland = Hyprland::new(fake, PathBuf::from("/nowhere"), 77);
        assert_eq!(hyprland.mixes_in_held_modifiers(), mixes, "{shares}");
    }
}

#[test]
fn a_paste_gives_back_the_layout_and_locks_of_the_keyboard_last_typed_on() {
    let keyboard = |name: &str, main: bool, caps: bool, num: bool, layout: u32| {
        json!({
            "address": "0x1", "name": name, "layout": "us,ru", "active_layout_index": layout,
            "active_keymap": "Russian", "capsLock": caps, "numLock": num, "main": main,
        })
    };
    let locks = |keyboards: Value| {
        let fake = Arc::new(Fake {
            devices: json!({ "mice": [], "keyboards": keyboards }),
            ..fake(vec![])
        });
        Hyprland::new(fake, PathBuf::from("/nowhere"), 77).keyboard_locks()
    };
    assert_eq!(
        locks(json!([
            keyboard("video-bus", false, false, false, 0),
            keyboard("at-keyboard", true, true, true, 1),
            keyboard("hl-virtual-keyboard-nimble", false, false, false, 0),
        ])),
        Some(Locks {
            locked: 0b1_0010,
            layout: 1
        })
    );
    assert_eq!(
        locks(json!([
            keyboard("at-keyboard", false, true, true, 1),
            keyboard("hl-virtual-keyboard-nimble", true, false, false, 0),
        ])),
        None
    );
    assert_eq!(locks(json!("none")), None);
}

#[test]
fn a_full_screen_window_hides_and_comes_back_full_screen() {
    let mut covering = client(1, workspace(1), false, &[]);
    covering["fullscreen"] = json!(2);
    let (fake, hyprland) = hyprland(vec![covering.clone()]);
    hyprland.set_all_minimised(&[id(1)], true).unwrap();
    assert!(
        !sent(&fake)
            .iter()
            .any(|step| step.contains("fullscreen_state"))
    );
    covering["workspace"] = special("special:nimble");
    covering["floating"] = json!(true);
    covering["tags"] = json!(["nimble_tile", "nimble_hidden"]);
    *fake.clients.lock().unwrap() = vec![covering];
    let hidden = hyprland.windows().unwrap();
    assert!(hidden[0].fullscreen && hidden[0].hidden_by_nimble);
    hyprland.set_all_minimised(&[id(1)], false).unwrap();
    assert_eq!(
        sent(&fake),
        [
            "window.move workspace = \"1\", follow = false, on \"10\"",
            "window.tag tag = \"-nimble_hidden\", on \"10\"",
        ]
    );
}

#[test]
fn a_dialog_hides_and_returns_with_its_app() {
    let of_app = |mut client: Value| {
        client["pid"] = json!(41);
        client
    };
    let (fake, hyprland) = hyprland(vec![
        client(1, workspace(1), true, &["nimble_tile"]),
        of_app(client(2, workspace(1), true, &[])),
    ]);
    hyprland.set_all_minimised(&[id(1)], true).unwrap();
    let mark = format!("nimble_dialog_{}", id(1));
    assert_eq!(
        sent(&fake)[2..],
        [
            format!("window.tag tag = \"+{mark}\", on \"20\""),
            "window.move workspace = \"special:nimble\", follow = false, on \"20\"".into(),
        ]
    );
    *fake.clients.lock().unwrap() = vec![
        client(
            1,
            special("special:nimble"),
            true,
            &["nimble_tile", "nimble_hidden"],
        ),
        of_app(client(2, special("special:nimble"), true, &[&mark])),
    ];
    let windows = hyprland.windows().unwrap();
    assert!(windows[1].transient && !windows[1].hidden_by_nimble);
    hyprland.set_all_minimised(&[id(1)], false).unwrap();
    let shown = sent(&fake);
    assert!(shown.contains(&"window.move workspace = \"1\", follow = false, on \"20\"".into()));
    assert!(shown.contains(&format!("window.tag tag = \"-{mark}\", on \"20\"")));
}

#[test]
fn windows_left_alone_go_back_above_the_tile_that_covers_them() {
    let (fake, hyprland) = hyprland(vec![
        client(2, workspace(1), true, &[]),
        client(1, workspace(1), true, &["nimble_tile"]),
    ]);
    assert_eq!(hyprland.keep_above_tiles(), Ok(true));
    assert_eq!(
        sent(&fake),
        ["window.alter_zorder mode = \"top\", on \"20\""]
    );
    fake.clients.lock().unwrap().reverse();
    assert_eq!(hyprland.keep_above_tiles(), Ok(true));
    assert!(sent(&fake).is_empty());
}

#[test]
fn a_window_left_out_floats_until_management_ends() {
    let (fake, hyprland) = hyprland(vec![client(1, workspace(1), false, &[])]);
    hyprland.float_above_tiles(&[id(1)]).unwrap();
    assert_eq!(
        sent(&fake),
        [
            "window.float action = \"enable\", on \"10\"",
            "window.tag tag = \"+nimble_above\", on \"10\"",
            "window.alter_zorder mode = \"top\", on \"10\"",
        ]
    );
    *fake.clients.lock().unwrap() = vec![client(1, workspace(1), true, &["nimble_above"])];
    hyprland.release(None).unwrap();
    assert_eq!(
        sent(&fake),
        [
            "window.float action = \"disable\", on \"10\"",
            "window.tag tag = \"-nimble_above\", on \"10\"",
        ]
    );
}

#[test]
fn an_unplugged_displays_windows_join_the_workspace_in_view() {
    let (fake, hyprland) = hyprland(vec![
        client(1, workspace(2), true, &["nimble_tile"]),
        client(2, workspace(2), true, &[]),
    ]);
    hyprland.bring_displaced_windows().unwrap();
    fake.monitors
        .lock()
        .unwrap()
        .as_array_mut()
        .unwrap()
        .remove(0);
    hyprland.bring_displaced_windows().unwrap();
    assert_eq!(
        sent(&fake),
        ["window.move workspace = \"1\", follow = false, on \"10\""]
    );
    hyprland.bring_displaced_windows().unwrap();
    assert!(sent(&fake).is_empty());
}

#[test]
fn a_maximised_window_comes_back_maximised_and_is_not_resized() {
    let mut maximised = client(
        1,
        special("special:nimble"),
        true,
        &["nimble_tile", "nimble_hidden"],
    );
    maximised["fullscreen"] = json!(1);
    let (fake, hyprland) = hyprland(vec![maximised.clone()]);
    hyprland.set_all_minimised(&[id(1)], false).unwrap();
    assert_eq!(
        sent(&fake),
        [
            "window.move workspace = \"1\", follow = false, on \"10\"",
            "window.tag tag = \"-nimble_hidden\", on \"10\"",
        ]
    );
    maximised["workspace"] = workspace(1);
    maximised["tags"] = json!(["nimble_tile"]);
    *fake.clients.lock().unwrap() = vec![maximised];
    hyprland
        .move_windows(&[Move {
            id: id(1),
            frame: FRAME,
        }])
        .unwrap();
    assert!(sent(&fake).is_empty());
}
