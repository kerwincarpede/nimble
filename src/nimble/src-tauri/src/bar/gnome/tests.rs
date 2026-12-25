use super::*;
use crate::bar::menu_theme::{Shown, Spot, resolve};
use crate::bar::preset::Preset;
use crate::gnome::{BAR_VERSION, PROTOCOL};
use crate::wayland::fake::{Fake, display, frame, window};

const TITLE: &str = "Workspace bar monitor-0";

fn shell() -> Arc<Fake> {
    let mut bar = window(90, 1, "nimble");
    bar.title = TITLE.into();
    bar.nimble = true;
    let mut below_top_bar = display(0, frame(0, 0, 1280, 800));
    below_top_bar.work_area = frame(0, 32, 1280, 768);
    Arc::new(Fake {
        displays: Mutex::new(vec![below_top_bar]),
        windows: Mutex::new(vec![window(1, 40, "editor"), bar]),
        focused: Mutex::new(1),
        version: Mutex::new(Some((PROTOCOL, BAR_VERSION))),
        ..Fake::default()
    })
}

fn worker(shell: &Arc<Fake>) -> Worker {
    Worker {
        shell: Some(shell.clone()),
        ..Worker::default()
    }
}

fn settings(layout: &str) -> BarSettings {
    serde_json::from_value(serde_json::json!({
        "enabled": true,
        "displays": { "monitor-0": { "name": "Display 1", "layout": layout } }
    }))
    .unwrap()
}

fn planned(worker: &Worker, layout: &str) -> Plan {
    let Extension::Ready(displays) = worker.look() else {
        panic!("the extension can place bars");
    };
    plan(&displays, &settings(layout), false).remove(0)
}

fn closed(plan: &Plan) -> Placement {
    let (frame, _) = place_on(plan.desktop_height, plan.closed, plan.closed, plan.visible);
    Placement {
        title: plan.title.clone(),
        frame,
        strip: plan.strip,
        keyboard: false,
    }
}

fn opened(plan: &Plan) -> Placement {
    let layout = Layout::from_name(plan.display.layout).unwrap();
    let (panel, _) = placement::detail_frame(
        plan.closed,
        plan.visible,
        layout,
        PanelId::Overview,
        1,
        1,
        None,
    );
    let (frame, _) = place_on(plan.desktop_height, panel, plan.closed, plan.visible);
    Placement {
        frame,
        keyboard: true,
        ..closed(plan)
    }
}

#[test]
fn a_bar_is_placed_once_below_gnomes_top_bar_with_its_row_reserved() {
    for layout in ["full", "capsules", "rail-left"] {
        let shell = shell();
        let mut worker = worker(&shell);
        let bar = closed(&planned(&worker, layout));
        worker.place(bar.clone()).unwrap();
        worker.place(bar).unwrap();
        let bars = shell.bars.lock().unwrap().clone();
        assert_eq!(bars.len(), 1, "{layout}");
        assert_eq!(bars[0].title, TITLE);
        assert_eq!((bars[0].frame.x, bars[0].frame.y), (0, 32));
        assert_eq!(bars[0].frame.width, 1280);
        let strip = bars[0].strip.unwrap();
        assert_eq!((strip.x, strip.y, strip.width), (0, 32, 1280));
        assert!(strip.height > 0 && strip.height < 100, "{strip:?}");
    }
}

#[test]
fn tiling_loses_the_bars_strip_exactly_once() {
    let shell = shell();
    let mut worker = worker(&shell);
    let bar = closed(&planned(&worker, "full"));
    let strip = bar.strip.unwrap();
    worker.place(bar.clone()).unwrap();
    let work: Rect = shell.displays().unwrap()[0].work_area.into();
    assert_eq!(work.y, strip.bottom());
    assert_eq!(crate::bar::available_area("monitor-0", work), work);
    assert_eq!(closed(&planned(&worker, "full")), bar);
}

#[test]
fn the_bars_own_strip_is_not_a_display_change() {
    let shell = shell();
    let mut worker = worker(&shell);
    let before = worker.look();
    worker.place(closed(&planned(&worker, "full"))).unwrap();
    assert_eq!(worker.look(), before);
}

#[test]
fn an_open_panel_grows_the_window_and_leaves_the_strip() {
    let shell = shell();
    let mut worker = worker(&shell);
    let plan = planned(&worker, "full");
    worker.place(closed(&plan)).unwrap();
    worker.place(opened(&plan)).unwrap();
    worker.place(closed(&plan)).unwrap();
    let bars = shell.bars.lock().unwrap().clone();
    assert_eq!(bars.len(), 3);
    assert!(bars[1].frame.height > bars[0].frame.height);
    assert_eq!(bars[1].frame.y, bars[0].frame.y);
    assert!(bars.iter().all(|bar| bar.strip == bars[0].strip));
    assert_eq!(bars[2], bars[0]);
}

#[test]
fn the_reserved_space_goes_with_the_bar() {
    let shell = shell();
    let mut worker = worker(&shell);
    let bar = closed(&planned(&worker, "full"));
    worker.place(bar.clone()).unwrap();
    assert!(shell.reserved.lock().unwrap().contains_key(TITLE));
    worker.release(TITLE);
    assert!(shell.reserved.lock().unwrap().is_empty());
    worker.place_again();
    assert_eq!(shell.bars.lock().unwrap().len(), 1);
    worker.place(bar).unwrap();
    assert_eq!(shell.bars.lock().unwrap().len(), 2);
}

#[test]
fn bars_come_back_after_the_extension_forgot_them() {
    let shell = shell();
    let mut worker = worker(&shell);
    worker.place(closed(&planned(&worker, "full"))).unwrap();
    shell.reserved.lock().unwrap().clear();
    worker.place_again();
    assert!(shell.reserved.lock().unwrap().contains_key(TITLE));
}

#[test]
fn a_panel_closes_when_another_window_takes_the_keyboard() {
    let shell = shell();
    let mut worker = worker(&shell);
    let plan = planned(&worker, "full");
    worker.place(closed(&plan)).unwrap();
    assert_eq!(worker.focus().1, None);
    worker.place(opened(&plan)).unwrap();
    assert_eq!(*shell.focused.lock().unwrap(), 90);
    assert_eq!(worker.focus().1, None);
    *shell.focused.lock().unwrap() = 1;
    let (front, close) = worker.focus();
    assert_eq!(front.map(|window| window.id), Some(1));
    assert_eq!(close.as_deref(), Some(TITLE));
    worker.place(closed(&plan)).unwrap();
    assert_eq!(worker.focus().1, None);
}

#[test]
fn a_click_on_the_empty_desktop_closes_the_panel() {
    let shell = shell();
    let mut worker = worker(&shell);
    let plan = planned(&worker, "full");
    worker.place(opened(&plan)).unwrap();
    *shell.focused.lock().unwrap() = 0;
    assert_eq!(worker.focus().1.as_deref(), Some(TITLE));
}

#[test]
fn an_old_extension_asks_for_an_update_and_places_nothing() {
    let shell = shell();
    let mut worker = worker(&shell);
    let bar = closed(&planned(&worker, "full"));
    *shell.version.lock().unwrap() = Some((PROTOCOL, BAR_VERSION - 1));
    assert_eq!(worker.look(), Extension::Old);
    assert_eq!(reason(Some(&Extension::Old)), Some(UPDATE));
    assert!(worker.place(bar.clone()).is_err());
    assert!(worker.place(bar).is_ok());
    assert!(shell.bars.lock().unwrap().is_empty());
}

#[test]
fn an_extension_that_is_off_says_to_turn_it_on() {
    let shell = shell();
    *shell.version.lock().unwrap() = None;
    assert_eq!(worker(&shell).look(), Extension::Off);
    assert_eq!(Worker::default().look(), Extension::Off);
    assert_eq!(reason(Some(&Extension::Off)), Some(TURN_ON));
    assert_eq!(reason(Some(&Extension::Ready(Vec::new()))), None);
}

#[test]
fn a_fullscreen_display_keeps_its_bar_and_counts_as_hidden() {
    let shell = shell();
    shell.displays.lock().unwrap()[0].fullscreen = true;
    let plan = planned(&worker(&shell), "full");
    assert!(plan.full_screen && plan.strip.is_some());
}

#[test]
fn each_display_gets_a_bar_with_its_own_title() {
    let shell = shell();
    let mut second = display(1, frame(1280, 0, 1024, 768));
    second.work_area = second.frame;
    shell.displays.lock().unwrap().push(second);
    let Extension::Ready(displays) = worker(&shell).look() else {
        panic!("the extension can place bars");
    };
    let bars = plan(&displays, &settings("full"), false);
    let placed: Vec<_> = bars.iter().map(closed).collect();
    assert_eq!(placed[0].title, TITLE);
    assert_eq!(placed[1].title, "Workspace bar monitor-1");
    assert_eq!((placed[1].frame.x, placed[1].frame.y), (1280, 0));
    assert_eq!(placed[1].strip.unwrap().x, 1280);
}

fn beside_panels() -> Vec<model::Display> {
    let mut wide = display(0, frame(0, 0, 2560, 1080));
    wide.primary = true;
    wide.clear_area = Some(frame(62, 32, 2498, 1048));
    let mut second = display(1, frame(2560, 0, 1920, 1080));
    second.primary = false;
    second.clear_area = Some(second.frame);
    vec![wide, second]
}

#[test]
fn a_panel_leaves_the_size_a_display_is_known_by_alone() {
    let bars = plan(&beside_panels(), &settings("full"), false);
    assert_eq!(bars[0].display.kind, "ultrawide");
    assert_eq!(bars[0].display.area, [0.0, 0.0, 2560.0, 1080.0]);
    assert_eq!(bars[1].display.kind, "external");
    assert_eq!(bars[1].display.area, [2560.0, 0.0, 1920.0, 1080.0]);
    let bar = closed(&bars[0]);
    assert_eq!((bar.frame.x, bar.frame.y, bar.frame.width), (62, 32, 2498));
    let strip = bar.strip.unwrap();
    assert_eq!((strip.x, strip.y, strip.width), (62, 32, 2498));
}

#[test]
fn a_menu_finds_the_bar_on_its_own_display_under_gnomes_top_bar() {
    let bars: Vec<_> = plan(&beside_panels(), &settings("full"), false)
        .into_iter()
        .zip(["halo", "ember"])
        .map(|(plan, skin)| Shown {
            area: plan.display.area,
            primary: plan.display.primary,
            in_use: false,
            preset: Preset {
                skin: skin.into(),
                ..Preset::default()
            },
        })
        .collect();
    let main = [0.0, 0.0, 2560.0, 1080.0];
    let second = [2560.0, 0.0, 1920.0, 1080.0];
    for (bounds, skin) in [(main, "halo"), (second, "ember")] {
        let theme = resolve(&bars, &Spot::Display(vec![(bounds, main)]));
        assert_eq!(serde_json::to_value(theme).unwrap()["skin"], skin);
    }
}
