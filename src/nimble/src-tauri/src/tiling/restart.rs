use super::isolation::Identity;
use super::scrolling::Peek;
use super::tree::{Container, Mode, Node};
use super::{
    DeskView, Engine, Observed, Screen, Tiler, TilingConfig, Tracked, WindowId, rename_key,
    rename_values,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::Path;
use std::path::PathBuf;

const VERSION: u32 = 1;
const MAX_BYTES: u64 = 4 * 1024 * 1024;
const MAX_INCOMPLETE_SAMPLES: u8 = 2;

#[derive(Clone, Deserialize, Serialize)]
struct Window {
    identity: Identity,
    workspace: Option<String>,
    float_override: Option<(bool, bool)>,
    #[serde(default)]
    zone_float: bool,
    #[serde(default)]
    pre_zone_size: Option<(i32, i32)>,
}

#[derive(Deserialize, Serialize)]
pub(crate) struct Snapshot {
    version: u32,
    windows: BTreeMap<WindowId, Window>,
    trees: BTreeMap<String, Container>,
    layouts: BTreeMap<String, Mode>,
    fullscreen: BTreeMap<String, WindowId>,
    focus: BTreeMap<String, WindowId>,
    #[serde(default)]
    zone_assignments: BTreeMap<String, super::zones::Assignments>,
    #[serde(default)]
    workspace_modes: BTreeMap<String, Mode>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    scrolling_amounts: BTreeMap<String, Peek>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    main_areas: BTreeMap<String, super::main_stack::MainArea>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    main_shapes: BTreeMap<String, super::main_stack::Shape>,
    pub(crate) selected: BTreeMap<String, String>,
    pub(crate) current: String,
}

#[derive(Default)]
pub(crate) struct Restart {
    path: Option<PathBuf>,
    pub(crate) pending: Option<Snapshot>,
    incomplete_samples: u8,
    /// Saved windows that were out of view when the layout was restored, such
    /// as minimised ones. Each is put back when it comes into view.
    missing: Vec<Window>,
}

impl Restart {
    pub(crate) fn open(path: PathBuf) -> Self {
        let pending = read(&path);
        Self {
            path: Some(path),
            pending,
            ..Self::default()
        }
    }

    pub(super) fn rename(&mut self, old: &str, new: &str) {
        if let Some(pending) = &mut self.pending {
            pending.rename(old, new);
        }
        rename_values(
            self.missing
                .iter_mut()
                .filter_map(|window| window.workspace.as_mut()),
            old,
            new,
        );
    }

    fn take_when_ready(&mut self, fresh: bool) -> Option<Snapshot> {
        if self.pending.is_some() && !fresh && self.incomplete_samples < MAX_INCOMPLETE_SAMPLES {
            self.incomplete_samples += 1;
            return None;
        }
        self.pending.take()
    }
}

fn read(path: &Path) -> Option<Snapshot> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX_BYTES {
        return None;
    }
    let snapshot: Snapshot = serde_json::from_slice(&bytes).ok()?;
    (snapshot.version == VERSION).then_some(snapshot)
}

impl Tiler {
    pub(crate) fn save_restart(
        &self,
        screens: &[Screen],
        desks: DeskView,
        current: &str,
    ) -> Result<(), String> {
        let Some(path) = self
            .restart
            .path
            .as_ref()
            .filter(|_| self.restart.pending.is_none())
        else {
            return Ok(());
        };
        let engine = &self.engine;
        let stale = self.desktop.stale();
        let Some(config) = &engine.config else {
            return Ok(());
        };
        let mut windows = BTreeMap::new();
        for id in desks
            .members
            .keys()
            .chain(engine.windows.keys())
            .copied()
            .collect::<BTreeSet<_>>()
        {
            if stale.contains(&id) {
                continue;
            }
            let Ok(identity) = self.desktop.isolation_identity(id) else {
                continue;
            };
            let float_override = engine.float_overrides.get(&id).and_then(|value| {
                let app = engine.apps.get(&id)?;
                Some((config.floats_app(app.app()), *value))
            });
            windows.insert(
                id,
                Window {
                    identity,
                    workspace: desks.members.get(&id).cloned(),
                    float_override,
                    zone_float: engine.zone_floats.contains_key(&id),
                    pre_zone_size: engine
                        .windows
                        .get(&id)
                        .and_then(|tracked| tracked.tree.as_deref())
                        .and_then(|tree| engine.zone_assignments.get(tree))
                        .is_some_and(|assignments| assignments.contains_key(&id))
                        .then(|| {
                            engine
                                .floating_frames
                                .get(&id)
                                .or_else(|| engine.originals.get(&id))
                                .map(|frame| (frame.width, frame.height))
                        })
                        .flatten(),
                },
            );
        }
        for (index, missing) in (0..).zip(&self.restart.missing) {
            if !windows
                .values()
                .any(|window| window.identity == missing.identity)
            {
                windows.insert(WindowId::MAX - index, missing.clone());
            }
        }
        let snapshot = Snapshot {
            version: VERSION,
            windows,
            trees: engine.trees.clone(),
            layouts: engine
                .trees
                .keys()
                .map(|key| {
                    let mode = engine
                        .tree_layouts
                        .get(key)
                        .copied()
                        .unwrap_or_else(|| engine.layout_for(screens, config, key));
                    (key.clone(), mode)
                })
                .collect(),
            fullscreen: engine.fullscreen.clone(),
            focus: engine.tree_focus.clone(),
            zone_assignments: engine.zone_assignments.clone(),
            workspace_modes: engine.workspace_modes.clone(),
            scrolling_amounts: engine.strips.peeks.clone(),
            main_areas: engine.main_areas.clone(),
            main_shapes: engine
                .main_shapes
                .iter()
                .filter(|(key, _)| {
                    engine
                        .trees
                        .get(*key)
                        .is_some_and(|tree| tree.mode == Mode::MainAndStack)
                })
                .map(|(key, shape)| (key.clone(), shape.clone()))
                .collect(),
            selected: desks.selected,
            current: current.into(),
        };
        let bytes = serde_json::to_vec(&snapshot).map_err(|error| error.to_string())?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err("The saved tiling layout is too large.".into());
        }
        crate::runtime::config::write_atomic(path, &bytes).map_err(|error| error.to_string())
    }

    pub(super) fn restore_restart(
        &mut self,
        screens: &[Screen],
        windows: &[Observed],
        config: &TilingConfig,
    ) -> bool {
        if self.restart.pending.is_none() {
            self.restore_missing(windows, config);
            return true;
        }
        if screens.is_empty() {
            return false;
        }
        let Some(snapshot) = self
            .restart
            .take_when_ready(self.desktop.fresh_isolation_snapshot())
        else {
            return false;
        };
        let mut live = BTreeMap::new();
        let stale = self.desktop.stale();
        for window in windows {
            if !stale.contains(&window.id)
                && let Ok(identity) = self.desktop.isolation_identity(window.id)
            {
                live.entry(identity)
                    .and_modify(|id| *id = None)
                    .or_insert(Some(window));
            }
        }
        self.restart.missing = snapshot
            .windows
            .values()
            .filter(|saved| {
                !live.contains_key(&saved.identity)
                    && self.desktop.isolation_window_open(&saved.identity)
            })
            .cloned()
            .collect();
        snapshot.apply(&mut self.engine, screens, config, live);
        if let Some(path) = &self.restart.path {
            let _ = std::fs::remove_file(path);
        }
        true
    }

    fn restore_missing(&mut self, windows: &[Observed], config: &TilingConfig) {
        if self.restart.missing.is_empty() {
            return;
        }
        let stale = self.desktop.stale();
        for window in windows {
            if stale.contains(&window.id)
                || self.engine.desks.members.contains_key(&window.id)
                || self.engine.is_overlay(window, config)
                || self.engine.is_excluded(window, config)
            {
                continue;
            }
            if let Ok(identity) = self.desktop.isolation_identity(window.id)
                && let Some(index) = self
                    .restart
                    .missing
                    .iter()
                    .position(|saved| saved.identity == identity)
            {
                let saved = self.restart.missing.swap_remove(index);
                saved.restore(&mut self.engine, window, config);
            }
        }
    }
}

impl Window {
    /// Puts a window back on its Workspace, floating or tiled as it was.
    fn restore(&self, engine: &mut Engine, window: &Observed, config: &TilingConfig) {
        if let Some(desk) = self
            .workspace
            .as_ref()
            .filter(|desk| engine.desks.is_desk(desk))
        {
            engine.reassigned.insert(window.id, desk.clone());
            engine.restored.insert(window.id);
            engine.desks.members.insert(window.id, desk.clone());
        }
        if let Some((rule, value)) = self.float_override
            && rule == config.floats_app(window.app())
        {
            engine.float_overrides.insert(window.id, value);
            if value && self.zone_float {
                engine.zone_floats.insert(window.id, None);
            }
        }
    }
}

impl Snapshot {
    fn rename(&mut self, old: &str, new: &str) {
        rename_key(&mut self.trees, old, new);
        rename_key(&mut self.layouts, old, new);
        rename_key(&mut self.fullscreen, old, new);
        rename_key(&mut self.focus, old, new);
        rename_key(&mut self.zone_assignments, old, new);
        rename_key(&mut self.workspace_modes, old, new);
        rename_key(&mut self.scrolling_amounts, old, new);
        rename_key(&mut self.main_areas, old, new);
        rename_key(&mut self.main_shapes, old, new);
        rename_values(self.selected.values_mut(), old, new);
        rename_values([&mut self.current], old, new);
        rename_values(
            self.windows
                .values_mut()
                .filter_map(|window| window.workspace.as_mut()),
            old,
            new,
        );
    }

    fn apply(
        self,
        engine: &mut Engine,
        screens: &[Screen],
        config: &TilingConfig,
        live: BTreeMap<Identity, Option<&Observed>>,
    ) {
        let mut counts = BTreeMap::new();
        for window in self.windows.values() {
            *counts.entry(&window.identity).or_insert(0usize) += 1;
        }
        let mut tiles = BTreeMap::new();
        for (old, saved) in &self.windows {
            if counts[&saved.identity] != 1 {
                continue;
            }
            let Some(Some(window)) = live.get(&saved.identity) else {
                continue;
            };
            if engine.is_overlay(window, config) || engine.is_excluded(window, config) {
                continue;
            }
            saved.restore(engine, window, config);
            if !engine.is_floating(window, config) {
                if let Some((width, height)) = saved
                    .pre_zone_size
                    .filter(|(width, height)| *width > 0 && *height > 0)
                {
                    engine.floating_frames.insert(
                        window.id,
                        super::Rect {
                            width,
                            height,
                            ..window.frame
                        },
                    );
                }
                tiles.insert(*old, *window);
            }
        }
        engine.config = Some(config.clone());
        engine.main_areas = self.main_areas.clone();
        engine.workspace_modes = self
            .workspace_modes
            .into_iter()
            .filter(|(key, _)| {
                engine.desks.is_desk(key)
                    || screens
                        .iter()
                        .any(|screen| screen.id == *key && !engine.desks.selected.contains_key(key))
            })
            .collect();
        engine.strips.peeks = self.scrolling_amounts;
        engine.release_zone_floats_left_behind(screens, config);
        let mut main_shapes = self.main_shapes;
        for (key, mut tree) in self.trees {
            let desk = engine.desks.is_desk(&key);
            if !desk
                && (!screens.iter().any(|screen| screen.id == key)
                    || engine.desks.selected.contains_key(&key))
            {
                continue;
            }
            let mut renumbered = BTreeMap::new();
            remap(&mut tree, &mut |old| {
                let window = *tiles.get(&old)?;
                let member = engine.desks.members.get(&window.id);
                if member.map(String::as_str) != desk.then_some(key.as_str()) {
                    return None;
                }
                tiles.remove(&old);
                let mut tracked = Tracked::new(window.frame);
                tracked.tree = Some(key.as_str().into());
                tracked.member = member.map(|desk| desk.as_str().into());
                engine.windows.insert(window.id, tracked);
                if self.focus.get(&key) == Some(&old) {
                    engine.tree_focus.insert(key.clone(), window.id);
                }
                if let Some(zone) = self
                    .zone_assignments
                    .get(&key)
                    .and_then(|ids| ids.get(&old))
                {
                    engine
                        .zone_assignments
                        .entry(key.clone())
                        .or_default()
                        .insert(window.id, zone.clone());
                }
                if self.fullscreen.get(&key) == Some(&old) {
                    engine.fullscreen.insert(key.clone(), window.id);
                }
                renumbered.insert(old, window.id);
                Some(window.id)
            });
            if !tree.children.is_empty() {
                if let Some(mut shape) = main_shapes.remove(&key) {
                    shape.renumber(&renumbered);
                    engine.main_shapes.insert(key.clone(), shape);
                }
                if let Some(mode) = self.layouts.get(&key) {
                    engine.tree_layouts.insert(key.clone(), *mode);
                }
                engine.trees.insert(key, tree);
            }
        }
    }
}

fn remap(tree: &mut Container, resolve: &mut impl FnMut(WindowId) -> Option<WindowId>) {
    tree.children.retain_mut(|child| {
        if !(1e-12..=1e12).contains(&child.weight) {
            return false;
        }
        match &mut child.node {
            Node::Window(id) => {
                if let Some(new) = resolve(*id) {
                    *id = new;
                    true
                } else {
                    false
                }
            }
            Node::Container(inner) => {
                remap(inner, resolve);
                !inner.children.is_empty()
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tiling::{
        Command, Desktop, Move, Rect,
        isolation::IdentityError,
        tree::{Child, Orientation},
    };

    #[test]
    fn a_stable_layout_file_loads_and_saves_with_the_same_fields() {
        let stable = include_str!("../../tests/fixtures/stable-v0.44.1/tiling-layout.json");
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("tiling-layout.json");
        std::fs::write(&path, stable).unwrap();
        let snapshot = read(&path).unwrap();
        assert_eq!(snapshot.windows.len(), 2);
        assert_eq!(snapshot.current, "Code");
        assert_eq!(serde_json::to_string(&snapshot).unwrap(), stable.trim_end());
    }

    #[test]
    fn renaming_a_workspace_before_its_layout_is_restored_renames_it_in_the_saved_layout() {
        let stable = include_str!("../../tests/fixtures/stable-v0.44.1/tiling-layout.json");
        let mut snapshot: Snapshot = serde_json::from_str(stable).unwrap();
        snapshot.scrolling_amounts.insert(
            "Code".into(),
            Peek {
                left: 0.1,
                right: 0.1,
            },
        );
        snapshot.main_areas.insert(
            "Code".into(),
            crate::tiling::main_stack::MainArea {
                count: 2,
                size: Some(70.0),
            },
        );
        let saved = serde_json::to_string(&snapshot).unwrap();
        let mut tiler = Tiler::new(Box::new(Session(Vec::new())));
        tiler.restart.pending = Some(snapshot);

        tiler.rename_desk("Code", "Review");

        let parsed = |text: &str| serde_json::from_str::<serde_json::Value>(text).unwrap();
        let renamed = serde_json::to_string(tiler.restart.pending.as_ref().unwrap()).unwrap();
        assert_eq!(
            parsed(&renamed),
            parsed(&saved.replace("\"Code\"", "\"Review\""))
        );
    }

    struct Session(Vec<(WindowId, u32, u64)>);

    impl Desktop for Session {
        fn windows(&mut self) -> Result<Vec<Observed>, String> {
            Ok(self
                .0
                .iter()
                .map(|(id, _, _)| Observed {
                    app_ids: Vec::new(),
                    id: *id,
                    bundle_id: Some("app".into()),
                    app_name: "Editor".into(),
                    traits: Default::default(),
                    frame: Rect {
                        x: 20,
                        y: 20,
                        width: 40,
                        height: 40,
                    },
                })
                .collect())
        }

        fn isolation_identity(&self, id: WindowId) -> Result<Identity, IdentityError> {
            let (_, number, started) = self.0.iter().find(|(local, _, _)| *local == id).unwrap();
            Ok(Identity {
                pid: 8,
                started: (*started, 0),
                bundle_id: "app".into(),
                identifier: String::new(),
                number: *number,
            })
        }

        fn apply(&mut self, _: &[Move]) {}
    }

    struct Claiming {
        session: Session,
        claimed: std::sync::Arc<std::sync::Mutex<Vec<u32>>>,
    }

    impl Desktop for Claiming {
        fn windows(&mut self) -> Result<Vec<Observed>, String> {
            self.session.windows()
        }

        fn isolation_identity(&self, id: WindowId) -> Result<Identity, IdentityError> {
            self.session.isolation_identity(id)
        }

        fn resolve_isolation(
            &mut self,
            identity: &Identity,
        ) -> Result<Option<(WindowId, Rect)>, IdentityError> {
            self.claimed.lock().unwrap().push(identity.number);
            Ok(None)
        }

        fn isolation_window_open(&mut self, _: &Identity) -> bool {
            true
        }

        fn apply(&mut self, _: &[Move]) {}
    }

    #[test]
    fn a_window_minimised_before_a_restart_stays_yours_and_keeps_its_workspace() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("layout.json");
        let desks = DeskView {
            displays: [("A".into(), "screen".into()), ("B".into(), "screen".into())].into(),
            selected: [("screen".into(), "A".into())].into(),
            ..Default::default()
        };
        let screens = display();
        let config = TilingConfig::default();
        let tick = Command::Tick { active: true };
        let mut old = Tiler::new(Box::new(Session(vec![(1, 10, 100), (2, 20, 100)])));
        old.restart = Restart::open(path.clone());
        let mut before = desks.clone();
        before.members = [(1, "B".into()), (2, "B".into())].into();
        old.set_desks(before.clone());
        old.run(tick, &screens, &config).unwrap();
        old.save_restart(&screens, before, "A").unwrap();

        let claimed = std::sync::Arc::default();
        let mut new = Tiler::new(Box::new(Claiming {
            session: Session(vec![(1, 10, 100)]),
            claimed: std::sync::Arc::clone(&claimed),
        }));
        new.restart = Restart::open(path);
        new.set_desks(desks);
        new.run(tick, &screens, &config).unwrap();

        assert!(claimed.lock().unwrap().is_empty());
        let missing: Vec<u32> = new
            .restart
            .missing
            .iter()
            .map(|saved| saved.identity.number)
            .collect();
        assert_eq!(missing, [20]);
    }

    fn tile(id: WindowId, weight: f64) -> Child {
        Child {
            node: Node::Window(id),
            weight,
        }
    }

    fn display() -> [Screen; 1] {
        [Screen {
            id: "screen".into(),
            name: "Display".into(),
            primary: true,
            built_in: true,
            app_kit_screen_index: None,
            former_name: None,
            dpi: None,
            bounds: None,
            work_area: Rect {
                x: 0,
                y: 0,
                width: 1000,
                height: 900,
            },
        }]
    }

    #[test]
    fn restart_remaps_layouts_but_skips_reused_and_ambiguous_window_identities() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("layout.json");
        let config = TilingConfig::default();
        let screens = display();
        let desks = DeskView {
            displays: [("A".into(), "screen".into()), ("B".into(), "screen".into())].into(),
            selected: [("screen".into(), "A".into())].into(),
            ..Default::default()
        };
        let mut old = Tiler::new(Box::new(Session(vec![
            (1, 10, 100),
            (2, 20, 100),
            (3, 30, 100),
            (4, 40, 100),
            (5, 50, 100),
        ])));
        old.restart = Restart::open(path.clone());
        let mut before = desks.clone();
        before.members = (1..=5).map(|id| (id, "B".to_owned())).collect();
        old.set_desks(before.clone());
        old.run(Command::Tick { active: true }, &screens, &config)
            .unwrap();
        let group = Container {
            mode: Mode::Accordion,
            orientation: Some(Orientation::Horizontal),
            children: vec![tile(4, 2.), tile(3, 1.)],
        };
        old.engine.trees.insert(
            "B".into(),
            Container {
                orientation: Some(Orientation::Vertical),
                mode: Mode::Accordion,
                children: vec![
                    tile(2, 3.),
                    Child {
                        node: Node::Container(group.clone()),
                        weight: 2.,
                    },
                    tile(1, 1.),
                    tile(5, 1.),
                ],
            },
        );
        old.engine.fullscreen.insert("B".into(), 2);
        old.engine.tree_focus.insert("B".into(), 3);
        old.save_restart(&screens, before, "A").unwrap();
        let mut new = Tiler::new(Box::new(Session(vec![
            (1, 30, 100),
            (2, 40, 100),
            (3, 20, 100),
            (4, 10, 101),
            (5, 50, 100),
            (6, 50, 100),
        ])));
        new.restart = Restart::open(path);
        new.set_desks(desks);
        new.run(Command::Tick { active: true }, &screens, &config)
            .unwrap();
        for id in 4..=6 {
            assert_eq!(new.engine.desks.members[&id], "A");
        }
        for id in 1..=3 {
            assert_eq!(new.engine.desks.members[&id], "B");
        }
        let restored = &new.engine.trees["B"];
        assert_eq!(restored.orientation, Some(Orientation::Vertical));
        assert_eq!(restored.mode, Mode::Accordion);
        assert_eq!(new.engine.fullscreen["B"], 3);
        assert_eq!(new.engine.tree_focus["B"], 1);
        assert_eq!(
            restored.children,
            vec![
                tile(3, 3.),
                Child {
                    node: Node::Container(Container {
                        children: vec![tile(2, 2.), tile(1, 1.)],
                        ..group
                    }),
                    weight: 2.
                }
            ]
        );
    }

    #[test]
    fn restores_a_workspace_mode_even_without_any_matching_windows() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("layout.json");
        let desks = DeskView {
            displays: [("Docs".into(), "screen".into())].into(),
            selected: [("screen".into(), "Docs".into())].into(),
            ..Default::default()
        };
        let screens = display();
        let config = TilingConfig::default();
        let tick = Command::Tick { active: true };
        let mut old = Tiler::new(Box::new(Session(vec![])));
        old.restart = Restart::open(path.clone());
        old.engine.desks = desks.clone();
        old.run(tick, &screens, &config).unwrap();
        old.engine.set_mode("Docs", Mode::Zones);
        old.save_restart(&screens, desks.clone(), "Docs").unwrap();

        let mut new = Tiler::new(Box::new(Session(vec![(1, 10, 100)])));
        new.restart = Restart::open(path);
        new.engine.desks = desks;
        new.run(tick, &screens, &config).unwrap();
        assert_eq!(new.engine.trees["Docs"].mode, Mode::Zones);
        assert_eq!(new.engine.zone_assignments["Docs"][&1], "halves-1");
    }

    #[test]
    fn restores_a_window_floated_out_of_a_zone_into_tiles_when_its_workspace_no_longer_uses_zones()
    {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("layout.json");
        let desks = DeskView {
            displays: [("Docs".into(), "screen".into())].into(),
            selected: [("screen".into(), "Docs".into())].into(),
            members: [(1, "Docs".into())].into(),
            ..Default::default()
        };
        let screens = display();
        let config = TilingConfig::default();
        let tick = Command::Tick { active: true };
        let mut old = Tiler::new(Box::new(Session(vec![(1, 10, 100)])));
        old.restart = Restart::open(path.clone());
        old.engine.desks = desks.clone();
        old.run(tick, &screens, &config).unwrap();
        old.engine.float_overrides.insert(1, true);
        old.engine.zone_floats.insert(1, None);
        old.engine
            .workspace_modes
            .insert("Docs".into(), Mode::Tiles);
        old.save_restart(&screens, desks.clone(), "Docs").unwrap();

        let mut new = Tiler::new(Box::new(Session(vec![(1, 10, 100)])));
        new.restart = Restart::open(path);
        new.engine.desks = desks;
        new.run(tick, &screens, &config).unwrap();
        assert!(new.engine.zone_floats.is_empty());
        assert!(!new.engine.float_overrides.contains_key(&1));
        assert!(new.engine.trees["Docs"].holds(1));
    }

    #[test]
    fn restores_a_zone_float_without_an_origin_while_its_workspace_still_uses_zones() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("layout.json");
        let desks = DeskView {
            displays: [("Docs".into(), "screen".into())].into(),
            selected: [("screen".into(), "Docs".into())].into(),
            members: [(1, "Docs".into())].into(),
            ..Default::default()
        };
        let screens = display();
        let config = TilingConfig::default();
        let tick = Command::Tick { active: true };
        let mut old = Tiler::new(Box::new(Session(vec![(1, 10, 100)])));
        old.restart = Restart::open(path.clone());
        old.engine.desks = desks.clone();
        old.run(tick, &screens, &config).unwrap();
        old.engine.float_overrides.insert(1, true);
        old.engine.zone_floats.insert(1, Some("Docs".into()));
        old.engine
            .workspace_modes
            .insert("Docs".into(), Mode::Zones);
        old.save_restart(&screens, desks.clone(), "Docs").unwrap();

        let mut new = Tiler::new(Box::new(Session(vec![(1, 10, 100)])));
        new.restart = Restart::open(path);
        new.engine.desks = desks;
        new.run(tick, &screens, &config).unwrap();
        assert_eq!(new.engine.zone_floats.get(&1), Some(&None));
        assert_eq!(new.engine.float_overrides.get(&1), Some(&true));

        new.engine.set_mode("Docs", Mode::Tiles);
        assert!(new.engine.zone_floats.is_empty());
        assert!(!new.engine.float_overrides.contains_key(&1));
    }

    #[test]
    fn restore_waits_for_fresh_samples_but_does_not_block_tiling_indefinitely() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("layout.json");
        let desks = DeskView::default();
        let mut old = Tiler::new(Box::new(Session(vec![(1, 10, 100)])));
        old.restart = Restart::open(path.clone());
        old.run(
            Command::Tick { active: true },
            &display(),
            &TilingConfig::default(),
        )
        .unwrap();
        old.save_restart(&display(), desks, "").unwrap();

        let mut restart = Restart::open(path.clone());
        assert!(restart.take_when_ready(false).is_none());
        assert!(restart.take_when_ready(true).is_some());

        let mut restart = Restart::open(path);
        for _ in 0..MAX_INCOMPLETE_SAMPLES {
            assert!(restart.take_when_ready(false).is_none());
        }
        assert!(restart.take_when_ready(false).is_some());
        assert!(restart.pending.is_none());
    }

    #[test]
    fn current_layout_and_float_rules_win_over_outdated_settings() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("layout.json");
        let screens = display();
        let desktop = || Box::new(Session(vec![(1, 10, 100), (2, 20, 100)]));
        let tick = Command::Tick { active: true };
        let mut old = Tiler::new(desktop());
        old.restart = Restart::open(path.clone());
        old.engine.float_overrides.insert(1, true);
        old.run(tick, &screens, &TilingConfig::default()).unwrap();
        old.save_restart(&screens, DeskView::default(), "").unwrap();

        let config = TilingConfig::from_namespace(Some(&serde_json::json!({
            "layout": "accordion",
            "float": [{"bundleId": "app"}]
        })))
        .unwrap();
        let mut new = Tiler::new(desktop());
        new.restart = Restart::open(path.clone());
        new.run(tick, &screens, &config).unwrap();
        assert!(new.engine.float_overrides.is_empty());
        assert!(new.engine.trees.is_empty());

        old.save_restart(&screens, DeskView::default(), "").unwrap();
        let mut new = Tiler::new(desktop());
        new.restart = Restart::open(path);
        new.run(
            tick,
            &screens,
            &TilingConfig {
                float: Vec::new(),
                ..config
            },
        )
        .unwrap();
        assert!(new.engine.float_overrides[&1]);
        assert_eq!(new.engine.trees["screen"].mode, Mode::Accordion);
        assert_eq!(new.engine.trees["screen"].windows(), vec![2]);
    }

    #[test]
    fn invalid_weights_and_duplicate_tree_entries_are_pruned() {
        let mut tree = Container {
            children: vec![
                tile(1, 0.),
                tile(2, f64::INFINITY),
                tile(3, 2.),
                tile(3, 3.),
            ],
            ..Default::default()
        };
        let mut ids = BTreeMap::from([(1, 11), (2, 12), (3, 13)]);
        remap(&mut tree, &mut |id| ids.remove(&id));
        assert_eq!(tree.children, vec![tile(13, 2.)]);
        assert_eq!(ids.len(), 2);
    }

    #[test]
    fn damaged_and_future_layout_files_allow_a_fresh_start() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("layout.json");
        for data in [b"{".as_slice(), br#"{"version":2,"windows":{},"trees":{},"layouts":{},"fullscreen":{},"focus":{},"selected":{},"current":""}"#] {
            std::fs::write(&path,data).unwrap();
            assert!(Restart::open(path.clone()).pending.is_none());
        }
    }

    #[test]
    fn the_main_window_stays_main_after_a_restart_without_a_stack_or_on_another_side() {
        let screens = [Screen {
            work_area: Rect {
                x: 0,
                y: 0,
                width: 3000,
                height: 1000,
            },
            ..display()[0].clone()
        }];
        let config = |side: &str| {
            TilingConfig::from_namespace(Some(&serde_json::json!({
                "layout": "main-and-stack", "mainAndStack": {"side": side}
            })))
            .unwrap()
        };
        let tick = Command::Tick { active: true };
        let all = [(1, 10, 100), (2, 20, 100), (3, 30, 100)];
        for (before, after, closed) in [
            ("centre", "centre", Some(3)),
            ("centre", "centre", Some(2)),
            ("centre", "left", None),
            ("left", "right", None),
            ("centre", "right", None),
            ("right", "top", Some(2)),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("layout.json");
            let mut old = Tiler::new(Box::new(Session(all.to_vec())));
            old.restart = Restart::open(path.clone());
            old.run(tick, &screens, &config(before)).unwrap();
            assert_eq!(old.engine.main_shapes["screen"].main, [1]);
            old.save_restart(&screens, DeskView::default(), "").unwrap();

            let left = all
                .iter()
                .filter(|(id, _, _)| Some(*id) != closed)
                .map(|(id, number, started)| (id + 10, *number, *started))
                .collect();
            let mut new = Tiler::new(Box::new(Session(left)));
            new.restart = Restart::open(path);
            new.run(tick, &screens, &config(after)).unwrap();
            assert_eq!(
                new.engine.main_shapes["screen"].main,
                [11],
                "{before} to {after} without {closed:?}"
            );
        }
    }
}
