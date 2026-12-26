//! The menu bar icon's menu, which is the tray menu on Windows and Linux. It
//! says whether Nimble is managing windows and offers the everyday commands
//! that `nimble` runs, so they are a click away when a key is forgotten.
//!
//! [`Model`] is what the menu shows, read from the same state `nimble status`
//! prints. The menu is built again only when the model changes, so focus moves
//! and other frequent changes never touch it.

use std::sync::Mutex;
use std::time::Duration;

use serde_json::Value;
use tauri::menu::{
    CheckMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu, SubmenuBuilder,
};
use tauri::{AppHandle, Listener as _, Runtime};

pub const TRAY_ID: &str = "nimble";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayCommand {
    Open,
    ShowKeys,
    Enable,
    Pause,
    Resume,
    Workspace(String),
    Bench(String),
    BenchReapply,
    PointerFocus,
    Reload,
    Restore,
    Recover,
    Quit,
}

const WORKSPACE: &str = "workspace:";
const BENCH: &str = "bench:";

impl TrayCommand {
    pub fn id(&self) -> String {
        match self {
            Self::Open => "open".into(),
            Self::ShowKeys => "show-keys".into(),
            Self::Enable => "enable".into(),
            Self::Pause => "pause".into(),
            Self::Resume => "resume".into(),
            Self::Workspace(name) => format!("{WORKSPACE}{name}"),
            Self::Bench(name) => format!("{BENCH}{name}"),
            Self::BenchReapply => "bench-reapply".into(),
            Self::PointerFocus => "toggle-pointer-focus".into(),
            Self::Reload => "reload".into(),
            Self::Restore => "restore".into(),
            Self::Recover => "bring-all-back".into(),
            Self::Quit => "quit".into(),
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        if let Some(name) = id.strip_prefix(WORKSPACE) {
            return Some(Self::Workspace(name.into()));
        }
        if let Some(name) = id.strip_prefix(BENCH) {
            return Some(Self::Bench(name.into()));
        }
        Some(match id {
            "open" => Self::Open,
            "show-keys" => Self::ShowKeys,
            "enable" => Self::Enable,
            "pause" => Self::Pause,
            "resume" => Self::Resume,
            "bench-reapply" => Self::BenchReapply,
            "toggle-pointer-focus" => Self::PointerFocus,
            "reload" => Self::Reload,
            "restore" => Self::Restore,
            "bring-all-back" => Self::Recover,
            "quit" => Self::Quit,
            _ => return None,
        })
    }

    /// The `nimble` command and its target, for the commands the manager runs.
    pub fn cli(&self) -> Option<(&'static str, Option<&str>)> {
        Some(match self {
            Self::ShowKeys => ("show-keys", None),
            Self::Enable => ("enable", None),
            Self::Pause => ("pause", None),
            Self::Resume => ("resume", None),
            Self::Workspace(name) => ("workspace-switch", Some(name)),
            Self::Bench(name) => ("bench-switch", Some(name)),
            Self::BenchReapply => ("bench-reapply", None),
            Self::PointerFocus => ("toggle-pointer-focus", None),
            Self::Reload => ("reload", None),
            Self::Restore => ("restore", None),
            Self::Open | Self::Recover | Self::Quit => return None,
        })
    }

    /// The title of the message that explains a failure.
    pub fn title(&self) -> &'static str {
        match self {
            Self::ShowKeys => "Show your keys",
            Self::Enable => "Turn on window management",
            Self::Pause => "Pause window management",
            Self::Resume => "Resume window management",
            Self::Workspace(_) => "Switch Workspace",
            Self::Bench(_) | Self::BenchReapply => "Switch Bench",
            Self::PointerFocus => "Focus follows the pointer",
            Self::Reload => "Reload configuration",
            Self::Restore => "Put windows back",
            Self::Recover => "Bring all windows back",
            Self::Open | Self::Quit => "Nimble",
        }
    }
}

/// Whether management is on, off or waiting, which decides the first item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Management {
    Unavailable,
    Off,
    Blocked,
    Paused,
    On,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Model {
    pub status: String,
    pub management: Management,
    pub workspaces: Vec<(String, bool)>,
    pub benches: Vec<String>,
    pub pointer_focus: Option<bool>,
}

impl Model {
    pub fn unavailable() -> Self {
        Self {
            status: "Window management isn’t available here".into(),
            management: Management::Unavailable,
            workspaces: Vec::new(),
            benches: Vec::new(),
            pointer_focus: None,
        }
    }

    /// Reads the model from a `nimble status` snapshot.
    pub fn read(snapshot: &Value, pointer_focus: Option<bool>, benches: Vec<String>) -> Self {
        let (status, management) = status(snapshot);
        let workspaces = if management == Management::Unavailable {
            Vec::new()
        } else {
            snapshot["workspaces"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|workspace| {
                    let name = workspace["name"].as_str()?;
                    Some((
                        name.to_owned(),
                        workspace["focused"].as_bool() == Some(true),
                    ))
                })
                .collect()
        };
        Self {
            status,
            management,
            workspaces,
            benches,
            pointer_focus,
        }
    }
}

fn status(snapshot: &Value) -> (String, Management) {
    if snapshot["capabilities"]["management"].as_bool() != Some(true) {
        let model = Model::unavailable();
        return (model.status, model.management);
    }
    let blocked = |status: String| (status, Management::Blocked);
    match snapshot["ownership"].as_str() {
        Some("manager") if snapshot["paused"].as_bool() == Some(true) => {
            ("Paused".into(), Management::Paused)
        }
        Some("manager") => {
            let layout = match snapshot["tiledWindows"].as_u64() {
                Some(1) => "1 window tiled".to_owned(),
                Some(count) => format!("{count} windows tiled"),
                None => String::new(),
            };
            let status = if layout.is_empty() {
                "Managing windows".to_owned()
            } else {
                format!("Managing windows · {layout}")
            };
            (status, Management::On)
        }
        Some("workspaceRecipe") => ("A Bench is arranging windows".into(), Management::On),
        Some("permissionRequired") => blocked(
            match snapshot["access"].as_str() {
                Some("gnomeExtension") => "Off · needs the GNOME extension",
                Some("compositor") => "Off · waiting for the compositor",
                _ => "Off · needs Accessibility permission",
            }
            .into(),
        ),
        Some("conflict") => blocked(
            match snapshot["conflict"]
                .as_str()
                .filter(|name| !name.starts_with("Cannot "))
            {
                Some(name) => format!("Off · {name} is running"),
                None => "Off · another window manager is running".into(),
            },
        ),
        _ => ("Window management is off".into(), Management::Off),
    }
}

fn item<R: Runtime>(
    app: &AppHandle<R>,
    command: TrayCommand,
    text: &str,
    enabled: bool,
) -> tauri::Result<MenuItem<R>> {
    MenuItem::with_id(app, command.id(), text, enabled, None::<&str>)
}

fn separator<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<PredefinedMenuItem<R>> {
    PredefinedMenuItem::separator(app)
}

fn literal(name: &str) -> String {
    name.replace('&', "&&")
}

impl Management {
    fn switches_workspaces(self) -> bool {
        self == Self::On
    }

    fn reloads(self) -> bool {
        self == Self::On
    }
}

pub fn build<R: Runtime>(app: &AppHandle<R>, model: &Model) -> tauri::Result<Menu<R>> {
    let managing = matches!(model.management, Management::On | Management::Paused);
    let mut items: Vec<Box<dyn IsMenuItem<R>>> = vec![Box::new(MenuItem::with_id(
        app,
        "status",
        literal(&model.status),
        false,
        None::<&str>,
    )?)];
    match model.management {
        Management::On => items.push(Box::new(item(
            app,
            TrayCommand::Pause,
            "Pause window management",
            true,
        )?)),
        Management::Paused => items.push(Box::new(item(
            app,
            TrayCommand::Resume,
            "Resume window management",
            true,
        )?)),
        Management::Off => items.push(Box::new(item(
            app,
            TrayCommand::Enable,
            "Turn on window management",
            true,
        )?)),
        Management::Blocked | Management::Unavailable => {}
    }
    items.push(Box::new(separator(app)?));

    if !model.workspaces.is_empty() {
        let mut workspaces =
            SubmenuBuilder::new(app, "Workspaces").enabled(model.management.switches_workspaces());
        for (name, focused) in &model.workspaces {
            workspaces = workspaces.item(&CheckMenuItem::with_id(
                app,
                TrayCommand::Workspace(name.clone()).id(),
                literal(name),
                true,
                *focused,
                None::<&str>,
            )?);
        }
        items.push(Box::new(workspaces.build()?));
    }
    if !model.benches.is_empty() {
        let mut benches = SubmenuBuilder::new(app, "Benches");
        for name in &model.benches {
            benches = benches.item(&item(
                app,
                TrayCommand::Bench(name.clone()),
                &literal(name),
                true,
            )?);
        }
        benches = benches.separator().item(&item(
            app,
            TrayCommand::BenchReapply,
            "Arrange this Bench again",
            true,
        )?);
        items.push(Box::new(benches.build()?));
    }
    if let Some(on) = model.pointer_focus {
        items.push(Box::new(CheckMenuItem::with_id(
            app,
            TrayCommand::PointerFocus.id(),
            "Focus follows the pointer",
            managing,
            on,
            None::<&str>,
        )?));
    }
    if items.len() > 3 {
        items.push(Box::new(separator(app)?));
    }

    items.push(Box::new(item(app, TrayCommand::Open, "Open Nimble", true)?));
    items.push(Box::new(item(
        app,
        TrayCommand::ShowKeys,
        "Show your keys",
        model.management != Management::Unavailable,
    )?));
    items.push(Box::new(separator(app)?));

    let available = model.management != Management::Unavailable;
    let troubleshoot = Submenu::with_items(
        app,
        "Troubleshoot",
        true,
        &[
            &item(
                app,
                TrayCommand::Recover,
                "Bring all windows back",
                available,
            )?,
            &item(
                app,
                TrayCommand::Restore,
                "Put windows back and stop managing",
                available,
            )?,
            &item(
                app,
                TrayCommand::Reload,
                "Reload configuration",
                model.management.reloads(),
            )?,
        ],
    )?;
    items.push(Box::new(troubleshoot));
    items.push(Box::new(separator(app)?));
    items.push(Box::new(item(app, TrayCommand::Quit, "Quit Nimble", true)?));

    let refs: Vec<&dyn IsMenuItem<R>> = items.iter().map(|item| item.as_ref()).collect();
    Menu::with_items(app, &refs)
}

/// The model the menu shows now, so a change that leaves it alone does not
/// build the menu again.
static SHOWN: Mutex<Option<Model>> = Mutex::new(None);
static BENCHES: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn current() -> Model {
    let benches = BENCHES.lock().unwrap_or_else(|e| e.into_inner()).clone();
    match crate::manager::menu_state() {
        Some(state) => Model::read(&state.snapshot, state.pointer_focus, benches),
        None if crate::tiling::system_support().management => Model {
            status: "Starting…".into(),
            management: Management::Unavailable,
            benches,
            ..Model::unavailable()
        },
        None => Model {
            benches,
            ..Model::unavailable()
        },
    }
}

/// Builds the menu again after a command, because choosing an item can change
/// its tick when nothing else has changed.
pub fn update_after_command<R: Runtime>(app: &AppHandle<R>) {
    *SHOWN.lock().unwrap_or_else(|e| e.into_inner()) = None;
    update(app);
}

/// Builds the menu again when what it shows has changed.
pub fn update<R: Runtime>(app: &AppHandle<R>) {
    let model = current();
    let mut shown = SHOWN.lock().unwrap_or_else(|e| e.into_inner());
    if shown.as_ref() == Some(&model) {
        return;
    }
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    match build(app, &model).and_then(|menu| tray.set_menu(Some(menu))) {
        Ok(()) => *shown = Some(model),
        Err(error) => eprintln!("Nimble could not update its menu bar icon's menu: {error}"),
    }
}

fn read_benches(app: &AppHandle) {
    let names = crate::workspace::bench_names(app).unwrap_or_default();
    *BENCHES.lock().unwrap_or_else(|e| e.into_inner()) = names;
}

/// Keeps the menu in step with Nimble's state and the saved Benches.
pub fn follow(app: &AppHandle) {
    read_benches(app);
    let handle = app.clone();
    app.listen_any(crate::runtime::CONFIG_CHANGED_EVENT, move |_| {
        read_benches(&handle);
        update(&handle);
    });
    let app = app.clone();
    std::thread::spawn(move || {
        let mut revision = 0;
        loop {
            update(&app);
            match crate::manager::wait_for_change(revision, Duration::from_secs(60)) {
                Some(next) => revision = next,
                // Window management starts on its own thread, shortly after
                // the icon, or never on a system without it.
                None if crate::tiling::system_support().management => {
                    std::thread::sleep(Duration::from_secs(1));
                }
                None => return,
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn snapshot(fields: Value) -> Value {
        let mut base = json!({
            "capabilities": {"management": true},
            "ownership": "manager",
            "paused": false,
            "tiledWindows": 3,
            "workspaces": [
                {"name": "Code", "focused": true},
                {"name": "Writing", "focused": false},
            ],
        });
        for (key, value) in fields.as_object().unwrap() {
            base[key] = value.clone();
        }
        base
    }

    #[test]
    fn every_command_reads_back_from_its_id() {
        for command in [
            TrayCommand::Open,
            TrayCommand::ShowKeys,
            TrayCommand::Enable,
            TrayCommand::Pause,
            TrayCommand::Resume,
            TrayCommand::Workspace("Deep: work".into()),
            TrayCommand::Bench("Writing".into()),
            TrayCommand::BenchReapply,
            TrayCommand::PointerFocus,
            TrayCommand::Reload,
            TrayCommand::Restore,
            TrayCommand::Recover,
            TrayCommand::Quit,
        ] {
            assert_eq!(TrayCommand::from_id(&command.id()), Some(command));
        }
        assert_eq!(TrayCommand::from_id("status"), None);
    }

    #[test]
    fn menu_commands_run_the_matching_cli_command() {
        assert_eq!(
            TrayCommand::Workspace("Writing".into()).cli(),
            Some(("workspace-switch", Some("Writing")))
        );
        assert_eq!(
            TrayCommand::Bench("Review".into()).cli(),
            Some(("bench-switch", Some("Review")))
        );
        assert_eq!(TrayCommand::Pause.cli(), Some(("pause", None)));
        assert_eq!(TrayCommand::Quit.cli(), None);
    }

    #[test]
    fn the_status_says_how_many_windows_are_tiled() {
        let model = Model::read(&snapshot(json!({})), Some(true), vec![]);
        assert_eq!(model.status, "Managing windows · 3 windows tiled");
        assert_eq!(model.management, Management::On);
        assert_eq!(
            model.workspaces,
            vec![("Code".into(), true), ("Writing".into(), false)]
        );
        let one = Model::read(&snapshot(json!({"tiledWindows": 1})), None, vec![]);
        assert_eq!(one.status, "Managing windows · 1 window tiled");
    }

    #[test]
    fn the_menu_offers_only_what_would_run() {
        assert!(Management::On.switches_workspaces() && Management::On.reloads());
        for refused in [
            Management::Paused,
            Management::Off,
            Management::Blocked,
            Management::Unavailable,
        ] {
            assert!(!refused.switches_workspaces() && !refused.reloads());
        }
    }

    #[test]
    fn a_name_keeps_its_ampersand() {
        assert_eq!(literal("R&D"), "R&&D");
        assert_eq!(literal("Writing"), "Writing");
    }

    #[test]
    fn a_paused_manager_offers_resume() {
        let model = Model::read(&snapshot(json!({"paused": true})), None, vec![]);
        assert_eq!(model.status, "Paused");
        assert_eq!(model.management, Management::Paused);
    }

    #[test]
    fn the_status_says_why_management_is_off() {
        let off = Model::read(&snapshot(json!({"ownership": "disabled"})), None, vec![]);
        assert_eq!(off.status, "Window management is off");
        assert_eq!(off.management, Management::Off);
        let permission = Model::read(
            &snapshot(json!({"ownership": "permissionRequired", "access": "accessibility"})),
            None,
            vec![],
        );
        assert_eq!(permission.status, "Off · needs Accessibility permission");
        assert_eq!(permission.management, Management::Blocked);
        let conflict = Model::read(
            &snapshot(json!({"ownership": "conflict", "conflict": "yabai"})),
            None,
            vec![],
        );
        assert_eq!(conflict.status, "Off · yabai is running");
    }

    #[test]
    fn without_management_there_are_no_workspaces() {
        let model = Model::read(
            &snapshot(json!({"capabilities": {"management": false}})),
            None,
            vec!["Writing".into()],
        );
        assert_eq!(model.management, Management::Unavailable);
        assert!(model.workspaces.is_empty());
        assert_eq!(model.benches, vec!["Writing".to_owned()]);
    }
}
