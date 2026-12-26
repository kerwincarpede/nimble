// Bar preset files: the bars and look a file in the `presets` folder gives a
// display. `screens::plan` resolves a preset per display and shows it with the
// closest bar layout each platform draws today.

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

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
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
    #[serde(skip)]
    pub hugs_camera: bool,
    /// How far a bar that hugs the camera reaches below it, so it wraps the
    /// camera rather than matching it.
    #[serde(skip)]
    pub below_camera: u32,
    #[serde(skip)]
    pub least_at_camera: u32,
    #[serde(skip)]
    pub beside_camera: Option<RowSize>,
    /// The middle's capsules at the camera, next to it on either side.
    #[serde(skip)]
    pub around_camera: Vec<String>,
    pub start: Vec<String>,
    pub centre: Vec<String>,
    pub end: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowSize {
    pub thickness: u32,
    pub margin: u32,
    pub radius: u32,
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
            hugs_camera: false,
            below_camera: 0,
            least_at_camera: 0,
            beside_camera: None,
            around_camera: Vec::new(),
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

    /// The capsules drawn in one zone, where the middle may be the room next
    /// to the camera.
    pub fn drawn_zone_mut(
        &mut self,
        zone: super::styles::Zone,
        at_camera: bool,
    ) -> &mut Vec<String> {
        if at_camera && zone == super::styles::Zone::Centre {
            &mut self.around_camera
        } else {
            self.zone_mut(zone)
        }
    }

    /// The capsules in one zone, in order.
    pub fn zone_mut(&mut self, zone: super::styles::Zone) -> &mut Vec<String> {
        match zone {
            super::styles::Zone::Start => &mut self.start,
            super::styles::Zone::Centre => &mut self.centre,
            super::styles::Zone::End => &mut self.end,
        }
    }
}

/// One preset file. Tables Nimble no longer reads, such as `[overrides]`
/// from earlier builds, are ignored.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BarPreset {
    pub name: String,
    pub bars: Vec<Bar>,
    pub style: Preset,
}

impl Default for BarPreset {
    fn default() -> Self {
        Self {
            name: String::new(),
            bars: vec![Bar::default()],
            style: Preset::default(),
        }
    }
}

/// A preset file in the `presets` folder, by its file name.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: String,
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
            if preset.bars.is_empty() {
                preset.bars.push(Bar::default());
            }
            Ok(Some(preset))
        }
        Some(_) => Ok(None),
    }
}

pub fn files(config_folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder(config_folder)) else {
        return Vec::new();
    };
    let mut files = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && path.extension().is_some_and(|ext| ext == "toml"))
        .collect::<Vec<_>>();
    files.sort();
    files
}

/// The bar presets in `presets/`, sorted by file name. Subfolders are ignored, and a file that cannot be used is
/// reported instead of failing the rest.
pub fn load(config_folder: &Path) -> Catalogue {
    let mut catalogue = Catalogue::default();
    for path in files(config_folder) {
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
            Ok(Some(_)) if super::styles::is_reserved(id) => {
                catalogue.problems.push(problem(format!(
                    "{id} is a shipped preset's ID, so Nimble skipped this file."
                )));
            }
            Ok(Some(mut preset)) => {
                if preset.name.trim().is_empty() {
                    preset.name = id.to_string();
                }
                catalogue.presets.push(Entry {
                    id: id.to_string(),
                    preset,
                });
            }
            Err(message) => catalogue.problems.push(problem(message)),
        }
    }
    catalogue
}

type Slot = Option<std::sync::Arc<Catalogue>>;

#[cfg(not(test))]
static CURRENT: std::sync::Mutex<Slot> = std::sync::Mutex::new(None);

#[cfg(not(test))]
fn with_current<T>(use_slot: impl FnOnce(&mut Slot) -> T) -> T {
    use_slot(&mut CURRENT.lock().unwrap_or_else(|p| p.into_inner()))
}

// Each test runs on its own thread, so a catalogue one test reloads cannot
// show its presets to a test running beside it.
#[cfg(test)]
thread_local! {
    static CURRENT: std::cell::RefCell<Slot> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
fn with_current<T>(use_slot: impl FnOnce(&mut Slot) -> T) -> T {
    CURRENT.with(|slot| use_slot(&mut slot.borrow_mut()))
}

/// Reads the presets folder again; the bar reads the result with `current`.
pub fn reload(config_folder: &Path) -> std::sync::Arc<Catalogue> {
    let catalogue = std::sync::Arc::new(load(config_folder));
    with_current(|slot| *slot = Some(catalogue.clone()));
    catalogue
}

/// The preset files last read, or none before the folder has been read.
pub fn current() -> std::sync::Arc<Catalogue> {
    with_current(|slot| slot.get_or_insert_with(Default::default).clone())
}

#[derive(Default)]
pub struct Followed(pub(super) Option<std::sync::Arc<Catalogue>>);

impl Followed {
    pub fn changed(&mut self) -> bool {
        let latest = Some(current());
        let changed = self.0 != latest;
        self.0 = latest;
        changed
    }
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
    #[serde(deserialize_with = "lenient_rule")]
    #[schemars(with = "String")]
    pub notched: String,
    #[serde(deserialize_with = "lenient_rule")]
    #[schemars(with = "String")]
    pub builtin: String,
    #[serde(deserialize_with = "lenient_rule")]
    #[schemars(with = "String")]
    pub external: String,
    #[serde(deserialize_with = "lenient_rule")]
    #[schemars(with = "String")]
    pub ultrawide: String,
}

fn lenient_rule<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    Ok(match serde_json::Value::deserialize(deserializer)? {
        serde_json::Value::String(rule) => rule,
        _ => super::styles::DEFAULT.into(),
    })
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            notched: super::styles::DEFAULT.into(),
            builtin: super::styles::DEFAULT.into(),
            external: super::styles::DEFAULT.into(),
            ultrawide: super::styles::DEFAULT.into(),
        }
    }
}

impl Rules {
    pub fn is_default(&self) -> bool {
        self.notched == super::styles::DEFAULT
            && self.builtin == super::styles::DEFAULT
            && self.external == super::styles::DEFAULT
            && self.ultrawide == super::styles::DEFAULT
    }

    pub(super) fn applying<'a>(
        &self,
        kind: DisplayKind,
        size: (f64, f64),
        catalogue: &'a Catalogue,
    ) -> Option<(super::theme::Source<'a>, Edge)> {
        if self.is_default() {
            return None;
        }
        let own = match kind {
            DisplayKind::NotchedBuiltIn => &self.notched,
            DisplayKind::BuiltIn => &self.builtin,
            DisplayKind::External => &self.external,
        };
        let resolve = |rule: &str| {
            if rule == super::styles::DEFAULT {
                let style = super::styles::default_style();
                return Some((super::theme::Source::Shipped(style), style.default_position));
            }
            let (id, position) = super::styles::split_rule(rule);
            super::theme::lookup(id, position, catalogue)
        };
        if kind != DisplayKind::NotchedBuiltIn
            && is_ultrawide(size.0, size.1)
            && let Some(found) = resolve(&self.ultrawide)
        {
            return Some(found);
        }
        resolve(own)
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_catalogue_reloaded_by_another_test_stays_out_of_this_one() {
        let dir = tempfile::tempdir().unwrap();
        let presets = folder(dir.path());
        std::fs::create_dir_all(&presets).unwrap();
        std::fs::write(presets.join("watched.toml"), "type = \"bar\"\n").unwrap();
        let path = dir.path().to_owned();
        std::thread::spawn(move || assert!(reload(&path).get("watched").is_some()))
            .join()
            .unwrap();
        assert!(current().get("watched").is_none());
    }

    fn write(folder: &Path, name: &str, text: &str) {
        let presets = super::folder(folder);
        std::fs::create_dir_all(&presets).unwrap();
        std::fs::write(presets.join(name), text).unwrap();
    }

    #[test]
    fn an_edited_theme_file_redraws_a_bar_whose_settings_stayed_the_same() {
        let config = tempfile::tempdir().unwrap();
        write(
            config.path(),
            "studio.toml",
            "type = \"bar\"\n[[bars]]\nthickness = 30\n",
        );
        reload(config.path());
        let mut followed = Followed::default();
        assert!(followed.changed());

        reload(config.path());
        assert!(!followed.changed());

        write(
            config.path(),
            "studio.toml",
            "type = \"bar\"\n[[bars]]\nthickness = 44\n",
        );
        reload(config.path());
        assert!(followed.changed());
        assert!(!followed.changed());
    }

    #[test]
    fn without_a_presets_folder_there_are_no_preset_files() {
        let folder = tempfile::tempdir().unwrap();
        let catalogue = load(folder.path());
        assert!(catalogue.presets.is_empty());
        assert!(catalogue.problems.is_empty());
    }

    #[test]
    fn a_bar_preset_file_loads_with_its_file_name_as_id_and_old_overrides_are_ignored() {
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
accounts = ["work"]

[overrides.clock]
seconds = true

[style]
font = "mono"
theme = "black"
cur = "ring"
curFill = "glitter"
"#,
        );
        let catalogue = load(folder.path());
        assert!(catalogue.problems.is_empty(), "{:?}", catalogue.problems);
        let studio = catalogue.get("studio").unwrap();
        assert_eq!(studio.preset.name, "Studio");
        let bar = &studio.preset.bars[0];
        assert_eq!(bar.edge, Edge::Outer);
        assert_eq!(bar.fallback, Fallback::Right);
        assert_eq!(bar.thickness, 60, "thickness is clamped to 26-60");
        assert_eq!(bar.start, vec!["workspaces".to_string()]);
        assert_eq!(studio.preset.style.font, "mono");
        assert_eq!(studio.preset.style.theme, "black");
        assert_eq!(studio.preset.style.cur, "ring");
        assert_eq!(
            studio.preset.style.cur_fill, "glitter",
            "an unknown marker fill still loads; the bar draws it as ink"
        );
        assert_eq!(studio.preset.style.size, Preset::default().size);
    }

    #[test]
    fn a_theme_file_gives_its_palettes_wallpaper_and_panel_tokens() {
        let folder = tempfile::tempdir().unwrap();
        write(
            folder.path(),
            "dusk.toml",
            r##"
type = "bar"
name = "Dusk"

[[bars]]
edge = "left"
length = "full"
thickness = 44
finish = "segments"

[style]
skin = "ember"
wallpaper = "ember-dusk"
panelR = 600
panelBlur = 0

[style.dark]
accent = "#ffb000"
surface = "#120c09"

[style.light]
ink = "#1e140e"
"##,
        );
        let catalogue = load(folder.path());
        assert!(catalogue.problems.is_empty(), "{:?}", catalogue.problems);
        let style = &catalogue.get("dusk").unwrap().preset.style;
        assert_eq!(
            (style.skin.as_str(), style.wallpaper.as_str()),
            ("ember", "ember-dusk")
        );
        assert_eq!(style.dark["accent"], "#ffb000");
        assert_eq!(style.dark["surface"], "#120c09");
        assert_eq!(style.light["ink"], "#1e140e");
        assert_eq!(style.panel_r, 600);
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
        assert!(catalogue.presets.is_empty());
        let files = catalogue
            .problems
            .iter()
            .map(|p| p.file.as_str())
            .collect::<Vec<_>>();
        assert_eq!(files, vec!["broken.toml", "untyped.toml"]);
    }

    #[test]
    fn a_file_with_a_shipped_id_or_an_old_alias_is_skipped_and_reported() {
        let folder = tempfile::tempdir().unwrap();
        write(
            folder.path(),
            "notch.toml",
            "type = \"bar\"\nname = \"Mine\"\n",
        );
        write(
            folder.path(),
            "rail.toml",
            "type = \"bar\"\nname = \"Mine\"\n",
        );
        let catalogue = load(folder.path());
        assert!(catalogue.get("notch").is_none(), "an old ID, now an alias");
        assert!(catalogue.get("rail").is_none(), "a shipped preset's ID");
        let files: Vec<_> = catalogue.problems.iter().map(|p| p.file.as_str()).collect();
        assert_eq!(files, ["notch.toml", "rail.toml"]);
    }

    #[test]
    fn an_empty_bar_list_loads_one_default_bar() {
        let folder = tempfile::tempdir().unwrap();
        write(folder.path(), "empty.toml", "type = 'bar'\nbars = []\n");
        let catalogue = load(folder.path());
        assert_eq!(
            catalogue.get("empty").unwrap().preset.bars,
            vec![Bar::default()]
        );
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
    fn the_bar_follows_settings_and_preset_changes() {
        assert!(touches_bar(Some("settings")));
        assert!(touches_bar(Some("presets")));
        assert!(touches_bar(None));
        assert!(!touches_bar(Some("tiling")));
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
