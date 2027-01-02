//! Benchmarks for the paths people use most: tiling windows, moving focus and
//! windows, switching Workspaces and loading the configuration. Run them with
//! `./build.sh perf` from the repository root; see docs/development.md.

use std::{
    collections::BTreeMap,
    fs,
    hint::black_box,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use criterion::{BatchSize, BenchmarkId, Criterion, criterion_group, criterion_main};
use nimble_lib::highlight::{
    HighlightSettings, HighlightState, Mark, Rect as HighlightRect, paint::rasterize_overlay,
};
use nimble_lib::runtime::config::ConfigStore;
use nimble_lib::tiling::actions::{Action, Direction};
use nimble_lib::tiling::animation::{AnimationConfig, Animator};
use nimble_lib::tiling::tree::Mode;
use nimble_lib::tiling::zones::Modifiers;
use nimble_lib::tiling::{
    Command, DeskView, Desktop, Engine, Move, Observed, Rect, Screen, Tiler, TilingConfig, WindowId,
};

#[cfg(target_os = "linux")]
#[allow(dead_code)]
#[path = "../src/x11_shortcuts/fake_server.rs"]
mod fake_server;

const AREA: Rect = Rect {
    x: 0,
    y: 0,
    width: 3840,
    height: 2160,
};

fn screen() -> Screen {
    Screen {
        id: "built-in".into(),
        name: "Built-in".into(),
        work_area: AREA,
        primary: true,
        built_in: true,
        app_kit_screen_index: None,
        former_name: None,
        dpi: None,
        bounds: None,
    }
}

fn windows(ids: impl Iterator<Item = WindowId>) -> Vec<Observed> {
    ids.enumerate()
        .map(|(index, id)| Observed {
            app_ids: Vec::new(),
            id,
            bundle_id: Some("com.example.Editor".into()),
            app_name: "Editor".into(),
            traits: Default::default(),
            frame: Rect {
                x: 80 + (index % 20) as i32 * 48,
                y: 80 + (index / 20) as i32 * 48,
                width: 800,
                height: 600,
            },
        })
        .collect()
}

#[derive(Default)]
struct DesktopState {
    windows: Vec<Observed>,
    focused: WindowId,
    pointer: Option<(i32, i32)>,
}

/// A desktop that moves and focuses windows at once, so the benchmarks
/// measure Nimble's own work rather than the system's.
struct FakeDesktop(Arc<Mutex<DesktopState>>);

impl Desktop for FakeDesktop {
    fn windows(&mut self) -> Result<Vec<Observed>, String> {
        Ok(self.0.lock().unwrap().windows.clone())
    }
    fn focused(&self) -> Result<WindowId, String> {
        Ok(self.0.lock().unwrap().focused)
    }
    fn focus(&self, id: WindowId) -> Result<(), String> {
        self.0.lock().unwrap().focused = id;
        Ok(())
    }
    fn front_to_back(&self, ids: &[WindowId]) -> Vec<WindowId> {
        ids.to_vec()
    }
    fn pointer(&self) -> Option<(i32, i32)> {
        self.0.lock().unwrap().pointer
    }
    fn live_frame(&self, id: WindowId) -> Result<Rect, String> {
        let state = self.0.lock().unwrap();
        let window = state.windows.iter().find(|window| window.id == id);
        window
            .map(|window| window.frame)
            .ok_or_else(|| "No window.".into())
    }
    fn apply(&mut self, moves: &[Move]) {
        let mut state = self.0.lock().unwrap();
        for movement in moves {
            if let Some(window) = state.windows.iter_mut().find(|w| w.id == movement.id) {
                window.frame = movement.frame;
            }
        }
    }
}

/// A tiler that has tiled `count` windows and settled, with the first focused.
fn settled_tiler(
    count: u64,
    config: &TilingConfig,
    desks: Option<DeskView>,
) -> (Tiler, Arc<Mutex<DesktopState>>) {
    let state = Arc::new(Mutex::new(DesktopState {
        windows: windows(1..=count),
        focused: 1,
        pointer: None,
    }));
    let mut tiler = Tiler::new(Box::new(FakeDesktop(state.clone())));
    if let Some(desks) = desks {
        tiler.set_desks(desks);
    }
    for _ in 0..4 {
        tiler
            .run(Command::Tick { active: true }, &[screen()], config)
            .expect("tile the benchmark windows");
    }
    (tiler, state)
}

fn tiling_step(criterion: &mut Criterion) {
    let screen = screen();
    let config = TilingConfig::default();
    let mut group = criterion.benchmark_group("tiling-step");
    for count in [10, 50, 200] {
        let windows = windows(1..=count);
        group.bench_with_input(
            BenchmarkId::from_parameter(count),
            &windows,
            |b, windows| {
                b.iter_batched_ref(
                    Engine::default,
                    |engine| {
                        engine.step(
                            black_box(std::slice::from_ref(&screen)),
                            black_box(windows),
                            black_box(&config),
                        )
                    },
                    BatchSize::LargeInput,
                );
            },
        );
    }
    group.finish();
}

fn tiling_settled(criterion: &mut Criterion) {
    let screens = [screen()];
    let config = TilingConfig::default();
    let mut group = criterion.benchmark_group("tiling-settled");
    for count in [10, 50, 200] {
        let mut windows = windows(1..=count);
        let mut engine = Engine::default();
        for _ in 0..4 {
            for movement in engine.step(&screens, &windows, &config) {
                if let Some(window) = windows.iter_mut().find(|w| w.id == movement.id) {
                    window.frame = movement.frame;
                }
            }
        }
        assert_eq!(engine.tiled() as u64, count);
        assert!(engine.step(&screens, &windows, &config).is_empty());
        group.bench_function(BenchmarkId::from_parameter(count), |b| {
            b.iter(|| engine.step(black_box(&screens), black_box(&windows), black_box(&config)));
        });
    }
    group.finish();
}

/// Moves focus right and back, or moves the focused window right and back, so
/// each pair of steps ends where it started.
fn window_actions(criterion: &mut Criterion) {
    let config = TilingConfig::default();
    let screens = [screen()];
    for (name, there, back) in [
        (
            "focus-move",
            Action::Focus(Direction::Right),
            Action::Focus(Direction::Left),
        ),
        (
            "window-move",
            Action::Move(Direction::Right),
            Action::Move(Direction::Left),
        ),
    ] {
        let mut group = criterion.benchmark_group(name);
        for count in [10, 50] {
            let (mut tiler, _state) = settled_tiler(count, &config, None);
            for action in [there, back] {
                tiler
                    .action(action, &screens, &config)
                    .unwrap_or_else(|error| panic!("{name} with {count} windows: {error}"));
            }
            group.bench_function(BenchmarkId::from_parameter(count), |b| {
                b.iter(|| {
                    for action in [there, back] {
                        tiler
                            .action(black_box(action), &screens, &config)
                            .expect("run the window action");
                    }
                });
            });
        }
        group.finish();
    }
}

fn window_move_with_full_history(criterion: &mut Criterion) {
    let config = TilingConfig::default();
    let screens = [screen()];
    let there = Action::Move(Direction::Right);
    let back = Action::Move(Direction::Left);
    let mut group = criterion.benchmark_group("window-move-full-history");
    for count in [10, 50] {
        let (mut tiler, _state) = settled_tiler(count, &config, None);
        for _ in 0..30 {
            for action in [there, back] {
                tiler
                    .action(action, &screens, &config)
                    .expect("fill the layout history");
            }
        }
        group.bench_function(BenchmarkId::from_parameter(count), |b| {
            b.iter(|| {
                for action in [there, back] {
                    tiler
                        .action(black_box(action), &screens, &config)
                        .expect("run the window action");
                }
            });
        });
    }
    group.finish();
}

fn focus_at_edge(criterion: &mut Criterion) {
    let config = TilingConfig::default();
    let screens = [screen()];
    let edge = Action::Focus(Direction::Left);
    let mut group = criterion.benchmark_group("focus-move-at-edge");
    for count in [10, 50] {
        let (mut tiler, state) = settled_tiler(count, &config, None);
        assert_eq!(
            tiler.action(edge, &screens, &config),
            Err("No tiled window in that direction.".into()),
            "the first of {count} windows has nothing to its left"
        );
        assert_eq!(state.lock().unwrap().focused, 1);
        group.bench_function(BenchmarkId::from_parameter(count), |b| {
            b.iter(|| tiler.action(black_box(edge), &screens, &config));
        });
    }
    group.finish();
}

fn focus_under_float(criterion: &mut Criterion) {
    let screens = [screen()];
    let config = TilingConfig::default();
    let mut group = criterion.benchmark_group("focus-under-float");
    for count in [10, 50, 200] {
        let (mut tiler, state) = settled_tiler(count, &config, None);
        let tick = |tiler: &mut Tiler| {
            tiler
                .run(Command::Tick { active: true }, &screens, &config)
                .expect("check the benchmark windows");
        };
        tiler
            .action(Action::Float, &screens, &config)
            .expect("float a benchmark window");
        tick(&mut tiler);
        group.bench_function(BenchmarkId::from_parameter(count), |b| {
            b.iter(|| {
                for id in [2, 3] {
                    state.lock().unwrap().focused = id;
                    tick(&mut tiler);
                }
            });
        });
    }
    group.finish();
}

fn scrolling_focus(criterion: &mut Criterion) {
    let config = TilingConfig {
        layout: Mode::Scrolling,
        ..TilingConfig::default()
    };
    let screens = [screen()];
    let mut group = criterion.benchmark_group("scrolling-focus-move");
    for count in [10, 50] {
        let (mut tiler, state) = settled_tiler(count, &config, None);
        let steps = [
            (Action::Focus(Direction::Right), 2),
            (Action::Focus(Direction::Left), 1),
        ];
        for (action, focused) in steps {
            tiler
                .action(action, &screens, &config)
                .expect("scroll to the next window");
            let state = state.lock().unwrap();
            assert_eq!(state.focused, focused);
            let main = state.windows.iter().find(|w| w.id == focused).unwrap();
            assert_eq!(main.frame.x + main.frame.width / 2, AREA.width / 2);
        }
        group.bench_function(BenchmarkId::from_parameter(count), |b| {
            b.iter(|| {
                for (action, _) in steps {
                    tiler
                        .action(black_box(action), &screens, &config)
                        .expect("scroll to the next window");
                }
            });
        });
    }
    group.finish();
}

/// Moves focus right and back in a layout where the fast path either works
/// from stored targets (Zones, Split, Main and stack) or must read every
/// window after the move (Accordion), so each pair of steps ends where it
/// started.
fn layout_focus(criterion: &mut Criterion) {
    let screens = [screen()];
    for (name, layout) in [
        ("zones-focus-move", Mode::Zones),
        ("accordion-focus-move", Mode::Accordion),
        ("split-focus-move", Mode::Split),
        ("main-and-stack-focus-move", Mode::MainAndStack),
    ] {
        let config = TilingConfig {
            layout,
            ..TilingConfig::default()
        };
        let mut group = criterion.benchmark_group(name);
        for count in [10, 50] {
            let (mut tiler, state) = settled_tiler(count, &config, None);
            let mut visited = Vec::new();
            for _ in 0..2 {
                for direction in [Direction::Right, Direction::Left] {
                    tiler
                        .action(Action::Focus(direction), &screens, &config)
                        .unwrap_or_else(|error| panic!("{name} with {count} windows: {error}"));
                    visited.push(state.lock().unwrap().focused);
                }
            }
            assert_ne!(visited[0], visited[1], "{name} moved focus");
            assert_eq!(visited[..2], visited[2..], "{name} repeats the same moves");
            group.bench_function(BenchmarkId::from_parameter(count), |b| {
                b.iter(|| {
                    for direction in [Direction::Right, Direction::Left] {
                        tiler
                            .action(black_box(Action::Focus(direction)), &screens, &config)
                            .expect("move focus");
                    }
                });
            });
        }
        group.finish();
    }
}

/// Switches the display between two Workspaces of `count` windows each, the
/// way the manager does: a new desk view, then one retile.
fn workspace_switch(criterion: &mut Criterion) {
    let config = TilingConfig::default();
    let screens = [screen()];
    let view = |count: u64, selected: &str| DeskView {
        members: (1..=2 * count)
            .map(|id| (id, if id <= count { "Code" } else { "Review" }.to_owned()))
            .collect(),
        displays: ["Code", "Review"]
            .map(|desk| (desk.to_owned(), "built-in".to_owned()))
            .into(),
        selected: BTreeMap::from([("built-in".to_owned(), selected.to_owned())]),
        ..DeskView::default()
    };
    let mut group = criterion.benchmark_group("workspace-switch");
    for count in [10, 50] {
        let (mut tiler, state) = settled_tiler(2 * count, &config, Some(view(count, "Code")));
        let views = [view(count, "Review"), view(count, "Code")];
        // Tiled windows sit side by side on screen; the starting cascade overlaps.
        let tiled = |ids: std::ops::RangeInclusive<u64>| {
            let state = state.lock().unwrap();
            let frames: Vec<Rect> = state
                .windows
                .iter()
                .filter(|w| ids.contains(&w.id))
                .map(|w| w.frame)
                .collect();
            let overlap = |a: &Rect, b: &Rect| {
                a.x < b.x + b.width
                    && b.x < a.x + a.width
                    && a.y < b.y + b.height
                    && b.y < a.y + a.height
            };
            frames.iter().all(|f| AREA.contains(f.x, f.y))
                && frames
                    .iter()
                    .enumerate()
                    .all(|(i, a)| frames[i + 1..].iter().all(|b| !overlap(a, b)))
        };
        let code = 1..=count;
        let review = count + 1..=2 * count;
        assert!(tiled(code.clone()) && !tiled(review.clone()));
        for (desks, shown) in [(&views[0], review), (&views[1], code)] {
            tiler.set_desks(desks.clone());
            tiler
                .retile(&screens, Some(&config))
                .expect("switch Workspaces");
            assert!(tiled(shown), "the Workspace switched to is tiled");
        }
        group.bench_function(BenchmarkId::from_parameter(count), |b| {
            b.iter(|| {
                for desks in &views {
                    tiler.set_desks(black_box(desks.clone()));
                    tiler
                        .retile(&screens, Some(&config))
                        .expect("switch Workspaces");
                }
            });
        });
    }
    group.finish();
}

/// One look at a dragged window: follow it and work out the preview, 40 times
/// a second while the button is down.
fn drag_preview(criterion: &mut Criterion) {
    let config = TilingConfig::default();
    let screens = [screen()];
    let zone_key = Modifiers {
        control: !cfg!(target_os = "macos"),
        command: cfg!(target_os = "macos"),
        ..Modifiers::default()
    };
    for (name, modifiers) in [
        ("drag-preview", Modifiers::default()),
        ("drag-zones", zone_key),
    ] {
        let mut group = criterion.benchmark_group(name);
        for count in [10, 50] {
            let (mut tiler, state) = settled_tiler(count, &config, None);
            {
                let mut state = state.lock().unwrap();
                let over = state.windows[1].frame;
                state.pointer = Some((over.x + over.width / 2, over.y + over.height / 2));
                state.windows[0].frame.x += 300;
                state.windows[0].frame.y += 300;
            }
            assert!(tiler.track_drag(None, None), "{name} follows the window");
            assert!(tiler.drag_preview(&screens, modifiers).is_some(), "{name}");
            group.bench_function(BenchmarkId::from_parameter(count), |b| {
                b.iter(|| {
                    tiler.track_drag(None, None);
                    tiler.drag_preview(black_box(&screens), black_box(modifiers))
                });
            });
        }
        group.finish();
    }
}

fn move_key_resize(criterion: &mut Criterion) {
    use nimble_lib::tiling::pointer::Corner;
    let start = Rect {
        x: 960,
        y: 540,
        width: 1920,
        height: 1080,
    };
    let corner = Corner {
        left: true,
        top: true,
    };
    let smallest = (800, 600);
    let largest = (2400, 1350);
    let motions = [(200, 150), (1500, 900), (-900, -700)];
    criterion.bench_function("move-key-resize", |b| {
        let mut turn = 0;
        b.iter(|| {
            turn = (turn + 1) % motions.len();
            let asked = corner.resize(
                black_box(start),
                black_box(motions[turn]),
                black_box(smallest),
                black_box(largest),
            );
            corner.hold(asked, black_box(smallest))
        });
    });
}

/// One frame of every window gliding to a new tile.
fn glide_frame(criterion: &mut Criterion) {
    let config = AnimationConfig {
        retile: true,
        duration: 500,
        ..AnimationConfig::default()
    };
    let mut group = criterion.benchmark_group("glide-frame");
    for count in [10, 50] {
        let mut animator = Animator::default();
        let now = Instant::now();
        for window in windows(1..=count) {
            let to = Rect {
                x: window.frame.x + 900,
                ..window.frame
            };
            animator.retarget(window.id, window.frame, to, &config, now);
        }
        let halfway = now + Duration::from_millis(250);
        group.bench_function(BenchmarkId::from_parameter(count), |b| {
            b.iter(|| animator.tick(black_box(halfway), false));
        });
    }
    group.finish();
}

/// Focus following the pointer reads cached frames on every pointer motion.
fn pointer_hover(criterion: &mut Criterion) {
    use nimble_lib::tiling::pointer::{Holds, Hover};
    let tiles: Vec<Observed> = windows(1..=50)
        .into_iter()
        .enumerate()
        .map(|(index, window)| Observed {
            frame: Rect {
                x: (index % 10) as i32 * 384,
                y: (index / 10) as i32 * 432,
                width: 384,
                height: 432,
            },
            ..window
        })
        .collect();
    let screens = [screen()];
    let mut group = criterion.benchmark_group("pointer-hover");
    group.bench_function("motion", |b| {
        let mut hover = Hover::default();
        hover.refresh(&screens, &tiles);
        let now = Instant::now();
        let spots = [(3700, 2000), (3300, 2000)];
        let mut turn = 0;
        b.iter(|| {
            turn ^= 1;
            hover.moved(black_box(spots[turn]), false, Some(1), now);
            let wait = Duration::from_millis(150);
            black_box(hover.due(wait, Holds::default(), |_| false, Some(1), now))
        });
    });
    group.bench_function("refresh-50", |b| {
        let mut hover = Hover::default();
        b.iter(|| hover.refresh(black_box(&screens), black_box(&tiles)));
    });
    group.finish();
}

fn bar_rows(criterion: &mut Criterion) {
    let names = ["Code", "Review", "Mail", "Chat", "Web", "Notes"];
    let mut group = criterion.benchmark_group("bar-rows");
    for count in [10, 50] {
        let rows = nimble_lib::manager::bar_rows_to_measure(&names, count, vec![screen()])
            .expect("Workspaces for the bar");
        assert_eq!(rows() as u64, count, "every window is counted once");
        group.bench_function(BenchmarkId::from_parameter(count), |b| {
            b.iter(|| black_box(rows()));
        });
    }
    group.finish();
}

fn preset_resolution(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("preset-resolution");
    for count in [4, 16] {
        let resolve = nimble_lib::manager::preset_resolution_to_measure(count);
        assert_eq!(resolve(), count, "every display resolves a preset");
        group.bench_function(BenchmarkId::from_parameter(count), |b| {
            b.iter(|| black_box(resolve()));
        });
    }
    group.finish();
}

fn key_matching(criterion: &mut Criterion) {
    let mut keys = Vec::new();
    for number in 1..=9 {
        keys.push((
            format!("Alt+{number}"),
            format!("workspace-switch {number}"),
        ));
        keys.push((
            format!("Alt+Shift+{number}"),
            format!("workspace-send-and-follow {number}"),
        ));
    }
    for (key, direction) in [("H", "left"), ("J", "down"), ("K", "up"), ("L", "right")] {
        keys.push((format!("Alt+{key}"), format!("focus {direction}")));
        keys.push((format!("Alt+Shift+{key}"), format!("move {direction}")));
    }
    for (key, command) in [
        ("Alt+BracketLeft", "previous"),
        ("Alt+BracketRight", "next"),
        ("Alt+Comma", "workspace-previous --no-wrap"),
        ("Alt+Period", "workspace-next --no-wrap"),
        ("Alt+O", "focus-display next"),
        ("Alt+Shift+O", "send-to-display next"),
        ("Alt+C", "toggle-display-awake"),
        ("Alt+Shift+Slash", "show-keys"),
    ] {
        keys.push((key.into(), command.into()));
    }
    let keys: Vec<(&str, &str)> = keys
        .iter()
        .map(|(key, command)| (key.as_str(), command.as_str()))
        .collect();
    let mut press = nimble_lib::manager::key_matching_to_measure(&keys).expect("read the keys");
    assert!(press() >= keys.len(), "every key runs a command");
    criterion.bench_function("key-matching", |b| b.iter(|| black_box(press())));
}

/// One wheel event through the pointer source: without a modifier it must
/// leave at once, as every scroll on the system passes through it.
fn wheel_binding(criterion: &mut Criterion) {
    use nimble_lib::runtime::action::Platform;
    use nimble_lib::tiling::gestures::{Gestures, WheelSteps, wheel_event};
    let mut table = BTreeMap::new();
    for (key, command) in [
        ("Alt+WheelUp", "previous"),
        ("Alt+WheelDown", "next"),
        ("Alt+Shift+WheelUp", "workspace-previous"),
        ("Alt+Shift+WheelDown", "workspace-next"),
        ("Alt+MiddleClick", "toggle-float"),
        ("Alt+Button4", "workspace-back"),
    ] {
        table.insert(key.to_owned(), command.into());
    }
    let gestures = Gestures::new(&table, Platform::Macos);
    let alt = Modifiers {
        alt: true,
        ..Modifiers::default()
    };
    let mut group = criterion.benchmark_group("wheel-binding");
    for (name, held) in [("no-modifier", Modifiers::default()), ("held", alt)] {
        let mut steps = WheelSteps::default();
        group.bench_function(name, |b| {
            b.iter(|| {
                black_box(wheel_event(
                    black_box(&gestures),
                    &mut steps,
                    black_box(held),
                    (true, 0.4),
                    true,
                    Instant::now(),
                ))
                .is_some()
            });
        });
    }
    group.finish();
}

/// One trackpad touch frame through the swipe recogniser: most frames are
/// two fingers scrolling, which must cost almost nothing, and a swipe's
/// frames run every few milliseconds while the fingers move.
fn swipe_frame(criterion: &mut Criterion) {
    use nimble_lib::tiling::gestures::SwipeSteps;
    let mut group = criterion.benchmark_group("swipe-frame");
    for (name, fingers) in [("two-fingers", 2), ("three-fingers", 3)] {
        let mut steps = SwipeSteps::default();
        let mut x = 0.0_f64;
        group.bench_function(name, |b| {
            b.iter(|| {
                x += 0.01;
                black_box(steps.frame(black_box(fingers), (x, 0.0), false))
            });
        });
    }
    group.finish();
}

fn configuration() -> (tempfile::TempDir, ConfigStore) {
    let folder = tempfile::tempdir().expect("create benchmark configuration folder");
    let store = ConfigStore::new(folder.path());
    fs::write(
        store.file("settings"),
        r#"version = 2
include = [
    { path = "tiling.toml", into = "tiling" },
    { path = "benches.toml", into = "benches" },
]
"#,
    )
    .expect("write configuration entry point");
    fs::write(
        store.file("tiling"),
        r#"
version = 1
layout = "tiles"
inner = 8
float = [{ appName = "Calculator" }]
exclude = [{ appName = "Music" }]

[workspaces]
mode = "focus"

[[workspaces.named]]
name = "Code"
layout = "tiles"

[[workspaces.named]]
name = "Review"
layout = "accordion"
"#,
    )
    .expect("write tiling and Workspace configuration");
    fs::write(
        store.file("benches"),
        r#"
version = 1

[[profiles]]
id = "code"
name = "Code"
landingWorkspace = "Code"

[[profiles.items]]
id = "editor"
label = "Editor"
targets = { macos = { type = "app", app = { kind = "bundleId", id = "com.example.Editor" } }, windows = { type = "unavailable" }, linux = { type = "unavailable" } }

[[profiles]]
id = "review"
name = "Review"
landingWorkspace = "Review"

[[profiles.items]]
id = "browser"
label = "Browser"
targets = { macos = { type = "app", app = { kind = "bundleId", id = "com.example.Browser" } }, windows = { type = "unavailable" }, linux = { type = "unavailable" } }
"#,
    )
    .expect("write Bench configuration");
    (folder, store)
}

fn config_load(criterion: &mut Criterion) {
    let (_folder, store) = configuration();
    let loaded = store.load().expect("load benchmark configuration");
    for namespace in ["tiling", "desks", "workspace"] {
        assert!(loaded.document.namespaces.contains_key(namespace));
    }
    assert!(loaded.recovered_from.is_none() && loaded.bench_error.is_none());
    criterion.bench_function("config-load", |b| {
        b.iter(|| {
            black_box(&store)
                .load()
                .expect("load benchmark configuration")
        });
    });
}

fn tiling_config_read(criterion: &mut Criterion) {
    let (_folder, store) = configuration();
    store.load().expect("load benchmark configuration");
    let read = || {
        let tiling = store
            .peek_namespace("tiling")
            .expect("read the tiling settings");
        TilingConfig::from_namespace(tiling.as_ref()).expect("parse the tiling settings")
    };
    let config = read();
    assert_eq!(config.float.len(), 1);
    assert_eq!(config.exclude.len(), 1);
    criterion.bench_function("tiling-config-read", |b| b.iter(|| black_box(read())));
}

fn snippets(criterion: &mut Criterion) {
    const APPS: [&str; 4] = ["Slack", "Mail", "Safari", "Notes"];
    let folder = tempfile::tempdir().expect("a folder for the snippets");
    let store = ConfigStore::new(folder.path());
    let mut text = String::from("version = 2\n\n[snippets]\n");
    for index in 0..500 {
        text.push_str(&format!(
            "\"Reply {index}\" = \"Thanks for number {index}, sent {{today}}.\"\n"
        ));
    }
    for index in 500..1000 {
        text.push_str(&format!(
            "\n[snippets.\"Reply {index}\"]\ntext = \"\"\"\nHi,\n{{cursor}}\nNumber {index}, sent {{today}}.\"\"\"\napps = [\"{}\"]\n",
            APPS[index % APPS.len()]
        ));
    }
    fs::write(store.file("settings"), text).expect("write the snippets");
    let used = folder.path().join("used.json");
    let uses: BTreeMap<_, _> = (0..1000)
        .step_by(3)
        .map(|index| (format!("Reply {index}"), index))
        .collect();
    fs::write(
        &used,
        serde_json::to_vec(&uses).expect("describe the last uses"),
    )
    .expect("write the last uses");
    let front = [APPS[0].to_owned()];
    let open = || nimble_lib::snippets::choices(&store, &front, &used).expect("list the snippets");
    let opened = serde_json::to_value(open()).expect("describe the selector");
    assert_eq!(opened["total"], 1000);
    assert_eq!(opened["groups"][1]["snippets"][0]["name"], "Reply 498");
    criterion.bench_function("snippets-open/1000", |b| b.iter(|| black_box(open())));
    let prepare = || {
        nimble_lib::snippets::prepared(&store, black_box("Reply 999"))
            .expect("read the snippets")
            .expect("a saved snippet")
    };
    criterion.bench_function("snippets-prepare/1000", |b| b.iter(|| black_box(prepare())));
}

fn highlight_rasterize(criterion: &mut Criterion) {
    let settings = HighlightSettings {
        enabled: true,
        mark: Mark::Frame,
        width: 2,
        ..HighlightSettings::default()
    };
    let rect = HighlightRect {
        x: 16.0,
        y: 16.0,
        width: 800.0,
        height: 600.0,
    };
    let state = HighlightState {
        visible: true,
        rect: Some(rect),
        settings,
        desk_color: None,
        signal: None,
        solid: false,
        moving: false,
        mark: true,
        fill: None,
        label: String::new(),
        serial: 1,
        corner_radius: None,
    };
    let (width, height) = (832, 632);
    let mut buffer = vec![0u8; width * height * 4];
    criterion.bench_function("highlight-rasterize", |b| {
        b.iter(|| {
            rasterize_overlay(
                black_box(&mut buffer),
                width,
                height,
                black_box(&state),
                1.0,
                true,
                None,
            );
        });
    });
}

#[cfg(target_os = "linux")]
fn shortcut_press(criterion: &mut Criterion) {
    const H: u32 = 0x48;
    const CONTROL_ALT: u16 = 0b1100;
    let (server, connection) = fake_server::FakeServer::start(&[H], Vec::new());
    let shortcuts =
        nimble_lib::x11_shortcuts::Shortcuts::start(move || Ok((connection, fake_server::ROOT)));
    let (seen, events) = std::sync::mpsc::channel();
    shortcuts
        .register(
            nimble_lib::leader::shortcut::parse("Control+Alt+H").unwrap(),
            move |pressed| seen.send(pressed).unwrap(),
        )
        .unwrap();
    let keycode = server.keycode(H);
    criterion.bench_function("shortcut-press", |b| {
        b.iter(|| {
            for down in [true, false] {
                server.key(keycode, CONTROL_ALT, down);
                assert_eq!(events.recv().unwrap(), down);
            }
        });
    });
}

#[cfg(not(target_os = "linux"))]
fn shortcut_press(_: &mut Criterion) {}

criterion_group!(
    benches,
    tiling_step,
    tiling_settled,
    window_actions,
    window_move_with_full_history,
    focus_at_edge,
    focus_under_float,
    scrolling_focus,
    layout_focus,
    workspace_switch,
    drag_preview,
    move_key_resize,
    glide_frame,
    pointer_hover,
    bar_rows,
    preset_resolution,
    key_matching,
    wheel_binding,
    swipe_frame,
    config_load,
    tiling_config_read,
    snippets,
    highlight_rasterize,
    shortcut_press
);
criterion_main!(benches);
