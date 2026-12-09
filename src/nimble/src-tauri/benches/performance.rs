use std::{fs, hint::black_box};

use criterion::{BatchSize, BenchmarkId, Criterion, criterion_group, criterion_main};
use nimble_lib::runtime::config::ConfigStore;
use nimble_lib::tiling::{Engine, Observed, Rect, Screen, TilingConfig};

fn tiling_step(criterion: &mut Criterion) {
    let area = Rect {
        x: 0,
        y: 0,
        width: 3840,
        height: 2160,
    };
    let screen = Screen {
        id: "built-in".into(),
        name: "Built-in".into(),
        work_area: area,
        primary: true,
        built_in: true,
        app_kit_screen_index: None,
    };
    let config = TilingConfig::default();
    let mut group = criterion.benchmark_group("tiling-step");
    for count in [10, 50, 200] {
        let windows: Vec<_> = (0..count)
            .map(|index| Observed {
                app_ids: Vec::new(),
                id: index + 1,
                bundle_id: Some("com.example.Editor".into()),
                app_name: "Editor".into(),
                frame: Rect {
                    x: 80 + (index % 20) as i32 * 48,
                    y: 80 + (index / 20) as i32 * 48,
                    width: 800,
                    height: 600,
                },
            })
            .collect();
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
                    BatchSize::SmallInput,
                );
            },
        );
    }
    group.finish();
}

fn config_load(criterion: &mut Criterion) {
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

criterion_group!(benches, tiling_step, config_load);
criterion_main!(benches);
