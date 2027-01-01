use std::sync::OnceLock;

use super::*;

const KWIN: &str = ":1.7";
const OWN_SURFACE: u64 = 9;

#[derive(Default)]
struct Fake {
    inbox: OnceLock<Arc<Inbox>>,
    about: Mutex<String>,
    windows: Mutex<Vec<Value>>,
    loaded: Mutex<BTreeSet<String>>,
    steps: Mutex<Vec<Value>>,
    stubborn: Mutex<BTreeSet<u64>>,
    later: Mutex<Vec<Value>>,
    silent: Mutex<bool>,
    unloads: Mutex<Vec<String>>,
    own_surface_over: Mutex<Option<u64>>,
}

fn literal(source: &str, name: &str) -> Option<Value> {
    let start = format!("const {name} = ");
    let line = source.lines().find_map(|line| line.strip_prefix(&start))?;
    serde_json::from_str(line.trim_end_matches(';')).ok()
}

impl Fake {
    fn snapshot(&self) -> Value {
        let display = |id: &str, x: i32, primary: bool| {
            json!({ "id": id, "name": id, "scale": 1.0, "primary": primary,
                "frame": { "x": x, "y": 0, "width": 1280, "height": 800 },
                "workArea": { "x": x, "y": 0, "width": 1280, "height": 760 } })
        };
        let beneath = *self.own_surface_over.lock().unwrap();
        json!({
            "displays": [display("DP-2", 1280, true), display("DP-1", 0, false)],
            "windows": *self.windows.lock().unwrap(),
            "active": if beneath.is_some() { OWN_SURFACE } else { 1 },
            "beneath": beneath,
        })
    }

    fn send(&self, message: Message, token: &Value, value: &Value) {
        self.inbox.get().unwrap().receive(
            KWIN,
            message,
            token.as_str().unwrap(),
            &value.to_string(),
        );
    }

    fn act(&self, step: &Value) -> Option<Value> {
        let mut windows = self.windows.lock().unwrap();
        let Some(window) = windows
            .iter_mut()
            .find(|window| window["id"] == step["id"] || window["title"] == step["surface"])
        else {
            return Some(step["id"].clone());
        };
        if !step["frame"].is_null()
            && !self
                .stubborn
                .lock()
                .unwrap()
                .contains(&window["id"].as_u64().unwrap())
        {
            window["frame"] = step["frame"].clone();
        }
        if !step["minimised"].is_null() {
            window["minimised"] = step["minimised"].clone();
        }
        None
    }
}

impl KWin for Fake {
    fn name(&self) -> String {
        ":1.42".into()
    }

    fn owner(&self) -> Option<(String, i32)> {
        Some((KWIN.into(), 1))
    }

    fn about(&self) -> Result<String, String> {
        Ok(self.about.lock().unwrap().clone())
    }

    fn run(&self, script: &str, source: &str) -> Result<(), String> {
        if *self.silent.lock().unwrap() {
            return Err("KWin did not answer loadScript.".into());
        }
        self.loaded.lock().unwrap().insert(script.into());
        let nimble = literal(source, "nimble").unwrap();
        assert_eq!(nimble["name"], ":1.42");
        match literal(source, "steps") {
            None => self.send(Message::Snapshot, &nimble["token"], &self.snapshot()),
            Some(steps) => {
                let steps = steps.as_array().unwrap();
                let missing: Vec<Value> = steps.iter().filter_map(|step| self.act(step)).collect();
                self.steps.lock().unwrap().extend_from_slice(steps);
                let answer =
                    json!({ "snapshot": self.snapshot(), "pointer": [3, 4], "missing": missing });
                self.send(Message::Done, &nimble["token"], &answer);
                let events = json!(self.inbox.get().unwrap().lock().token);
                for moved in self.later.lock().unwrap().drain(..) {
                    self.send(Message::Moved, &events, &moved);
                }
            }
        }
        Ok(())
    }

    fn unload(&self, script: &str) {
        self.unloads.lock().unwrap().push(script.into());
        self.loaded.lock().unwrap().remove(script);
    }

    fn loaded(&self, script: &str) -> bool {
        self.loaded.lock().unwrap().contains(script)
    }
}

fn window(id: u64, title: &str) -> Value {
    json!({ "id": id, "pid": 50, "title": title, "wmClass": "konsole", "appId": "org.kde.konsole",
        "frame": { "x": 10, "y": 20, "width": 400, "height": 300 }, "minimised": false,
        "normal": true, "transient": false, "resizable": true, "fullscreen": false,
        "nimble": false, "currentWorkspace": true })
}

fn client(windows: Vec<Value>) -> (Arc<Fake>, Client) {
    let fake = Arc::new(Fake {
        about: Mutex::new("KWin Support Information:\n\nKWin version: 6.6.7\nQt Version: 6".into()),
        windows: Mutex::new(windows),
        ..Fake::default()
    });
    let inbox = Arc::new(Inbox::default());
    let _ = fake.inbox.set(inbox.clone());
    let client = Client::open(fake.clone(), inbox).unwrap_or_else(|refusal| panic!("{refusal:?}"));
    (fake, client)
}

const FRAME: Rect = Rect {
    x: 0,
    y: 0,
    width: 640,
    height: 760,
};

#[test]
fn plasma_5_is_refused_by_name_and_version() {
    let fake = Arc::new(Fake {
        about: Mutex::new("KWin version: 5.27.11".into()),
        ..Fake::default()
    });
    let Err(Refusal::Unsupported(reason)) = Client::open(fake, Arc::default()) else {
        panic!("KWin 5 was accepted");
    };
    assert_eq!(
        reason,
        "Nimble manages windows on KDE Plasma 6 or later. This is KWin 5.27.11."
    );
}

#[test]
fn a_stale_script_is_removed_first_and_nothing_loads_until_it_is_needed() {
    let (fake, client) = client(vec![window(1, "One")]);
    assert_eq!(*fake.unloads.lock().unwrap(), [EVENTS, COMMAND]);
    assert!(!fake.loaded(EVENTS));
    let displays = client.displays().unwrap();
    assert!(fake.loaded(EVENTS));
    assert_eq!((displays[0].id.as_str(), displays[0].index), ("DP-1", 0));
    assert!(displays[1].primary);
    assert_eq!(client.focused().unwrap(), 1);
    assert_eq!(client.pointer().unwrap(), (3, 4));
    assert!(!fake.loaded(COMMAND));
    client.leave();
    assert!(!fake.loaded(EVENTS));
    client.inbox.lock().forget();
    assert!(client.windows().is_err());
}

#[test]
fn the_script_is_removed_once_nothing_needs_it() {
    let (fake, client) = client(vec![window(1, "One")]);
    client.windows().unwrap();
    assert!(!client.rest());
    assert!(fake.loaded(EVENTS));
    client.inbox.lock().used = Instant::now().checked_sub(IDLE);
    assert!(client.rest());
    assert!(!fake.loaded(EVENTS));
    assert_eq!(client.windows().unwrap().len(), 1);
    assert!(fake.loaded(EVENTS));
}

#[test]
fn a_script_that_does_not_load_is_not_tried_again_at_once() {
    let (fake, client) = client(vec![window(1, "One")]);
    *fake.silent.lock().unwrap() = true;
    let refused = client.windows().unwrap_err();
    *fake.silent.lock().unwrap() = false;
    assert_eq!(client.windows(), Err(refused));
    assert!(!fake.loaded(EVENTS));
    client.inbox.lock().failed.as_mut().unwrap().0 =
        Instant::now().checked_sub(LOAD_AGAIN).unwrap();
    assert_eq!(client.windows().unwrap().len(), 1);
    assert!(client.inbox.lock().failed.is_none());
}

#[test]
fn messages_count_only_from_kwin_and_the_script_nimble_loaded() {
    let (fake, client) = client(vec![window(1, "One")]);
    client.windows().unwrap();
    let inbox = &client.inbox;
    let token = inbox.lock().token.clone();
    let place = |sender: &str, token: &str, x: i32| {
        let moved = json!([1, { "x": x, "y": 0, "width": 5, "height": 5 }]);
        inbox.receive(sender, Message::Moved, token, &moved.to_string());
        client.windows().unwrap()[0].frame.x
    };
    assert_eq!(place(":1.99", &token, 70), 10);
    assert_eq!(place(KWIN, "older", 70), 10);
    assert_eq!(place(KWIN, &token, 70), 70);
    inbox.receive(KWIN, Message::Snapshot, &token, "not json");
    assert_eq!(client.windows().unwrap().len(), 1);
    drop(fake);
}

#[test]
fn a_border_you_drag_is_told_apart_from_a_size_kwin_gave() {
    let (_fake, client) = client(vec![window(1, "One"), window(2, "Two")]);
    let by_hand = || {
        let windows = client.windows().unwrap();
        windows
            .iter()
            .map(|window| window.resized_by_hand)
            .collect::<Vec<_>>()
    };
    assert_eq!(by_hand(), [Some(false), Some(false)]);
    let token = client.inbox.lock().token.clone();
    let tell = |under_way: bool| {
        let json = json!([1, under_way]).to_string();
        client.inbox.receive(KWIN, Message::Resized, &token, &json);
    };
    tell(true);
    assert_eq!(by_hand(), [Some(true), Some(false)]);
    tell(false);
    assert_eq!(by_hand(), [Some(true), Some(false)]);
    let over = Instant::now().checked_sub(HAND_LIFE);
    client.inbox.lock().by_hand.insert(1, over);
    assert_eq!(by_hand(), [Some(false), Some(false)]);
}

#[test]
fn windows_nimble_hides_are_told_apart_from_ones_you_minimised() {
    let (fake, client) = client(vec![window(1, "One"), window(2, "Two"), window(3, "Three")]);
    let hidden = || {
        let windows = client.windows().unwrap();
        windows
            .iter()
            .map(|window| (window.minimised, window.hidden_by_nimble))
            .collect::<Vec<_>>()
    };
    client.set_minimised(1, true).unwrap();
    client.hide_for_user(2).unwrap();
    assert_eq!(hidden(), [(true, true), (true, false), (false, false)]);
    client.hide_for_user(1).unwrap();
    assert_eq!(hidden()[0], (true, false));
    client.set_minimised(1, false).unwrap();
    client.set_minimised(3, true).unwrap();
    fake.windows.lock().unwrap()[2]["minimised"] = json!(false);
    client.pointer().unwrap();
    assert_eq!(hidden()[2], (false, false));
    assert_eq!(
        client.set_minimised(9, true),
        Err("The window closed.".into())
    );
    assert!(client.inbox.lock().hidden.is_empty());
}

#[test]
fn a_workspace_hides_and_shows_its_windows_in_one_command() {
    let (fake, client) = client(vec![window(1, "One"), window(2, "Two")]);
    client.windows().unwrap();
    let commands = || std::mem::take(&mut *fake.unloads.lock().unwrap()).len();
    commands();
    for minimised in [true, false] {
        client.set_all_minimised(&[1, 2], minimised).unwrap();
        assert_eq!(commands(), 1);
        for window in client.windows().unwrap() {
            assert_eq!(
                (window.minimised, window.hidden_by_nimble),
                (minimised, minimised)
            );
        }
    }
    assert_eq!(
        client.set_all_minimised(&[1, 9], true),
        Err("The window closed.".into())
    );
    assert_eq!(client.inbox.lock().hidden, [1].into());
}

#[test]
fn a_window_that_refuses_its_frame_is_waited_for_once() {
    let (fake, client) = client(vec![window(1, "One"), window(2, "Two")]);
    fake.stubborn.lock().unwrap().insert(2);
    let moves = [1, 2].map(|id| Move { id, frame: FRAME });
    let timed = || {
        let began = Instant::now();
        client.move_windows(&moves).unwrap();
        began.elapsed()
    };
    assert!(timed() >= LANDING);
    assert!(timed() < LANDING);
    assert_eq!(Rect::from(client.windows().unwrap()[0].frame), FRAME);
    client.place_surface("Two", FRAME).unwrap();
    assert_eq!(fake.steps.lock().unwrap().last().unwrap()["surface"], "Two");
}

#[test]
fn a_frame_reported_after_a_command_answers_is_not_overwritten_by_the_answer() {
    let (fake, client) = client(vec![window(1, "One")]);
    fake.stubborn.lock().unwrap().insert(1);
    *fake.later.lock().unwrap() = vec![json!([1, Frame::from(FRAME)])];
    let moves = [Move {
        id: 1,
        frame: FRAME,
    }];
    client.move_windows(&moves).unwrap();
    assert_eq!(Rect::from(client.windows().unwrap()[0].frame), FRAME);
}

#[test]
fn events_say_what_changed_and_a_dropped_script_is_loaded_again() {
    let (fake, client) = client(vec![window(1, "One")]);
    let heard = Mutex::new(Vec::new());
    client.want();
    let ended = client.follow(&|event| {
        let mut heard = heard.lock().unwrap();
        heard.push(event);
        let token = json!(client.inbox.lock().token.clone());
        let mut snapshot = fake.snapshot();
        match heard.len() {
            1 => {
                snapshot["windows"][0]["title"] = json!("Renamed");
                fake.send(Message::Snapshot, &token, &snapshot);
                let frame = json!([1, { "x": 90, "y": 0, "width": 5, "height": 5 }]);
                fake.send(Message::Moved, &token, &frame);
            }
            2 => {
                snapshot["windows"][0]["frame"]["x"] = json!(90);
                snapshot["windows"]
                    .as_array_mut()
                    .unwrap()
                    .push(window(2, "Two"));
                fake.send(Message::Snapshot, &token, &snapshot);
            }
            3 => {
                snapshot = serde_json::to_value(&snapshot).unwrap();
                snapshot["displays"].as_array_mut().unwrap().pop();
                fake.send(Message::Snapshot, &token, &snapshot);
            }
            _ => {
                fake.loaded.lock().unwrap().clear();
            }
        }
    });
    assert_eq!(ended, Err("KWin dropped Nimble's script.".into()));
    assert_eq!(
        *heard.lock().unwrap(),
        [
            Event::Displays,
            Event::Moved,
            Event::Windows,
            Event::Displays
        ]
    );
    assert!(!fake.loaded(EVENTS));
    assert_eq!(client.windows().unwrap().len(), 1);
    assert!(fake.loaded(EVENTS));
}

fn own_surface() -> Value {
    let mut surface = window(OWN_SURFACE, "");
    surface["nimble"] = json!(true);
    surface
}

#[test]
fn the_app_under_nimbles_menu_or_panel_stays_in_front() {
    let (fake, client) = client(vec![window(1, "One"), window(2, "Two"), own_surface()]);
    assert_eq!(client.focused(), Ok(1));
    *fake.own_surface_over.lock().unwrap() = Some(2);
    client.pointer().unwrap();
    assert_eq!(client.focused(), Ok(1));
    client.hide_for_user(1).unwrap();
    assert_eq!(client.focused(), Ok(2));
}

#[test]
fn a_menu_already_open_when_the_script_loads_is_over_the_top_window() {
    let (fake, client) = client(vec![window(1, "One"), window(2, "Two"), own_surface()]);
    *fake.own_surface_over.lock().unwrap() = Some(2);
    assert_eq!(client.focused(), Ok(2));
}

#[test]
fn a_closed_panel_gives_the_keyboard_back_only_while_it_still_has_it() {
    let (fake, client) = client(vec![window(1, "One"), window(2, "Two"), own_surface()]);
    client.give_focus_back().unwrap();
    assert!(fake.steps.lock().unwrap().is_empty());
    *fake.own_surface_over.lock().unwrap() = Some(2);
    client.pointer().unwrap();
    client.give_focus_back().unwrap();
    assert_eq!(
        *fake.steps.lock().unwrap(),
        [json!({ "id": 1, "handBack": true })]
    );
}
