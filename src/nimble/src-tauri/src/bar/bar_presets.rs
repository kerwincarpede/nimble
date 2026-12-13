// Bar presets: everything one display's bar needs. `screens::plan` resolves a
// preset per display and shows it with the closest bar layout each platform
// draws today.
#![cfg_attr(not(test), allow(dead_code))]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::preset::Preset;

pub const FOLDER: &str = "presets";
pub const BAR_TYPE: &str = "bar";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Edge {
    #[default]
    Top,
    Bottom,
    Left,
    Right,
    Outer,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Length {
    #[default]
    Floating,
    Full,
    Islands,
    Fit,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Align {
    Start,
    #[default]
    Centre,
    End,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Finish {
    #[default]
    Plain,
    Segments,
    Curved,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Fallback {
    #[default]
    Left,
    Right,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Bar {
    pub edge: Edge,
    pub length: Length,
    pub thickness: u32,
    pub gap: u32,
    pub margin: u32,
    pub radius: u32,
    pub align: Align,
    pub finish: Finish,
    pub fallback: Fallback,
    pub main_display_readings: bool,
    pub start: Vec<String>,
    pub centre: Vec<String>,
    pub end: Vec<String>,
}

impl Default for Bar {
    fn default() -> Self {
        Self {
            edge: Edge::Top,
            length: Length::Floating,
            thickness: 36,
            gap: 8,
            margin: 8,
            radius: 12,
            align: Align::Centre,
            finish: Finish::Plain,
            fallback: Fallback::Left,
            main_display_readings: false,
            start: Vec::new(),
            centre: Vec::new(),
            end: Vec::new(),
        }
    }
}

impl Bar {
    /// Clamps sizes to the ranges the page offers.
    fn clamped(mut self) -> Self {
        self.thickness = self.thickness.clamp(26, 60);
        self.gap = self.gap.min(32);
        self.margin = self.margin.clamp(1, 24);
        self.radius = self.radius.min(30);
        self
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BarPreset {
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub based_on: Option<String>,
    pub bars: Vec<Bar>,
    pub overrides: BTreeMap<String, toml::Table>,
    pub style: Preset,
}

impl Default for BarPreset {
    fn default() -> Self {
        Self {
            kind: BAR_TYPE.into(),
            name: String::new(),
            based_on: None,
            bars: vec![Bar::default()],
            overrides: BTreeMap::new(),
            style: Preset::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: String,
    pub built_in: bool,
    pub preset: BarPreset,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub file: String,
    pub message: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Catalogue {
    pub presets: Vec<Entry>,
    pub problems: Vec<Problem>,
}

impl Catalogue {
    pub fn get(&self, id: &str) -> Option<&Entry> {
        self.presets.iter().find(|entry| entry.id == id)
    }
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|name| (*name).to_string()).collect()
}

const READINGS: &[&str] = &["cpu", "memory", "battery", "volume", "network", "aiUsage"];

fn bar(edge: Edge, length: Length, thickness: u32) -> Bar {
    Bar {
        edge,
        length,
        thickness,
        start: names(&["workspaces", "frontApp"]),
        end: names(&["battery", "volume", "clock"]),
        ..Bar::default()
    }
}

fn side(edge: Edge, length: Length) -> Bar {
    Bar {
        start: names(&["workspaces"]),
        centre: names(&["frontApp"]),
        end: names(&["cpu", "memory", "volume", "clock"]),
        fallback: Fallback::Left,
        ..bar(edge, length, 44)
    }
}

fn preset(name: &str, bars: Vec<Bar>) -> BarPreset {
    BarPreset {
        name: name.into(),
        bars,
        ..BarPreset::default()
    }
}

/// The twelve read-only presets that ship with Nimble, in page order.
pub fn built_ins() -> Vec<Entry> {
    let notch = Bar {
        start: names(&["frontApp", "aiUsage"]),
        centre: names(&["workspaces"]),
        ..bar(Edge::Top, Length::Islands, 36)
    };
    let islands = Bar {
        radius: 17,
        start: names(&["workspaces", "frontApp"]),
        centre: names(&["clock"]),
        end: names(&["cpu", "memory", "aiUsage", "volume"]),
        ..bar(Edge::Top, Length::Islands, 34)
    };
    let outer = Bar {
        main_display_readings: true,
        ..side(Edge::Outer, Length::Full)
    };
    let pill = Bar {
        radius: 16,
        align: Align::Centre,
        start: Vec::new(),
        centre: names(&["workspaces", "clock"]),
        end: Vec::new(),
        ..bar(Edge::Top, Length::Fit, 32)
    };
    let frame = Bar {
        finish: Finish::Curved,
        ..bar(Edge::Top, Length::Full, 36)
    };
    let status = Bar {
        start: names(&["frontApp"]),
        end: names(READINGS),
        ..bar(Edge::Top, Length::Full, 32)
    };
    let dock = Bar {
        radius: 14,
        start: Vec::new(),
        centre: names(&["workspaces", "focus"]),
        end: Vec::new(),
        ..bar(Edge::Bottom, Length::Fit, 52)
    };
    let mut right = side(Edge::Right, Length::Full);
    right.fallback = Fallback::Right;
    [
        ("notch", preset("Notch", vec![notch])),
        (
            "floating-bar",
            preset("Floating bar", vec![bar(Edge::Top, Length::Floating, 36)]),
        ),
        ("outer-rail", preset("Outer rail", vec![outer])),
        ("islands", preset("Islands", vec![islands])),
        (
            "left-rail",
            preset("Left rail", vec![side(Edge::Left, Length::Full)]),
        ),
        ("right-rail", preset("Right rail", vec![right])),
        (
            "strip",
            preset("Strip", vec![bar(Edge::Top, Length::Full, 28)]),
        ),
        (
            "bottom-bar",
            preset("Bottom bar", vec![bar(Edge::Bottom, Length::Floating, 40)]),
        ),
        ("centre-pill", preset("Centre pill", vec![pill])),
        (
            "floating-rail",
            preset("Floating rail", vec![side(Edge::Outer, Length::Floating)]),
        ),
        ("frame", preset("Frame", vec![frame])),
        (
            "top-and-bottom",
            preset("Top and bottom", vec![status, dock]),
        ),
    ]
    .into_iter()
    .map(|(id, preset)| Entry {
        id: id.into(),
        built_in: true,
        preset,
    })
    .collect()
}

pub fn folder(config_folder: &Path) -> PathBuf {
    config_folder.join(FOLDER)
}

/// Reads one preset file. `Ok(None)` means the file holds another kind of
/// preset, which is left alone and not reported.
fn read(text: &str) -> Result<Option<BarPreset>, String> {
    let table: toml::Table = toml::from_str(text).map_err(|e| e.message().to_string())?;
    match table.get("type").and_then(toml::Value::as_str) {
        None => Err("The file has no type, so Nimble skipped it.".into()),
        Some(BAR_TYPE) => {
            let mut preset: BarPreset = table
                .try_into()
                .map_err(|e: toml::de::Error| e.message().to_string())?;
            preset.bars = preset.bars.into_iter().map(Bar::clamped).collect();
            Ok(Some(preset))
        }
        Some(_) => Ok(None),
    }
}

/// The built-in presets followed by the bar presets in `presets/`, sorted by
/// file name. Subfolders are ignored, and a file that cannot be used is
/// reported instead of failing the rest.
pub fn load(config_folder: &Path) -> Catalogue {
    let mut catalogue = Catalogue {
        presets: built_ins(),
        problems: Vec::new(),
    };
    let Ok(entries) = std::fs::read_dir(folder(config_folder)) else {
        return catalogue;
    };
    let mut files = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && path.extension().is_some_and(|ext| ext == "toml"))
        .collect::<Vec<_>>();
    files.sort();
    for path in files {
        let Some(id) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        let file = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let problem = |message: String| Problem {
            file: file.clone(),
            message,
        };
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) => {
                catalogue.problems.push(problem(e.to_string()));
                continue;
            }
        };
        match read(&text) {
            Ok(None) => {}
            Ok(Some(_)) if catalogue.get(id).is_some_and(|entry| entry.built_in) => {
                catalogue.problems.push(problem(format!(
                    "{id} is a built-in preset's ID, so Nimble skipped this file."
                )));
            }
            Ok(Some(mut preset)) => {
                if preset.name.trim().is_empty() {
                    preset.name = id.to_string();
                }
                catalogue.presets.push(Entry {
                    id: id.to_string(),
                    built_in: false,
                    preset,
                });
            }
            Err(message) => catalogue.problems.push(problem(message)),
        }
    }
    catalogue
}

static CURRENT: std::sync::Mutex<Option<std::sync::Arc<Catalogue>>> = std::sync::Mutex::new(None);

/// Reads the presets folder again; the bar reads the result with `current`.
pub fn reload(config_folder: &Path) -> std::sync::Arc<Catalogue> {
    let catalogue = std::sync::Arc::new(load(config_folder));
    *CURRENT.lock().unwrap_or_else(|p| p.into_inner()) = Some(catalogue.clone());
    catalogue
}

/// The presets last read, or the built-ins before the folder has been read.
pub fn current() -> std::sync::Arc<Catalogue> {
    CURRENT
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get_or_insert_with(|| {
            std::sync::Arc::new(Catalogue {
                presets: built_ins(),
                problems: Vec::new(),
            })
        })
        .clone()
}

/// Whether a change under the config folder touched a preset file, so the
/// catalogue should be read again. The folder itself does not count: macOS
/// can report its creation just after the watcher starts.
pub fn touches_presets(paths: &[PathBuf], config_folder: &Path) -> bool {
    let given = folder(config_folder);
    let resolved = std::fs::canonicalize(config_folder)
        .ok()
        .map(|resolved| resolved.join(FOLDER));
    paths.iter().any(|path| {
        path.parent().is_some_and(|parent| {
            (parent == given || resolved.as_deref() == Some(parent))
                && path.extension().is_some_and(|ext| ext == "toml")
        })
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisplayKind {
    NotchedBuiltIn,
    BuiltIn,
    External,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(default, rename_all = "camelCase")]
pub struct Rules {
    pub notched: String,
    pub builtin: String,
    pub external: String,
    pub ultrawide: String,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            notched: "notch".into(),
            builtin: "floating-bar".into(),
            external: "outer-rail".into(),
            ultrawide: "islands".into(),
        }
    }
}

impl Rules {
    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }
}

/// The built-in preset that matches a display layout saved before presets.
/// On a notched display the old capsule and notch tab layouts both drew the
/// bar either side of the camera, which is the Notch preset.
pub fn layout_preset(layout: &str, notched: bool) -> Option<&'static str> {
    match layout {
        "capsules" | "wings" | "notch-tab" if notched => Some("notch"),
        "capsules" | "wings" => Some("floating-bar"),
        "full" => Some("strip"),
        "centre-wing" => Some("islands"),
        "rail-left" => Some("left-rail"),
        "rail-right" => Some("right-rail"),
        "notch-tab" => Some("floating-bar"),
        _ => None,
    }
}

/// The capsule ID a widget saved before presets now uses.
fn capsule_id(widget: &str) -> &str {
    if widget == "ai" { "aiUsage" } else { widget }
}

/// Lowercase kebab-case ID made from a name, with `-2`, `-3` and so on added
/// when `taken` already holds it.
pub fn new_id(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let mut base = String::new();
    for c in name.chars() {
        if c.is_alphanumeric() {
            base.extend(c.to_lowercase());
        } else if !base.is_empty() && !base.ends_with('-') {
            base.push('-');
        }
    }
    let base = base.trim_end_matches('-');
    let base = if base.is_empty() { "preset" } else { base };
    (1..)
        .map(|n| {
            if n == 1 {
                base.to_string()
            } else {
                format!("{base}-{n}")
            }
        })
        .find(|id| !taken(id))
        .unwrap_or_default()
}

/// A change to the preset files the page asks for.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum FileChange {
    /// Copies any preset to a new custom file named `name`, or "<name> copy".
    Duplicate {
        id: String,
        #[serde(default)]
        name: Option<String>,
    },
    Rename {
        id: String,
        name: String,
    },
    Delete {
        id: String,
    },
    /// Drops a custom preset's overrides of one capsule, or of every capsule
    /// when `capsule` is `None`, so it uses the shared settings again. With
    /// `field`, drops only that one field of the capsule.
    ResetCapsule {
        id: String,
        capsule: Option<String>,
        #[serde(default)]
        field: Option<String>,
    },
    /// Sets fields of one capsule in a custom preset, over the shared settings.
    SetCapsule {
        id: String,
        capsule: String,
        settings: toml::Table,
    },
    /// Replaces a custom preset's bars, as the editor arranges them.
    SetBars {
        id: String,
        bars: Vec<Bar>,
    },
    /// Replaces a custom preset's glass, type and motion.
    SetStyle {
        id: String,
        style: Box<Preset>,
    },
}

/// `bars` as the editor may save them: at least one, at most one per edge,
/// sizes in range, and each capsule shown once.
/// Whether two edges can land on the same side of some display: Outer side
/// is the left or the right, depending on where the other displays sit.
fn shares_a_side(one: Edge, other: Edge) -> bool {
    let side = |edge| matches!(edge, Edge::Left | Edge::Right);
    (one == Edge::Outer && side(other)) || (other == Edge::Outer && side(one))
}

fn checked_bars(bars: Vec<Bar>) -> Result<Vec<Bar>, String> {
    if bars.is_empty() {
        return Err("A preset needs at least one bar.".into());
    }
    let mut edges = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut checked = Vec::new();
    for mut bar in bars {
        if edges.contains(&bar.edge) {
            return Err("Each edge can hold one bar.".into());
        }
        if edges.iter().any(|edge| shares_a_side(*edge, bar.edge)) {
            return Err(
                "Outer side lands on the left or right of a display, so it can't sit beside a Left or Right bar."
                    .into(),
            );
        }
        edges.push(bar.edge);
        for zone in [&mut bar.start, &mut bar.centre, &mut bar.end] {
            zone.retain(|id| seen.insert(id.clone()));
        }
        checked.push(bar.clamped());
    }
    Ok(checked)
}

fn custom<'a>(catalogue: &'a Catalogue, id: &str) -> Result<&'a Entry, String> {
    match catalogue.get(id) {
        Some(entry) if entry.built_in => Err(format!(
            "{} is built in. Duplicate it to change it.",
            entry.preset.name
        )),
        Some(entry) => Ok(entry),
        None => Err("That preset no longer exists.".into()),
    }
}

fn write(config_folder: &Path, id: &str, preset: &BarPreset) -> Result<(), String> {
    let text = toml::to_string_pretty(preset).map_err(|e| e.to_string())?;
    let folder = folder(config_folder);
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    std::fs::write(folder.join(format!("{id}.toml")), text).map_err(|e| e.to_string())
}

/// Applies `change` to the files in `presets/` and returns the preset ID it
/// leaves selected: the copy for Duplicate, else the preset it changed.
/// Built-in presets are read-only.
pub fn change_file(
    config_folder: &Path,
    catalogue: &Catalogue,
    change: FileChange,
) -> Result<String, String> {
    match change {
        FileChange::Duplicate { id, name } => {
            let entry = catalogue.get(&id).ok_or("That preset no longer exists.")?;
            let name = name
                .map(|name| name.trim().to_owned())
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| format!("{} copy", entry.preset.name));
            let new = new_id(&name, |taken| {
                catalogue.get(taken).is_some()
                    || folder(config_folder).join(format!("{taken}.toml")).exists()
            });
            let preset = BarPreset {
                name,
                based_on: Some(id),
                ..entry.preset.clone()
            };
            write(config_folder, &new, &preset)?;
            Ok(new)
        }
        FileChange::Rename { id, name } => {
            let name = name.trim();
            if name.is_empty() {
                return Err("Give the preset a name.".into());
            }
            let entry = custom(catalogue, &id)?;
            let preset = BarPreset {
                name: name.into(),
                ..entry.preset.clone()
            };
            write(config_folder, &id, &preset)?;
            Ok(id)
        }
        FileChange::ResetCapsule { id, capsule, field } => {
            let mut preset = custom(catalogue, &id)?.preset.clone();
            match (capsule, field) {
                (Some(capsule), Some(field)) => {
                    if let Some(own) = preset.overrides.get_mut(&capsule) {
                        own.remove(&field);
                        if own.is_empty() {
                            preset.overrides.remove(&capsule);
                        }
                    }
                }
                (Some(capsule), None) => {
                    preset.overrides.remove(&capsule);
                }
                (None, _) => preset.overrides.clear(),
            }
            write(config_folder, &id, &preset)?;
            Ok(id)
        }
        FileChange::SetCapsule {
            id,
            capsule,
            settings,
        } => {
            let mut preset = custom(catalogue, &id)?.preset.clone();
            preset
                .overrides
                .entry(capsule)
                .or_default()
                .extend(settings);
            write(config_folder, &id, &preset)?;
            Ok(id)
        }
        FileChange::SetBars { id, bars } => {
            let mut preset = custom(catalogue, &id)?.preset.clone();
            preset.bars = checked_bars(bars)?;
            write(config_folder, &id, &preset)?;
            Ok(id)
        }
        FileChange::SetStyle { id, style } => {
            let mut preset = custom(catalogue, &id)?.preset.clone();
            preset.style = *style;
            write(config_folder, &id, &preset)?;
            Ok(id)
        }
        FileChange::Delete { id } => {
            custom(catalogue, &id)?;
            std::fs::remove_file(folder(config_folder).join(format!("{id}.toml")))
                .map_err(|e| e.to_string())?;
            Ok(id)
        }
    }
}

/// One display's bar as it was saved before presets.
pub struct LegacyDisplay<'a> {
    pub key: &'a str,
    pub name: &'a str,
    pub notched: bool,
    pub layout: &'a str,
    pub hidden: Vec<&'a str>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Migration {
    pub presets: Vec<Entry>,
    pub overrides: BTreeMap<String, String>,
}

/// Moves today's per-display layouts, readings and the shared style into
/// presets. A display with a saved layout or hidden readings gets its own
/// preset, named after it and based on the built-in its layout maps to, and
/// that preset becomes its display override. Displays with nothing saved
/// follow the rules.
pub fn migrate(displays: &[LegacyDisplay<'_>], style: &Preset) -> Migration {
    let built = built_ins();
    let mut migration = Migration::default();
    for display in displays {
        let mapped = layout_preset(display.layout, display.notched);
        if mapped.is_none() && display.hidden.is_empty() {
            continue;
        }
        let base = mapped.unwrap_or(if display.notched {
            "notch"
        } else {
            "floating-bar"
        });
        let Some(source) = built.iter().find(|entry| entry.id == base) else {
            continue;
        };
        let mut preset = source.preset.clone();
        preset.name = display.name.to_string();
        preset.based_on = Some(base.to_string());
        preset.style = style.clone();
        let hidden = display
            .hidden
            .iter()
            .map(|widget| capsule_id(widget))
            .collect::<Vec<_>>();
        for bar in &mut preset.bars {
            for zone in [&mut bar.start, &mut bar.centre, &mut bar.end] {
                zone.retain(|capsule| !hidden.contains(&capsule.as_str()));
            }
        }
        let id = new_id(display.name, |id| {
            built.iter().any(|entry| entry.id == id)
                || migration.presets.iter().any(|entry| entry.id == id)
        });
        migration
            .overrides
            .insert(display.key.to_string(), id.clone());
        migration.presets.push(Entry {
            id,
            built_in: false,
            preset,
        });
    }
    migration
}

/// Whether a config change can change the bar: settings or the presets folder.
pub fn touches_bar(file: Option<&str>) -> bool {
    crate::runtime::touches_settings(file) || file == Some(FOLDER)
}

/// Whether a Linux connector name (from the kernel, never translated) is the
/// computer's own panel: eDP, LVDS or DSI.
#[cfg(any(target_os = "linux", test))]
pub fn is_built_in_connector(connector: &str) -> bool {
    ["edp", "lvds", "dsi"]
        .iter()
        .any(|prefix| connector.to_ascii_lowercase().starts_with(prefix))
}

/// A display at least 21:9 counts as ultrawide.
pub fn is_ultrawide(width: f64, height: f64) -> bool {
    height > 0.0 && width * 9.0 >= height * 21.0
}

/// The preset a display uses: its override, else the Ultrawide rule when it is
/// at least 21:9, else its kind's rule. A name the catalogue does not hold
/// falls through to the next choice, and finally to the kind's default.
pub fn resolve<'a>(
    catalogue: &'a Catalogue,
    rules: &Rules,
    display_override: Option<&str>,
    kind: DisplayKind,
    size: (f64, f64),
) -> &'a Entry {
    let defaults = Rules::default();
    let rule = |rules: &Rules| match kind {
        DisplayKind::NotchedBuiltIn => rules.notched.clone(),
        DisplayKind::BuiltIn => rules.builtin.clone(),
        DisplayKind::External => rules.external.clone(),
    };
    let ultrawide = (kind != DisplayKind::NotchedBuiltIn && is_ultrawide(size.0, size.1))
        .then(|| rules.ultrawide.clone());
    display_override
        .map(str::to_string)
        .into_iter()
        .chain(ultrawide)
        .chain([rule(rules), rule(&defaults)])
        .find_map(|id| catalogue.get(&id))
        .or_else(|| catalogue.presets.first())
        .expect("the catalogue always holds the built-in presets")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_zones_follow_the_design_table() {
        let all = built_ins();
        let bar = |id: &str| all.iter().find(|e| e.id == id).unwrap().preset.bars[0].clone();
        let notch = bar("notch");
        assert_eq!(notch.start, ["frontApp", "aiUsage"]);
        assert_eq!(notch.centre, ["workspaces"]);
        assert_eq!(notch.end, ["battery", "volume", "clock"]);
        let islands = bar("islands");
        assert_eq!(islands.start, ["workspaces", "frontApp"]);
        assert_eq!(islands.centre, ["clock"]);
        assert_eq!(islands.end, ["cpu", "memory", "aiUsage", "volume"]);
        assert!(bar("floating-bar").end.contains(&"battery".to_string()));
    }

    #[test]
    fn a_new_preset_takes_the_name_it_is_given() {
        let config = tempfile::tempdir().unwrap();
        let id = change_file(
            config.path(),
            &load(config.path()),
            FileChange::Duplicate {
                id: "floating-bar".into(),
                name: Some(" Studio desk ".into()),
            },
        )
        .unwrap();
        let catalogue = load(config.path());
        let made = catalogue.get(&id).unwrap();
        assert_eq!(made.preset.name, "Studio desk");
        assert!(!made.built_in);
    }

    #[test]
    fn a_custom_preset_resets_one_field_of_a_capsule_to_the_shared_setting() {
        let config = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(folder(config.path())).unwrap();
        std::fs::write(
            folder(config.path()).join("studio.toml"),
            "type = \"bar\"\nname = \"Studio\"\n[overrides.aiUsage]\nintervalMinutes = 5\ndisplay = \"lowest\"\n",
        )
        .unwrap();
        let reset = |field: &str| {
            change_file(
                config.path(),
                &load(config.path()),
                FileChange::ResetCapsule {
                    id: "studio".into(),
                    capsule: Some("aiUsage".into()),
                    field: Some(field.into()),
                },
            )
            .unwrap();
            load(config.path())
                .get("studio")
                .unwrap()
                .preset
                .overrides
                .clone()
        };
        let left = reset("intervalMinutes");
        assert_eq!(left["aiUsage"].keys().collect::<Vec<_>>(), ["display"]);
        assert!(
            reset("display").is_empty(),
            "a capsule with no fields of its own is gone"
        );
    }

    #[test]
    fn a_custom_preset_resets_one_capsule_or_all_to_the_shared_settings() {
        let config = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(folder(config.path())).unwrap();
        std::fs::write(
            folder(config.path()).join("studio.toml"),
            "type = \"bar\"\nname = \"Studio\"\n[overrides.aiUsage]\nintervalMinutes = 5\n[overrides.clock]\nseconds = true\n",
        )
        .unwrap();
        let reset = |capsule: Option<&str>| {
            change_file(
                config.path(),
                &load(config.path()),
                FileChange::ResetCapsule {
                    id: "studio".into(),
                    capsule: capsule.map(str::to_string),
                    field: None,
                },
            )
            .unwrap();
            load(config.path())
                .get("studio")
                .unwrap()
                .preset
                .overrides
                .keys()
                .cloned()
                .collect::<Vec<_>>()
        };
        let mut five = toml::Table::new();
        five.insert("display".into(), toml::Value::String("lowest".into()));
        change_file(
            config.path(),
            &load(config.path()),
            FileChange::SetCapsule {
                id: "studio".into(),
                capsule: "aiUsage".into(),
                settings: five,
            },
        )
        .unwrap();
        let catalogue = load(config.path());
        let ai = &catalogue.get("studio").unwrap().preset.overrides["aiUsage"];
        assert_eq!(ai["intervalMinutes"].as_integer(), Some(5), "kept");
        assert_eq!(ai["display"].as_str(), Some("lowest"));
        assert_eq!(reset(Some("aiUsage")), ["clock"]);
        assert!(reset(None).is_empty());
        assert!(
            change_file(
                config.path(),
                &load(config.path()),
                FileChange::ResetCapsule {
                    id: "notch".into(),
                    capsule: None,
                    field: None,
                },
            )
            .is_err()
        );
    }

    #[test]
    fn the_editor_moves_capsules_and_adds_a_bar_but_keeps_one_bar_per_edge() {
        let config = tempfile::tempdir().unwrap();
        let copy = change_file(
            config.path(),
            &load(config.path()),
            FileChange::Duplicate {
                id: "outer-rail".into(),
                name: None,
            },
        )
        .unwrap();
        let mut bars = load(config.path()).get(&copy).unwrap().preset.bars.clone();
        let clock = bars[0].end.iter().position(|id| id == "clock").unwrap();
        bars[0].end.remove(clock);
        bars.push(Bar {
            edge: Edge::Bottom,
            thickness: 99,
            start: vec!["clock".into(), "workspaces".into()],
            ..Bar::default()
        });
        let set = |bars: Vec<Bar>| {
            change_file(
                config.path(),
                &load(config.path()),
                FileChange::SetBars {
                    id: copy.clone(),
                    bars,
                },
            )
        };
        set(bars.clone()).unwrap();
        let saved = load(config.path()).get(&copy).unwrap().preset.bars.clone();
        assert_eq!(saved.len(), 2);
        assert!(!saved[0].end.contains(&"clock".to_string()));
        assert_eq!(saved[1].edge, Edge::Bottom);
        assert_eq!(saved[1].thickness, 60, "clamped");
        assert_eq!(
            saved[1].start,
            ["clock"],
            "Workspaces stays in its first bar"
        );
        let mut twice = bars.clone();
        twice[1].edge = twice[0].edge;
        assert!(set(twice).is_err());
        let mut outer_beside_left = bars.clone();
        outer_beside_left[0].edge = Edge::Outer;
        outer_beside_left[1].edge = Edge::Left;
        assert!(
            set(outer_beside_left).is_err(),
            "Outer side and a Left bar could land on the same side"
        );
        let mut outer_over_bottom = bars.clone();
        outer_over_bottom[0].edge = Edge::Outer;
        assert!(set(outer_over_bottom).is_ok());
        assert!(set(Vec::new()).is_err());
        let style = Preset {
            blur: 12,
            speed: 50,
            ..Preset::default()
        };
        change_file(
            config.path(),
            &load(config.path()),
            FileChange::SetStyle {
                id: copy.clone(),
                style: Box::new(style.clone()),
            },
        )
        .unwrap();
        let saved = load(config.path()).get(&copy).unwrap().preset.clone();
        assert_eq!(saved.style, style);
        assert_eq!(saved.bars.len(), 2, "the bars stay");
        assert!(
            change_file(
                config.path(),
                &load(config.path()),
                FileChange::SetBars {
                    id: "outer-rail".into(),
                    bars,
                },
            )
            .is_err(),
            "built-in presets are read-only"
        );
    }

    #[test]
    fn a_preset_is_duplicated_renamed_and_deleted_as_a_file_but_built_ins_stay() {
        let config = tempfile::tempdir().unwrap();
        let copy = change_file(
            config.path(),
            &load(config.path()),
            FileChange::Duplicate {
                id: "outer-rail".into(),
                name: None,
            },
        )
        .unwrap();
        assert_eq!(copy, "outer-rail-copy");
        let catalogue = load(config.path());
        let entry = catalogue.get(&copy).unwrap();
        assert!(!entry.built_in);
        assert_eq!(entry.preset.name, "Outer rail copy");
        assert_eq!(entry.preset.based_on.as_deref(), Some("outer-rail"));
        assert_eq!(
            entry.preset.bars,
            catalogue.get("outer-rail").unwrap().preset.bars
        );
        let rename = |id: &str, name: &str| {
            change_file(
                config.path(),
                &load(config.path()),
                FileChange::Rename {
                    id: id.into(),
                    name: name.into(),
                },
            )
        };
        rename(&copy, " Studio ").unwrap();
        assert_eq!(
            load(config.path()).get(&copy).unwrap().preset.name,
            "Studio"
        );
        assert!(rename(&copy, "  ").is_err());
        assert!(rename("notch", "Mine").unwrap_err().contains("built in"));
        let delete = |id: &str| {
            change_file(
                config.path(),
                &load(config.path()),
                FileChange::Delete { id: id.into() },
            )
        };
        assert!(delete("notch").is_err());
        delete(&copy).unwrap();
        assert!(load(config.path()).get(&copy).is_none());
        assert!(delete(&copy).is_err());
    }

    fn write(folder: &Path, name: &str, text: &str) {
        let presets = super::folder(folder);
        std::fs::create_dir_all(&presets).unwrap();
        std::fs::write(presets.join(name), text).unwrap();
    }

    #[test]
    fn twelve_built_in_presets_ship_with_unique_ids() {
        let presets = built_ins();
        assert_eq!(presets.len(), 12);
        let mut ids = presets.iter().map(|p| p.id.as_str()).collect::<Vec<_>>();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 12);
        assert!(
            presets
                .iter()
                .all(|p| p.built_in && !p.preset.bars.is_empty())
        );
        let outer = presets.iter().find(|p| p.id == "outer-rail").unwrap();
        assert_eq!(outer.preset.bars[0].edge, Edge::Outer);
        assert_eq!(outer.preset.bars[0].length, Length::Full);
        assert_eq!(outer.preset.bars[0].thickness, 44);
        let both = presets.iter().find(|p| p.id == "top-and-bottom").unwrap();
        assert_eq!(both.preset.bars.len(), 2);
    }

    #[test]
    fn without_a_presets_folder_only_the_built_ins_load() {
        let folder = tempfile::tempdir().unwrap();
        let catalogue = load(folder.path());
        assert_eq!(catalogue.presets.len(), 12);
        assert!(catalogue.problems.is_empty());
    }

    #[test]
    fn a_bar_preset_file_loads_with_its_file_name_as_id() {
        let folder = tempfile::tempdir().unwrap();
        write(
            folder.path(),
            "studio.toml",
            r#"
type = "bar"
name = "Studio"
basedOn = "outer-rail"

[[bars]]
edge = "outer"
length = "full"
thickness = 90
gap = 10
fallback = "right"
mainDisplayReadings = true
start = ["workspaces"]
end = ["clock"]

[overrides.aiUsage]
intervalMinutes = 15

[style]
font = "mono"
"#,
        );
        let catalogue = load(folder.path());
        assert!(catalogue.problems.is_empty(), "{:?}", catalogue.problems);
        let studio = catalogue.get("studio").unwrap();
        assert!(!studio.built_in);
        assert_eq!(studio.preset.name, "Studio");
        assert_eq!(studio.preset.based_on.as_deref(), Some("outer-rail"));
        let bar = &studio.preset.bars[0];
        assert_eq!(bar.edge, Edge::Outer);
        assert_eq!(bar.fallback, Fallback::Right);
        assert_eq!(bar.thickness, 60, "thickness is clamped to 26-60");
        assert_eq!(bar.start, vec!["workspaces".to_string()]);
        assert_eq!(
            studio.preset.overrides["aiUsage"]["intervalMinutes"].as_integer(),
            Some(15)
        );
        assert_eq!(studio.preset.style.font, "mono");
        assert_eq!(studio.preset.style.theme, Preset::default().theme);
    }

    #[test]
    fn other_types_are_left_alone_and_untyped_or_broken_files_are_reported() {
        let folder = tempfile::tempdir().unwrap();
        write(folder.path(), "glow.toml", "type = \"highlight\"\n");
        write(folder.path(), "untyped.toml", "name = \"Mystery\"\n");
        write(folder.path(), "broken.toml", "type = \"bar\"\n[[bars]\n");
        write(folder.path(), "notes.txt", "type = \"bar\"\n");
        std::fs::create_dir_all(super::folder(folder.path()).join("old")).unwrap();
        std::fs::write(
            super::folder(folder.path()).join("old").join("nested.toml"),
            "type = \"bar\"\n",
        )
        .unwrap();
        let catalogue = load(folder.path());
        assert_eq!(catalogue.presets.len(), 12);
        let files = catalogue
            .problems
            .iter()
            .map(|p| p.file.as_str())
            .collect::<Vec<_>>();
        assert_eq!(files, vec!["broken.toml", "untyped.toml"]);
    }

    #[test]
    fn a_file_with_a_built_in_id_is_skipped_and_reported() {
        let folder = tempfile::tempdir().unwrap();
        write(
            folder.path(),
            "notch.toml",
            "type = \"bar\"\nname = \"Mine\"\n",
        );
        let catalogue = load(folder.path());
        assert_eq!(catalogue.get("notch").unwrap().preset.name, "Notch");
        assert_eq!(catalogue.problems.len(), 1);
        assert_eq!(catalogue.problems[0].file, "notch.toml");
    }

    #[test]
    fn a_preset_without_a_name_shows_its_id() {
        let folder = tempfile::tempdir().unwrap();
        write(folder.path(), "quiet.toml", "type = \"bar\"\n");
        let catalogue = load(folder.path());
        let quiet = catalogue.get("quiet").unwrap();
        assert_eq!(quiet.preset.name, "quiet");
        assert_eq!(quiet.preset.bars, vec![Bar::default()]);
    }

    #[test]
    fn changes_to_preset_files_are_noticed_and_others_are_not() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        let presets = super::folder(root);
        assert!(touches_presets(&[presets.join("studio.toml")], root));
        assert!(!touches_presets(std::slice::from_ref(&presets), root));
        assert!(!touches_presets(&[presets.join("notes.txt")], root));
        assert!(!touches_presets(&[root.join("settings.toml")], root));
        assert!(!touches_presets(
            &[presets.join("old").join("nested.toml")],
            root
        ));
    }

    #[test]
    fn each_display_uses_its_override_then_the_ultrawide_rule_then_its_kind() {
        let catalogue = Catalogue {
            presets: built_ins(),
            problems: Vec::new(),
        };
        let rules = Rules::default();
        let id =
            |o: Option<&str>, kind, size| resolve(&catalogue, &rules, o, kind, size).id.clone();
        assert_eq!(
            id(None, DisplayKind::NotchedBuiltIn, (1512.0, 982.0)),
            "notch"
        );
        assert_eq!(
            id(None, DisplayKind::BuiltIn, (1920.0, 1200.0)),
            "floating-bar"
        );
        assert_eq!(
            id(None, DisplayKind::External, (2560.0, 1440.0)),
            "outer-rail"
        );
        assert_eq!(id(None, DisplayKind::External, (3440.0, 1440.0)), "islands");
        assert_eq!(
            id(Some("strip"), DisplayKind::External, (3440.0, 1440.0)),
            "strip"
        );
        assert_eq!(
            id(Some("gone"), DisplayKind::External, (2560.0, 1440.0)),
            "outer-rail"
        );
        let broken = Rules {
            external: "deleted".into(),
            ..Rules::default()
        };
        assert_eq!(
            resolve(
                &catalogue,
                &broken,
                None,
                DisplayKind::External,
                (2560.0, 1440.0)
            )
            .id,
            "outer-rail"
        );
    }

    #[test]
    fn saved_layouts_map_to_the_matching_built_in() {
        assert_eq!(layout_preset("capsules", false), Some("floating-bar"));
        assert_eq!(layout_preset("full", false), Some("strip"));
        assert_eq!(layout_preset("centre-wing", false), Some("islands"));
        assert_eq!(layout_preset("rail-left", false), Some("left-rail"));
        assert_eq!(layout_preset("rail-right", false), Some("right-rail"));
        assert_eq!(layout_preset("notch-tab", true), Some("notch"));
        assert_eq!(layout_preset("notch-tab", false), Some("floating-bar"));
        assert_eq!(layout_preset("capsules", true), Some("notch"));
        assert_eq!(layout_preset("wings", true), Some("notch"));
        assert_eq!(layout_preset("full", true), Some("strip"));
        assert_eq!(layout_preset("", false), None);
    }

    #[test]
    fn today_s_bar_settings_become_presets_named_after_their_display() {
        let style = Preset {
            font: "mono".into(),
            ..Preset::default()
        };
        let displays = [
            LegacyDisplay {
                key: "dell-1",
                name: "DELL U2723QE",
                notched: false,
                layout: "rail-left",
                hidden: vec!["cpu", "ai"],
            },
            LegacyDisplay {
                key: "dell-2",
                name: "DELL U2723QE",
                notched: false,
                layout: "rail-right",
                hidden: Vec::new(),
            },
            LegacyDisplay {
                key: "mbp",
                name: "Built-in Retina Display",
                notched: true,
                layout: "",
                hidden: Vec::new(),
            },
        ];
        let migration = migrate(&displays, &style);
        assert_eq!(migration.overrides["dell-1"], "dell-u2723qe");
        assert_eq!(migration.overrides["dell-2"], "dell-u2723qe-2");
        assert!(!migration.overrides.contains_key("mbp"));
        let left = &migration.presets[0];
        assert_eq!(left.preset.based_on.as_deref(), Some("left-rail"));
        assert_eq!(left.preset.bars[0].edge, Edge::Left);
        assert_eq!(left.preset.style.font, "mono");
        assert!(!left.preset.bars[0].end.contains(&"cpu".to_string()));
        assert_eq!(migration.presets[1].preset.bars[0].edge, Edge::Right);
    }

    #[test]
    fn the_bar_follows_settings_and_preset_changes() {
        assert!(touches_bar(Some("settings")));
        assert!(touches_bar(Some("presets")));
        assert!(touches_bar(None));
        assert!(!touches_bar(Some("tiling")));
    }

    #[test]
    fn new_ids_are_kebab_case_and_unique() {
        assert_eq!(new_id("Office ultrawide", |_| false), "office-ultrawide");
        assert_eq!(new_id("Notch", |id| id == "notch"), "notch-2");
        assert_eq!(new_id("  !! ", |_| false), "preset");
    }

    #[test]
    fn linux_connectors_for_a_laptop_panel_are_built_in() {
        for connector in ["eDP-1", "LVDS-1", "DSI-1"] {
            assert!(is_built_in_connector(connector), "{connector}");
        }
        for connector in ["DP-2", "HDMI-A-1", "Built-in Display"] {
            assert!(!is_built_in_connector(connector), "{connector}");
        }
    }
}
