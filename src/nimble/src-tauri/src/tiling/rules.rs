use serde::{Deserialize, Serialize};

use crate::runtime::action::{AppId, Platform};

use super::Screen;
use super::animation::AnimationConfig;
use super::built_in::{BuiltInExclusions, WindowTraits};
use super::scrolling::{DisplayScrolling, Peek, PeekInput, ScrollingConfig};
use super::tree::{InnerGaps, Mode, Rect};
use super::zones::{ZoneLayout, ZoneSpacing, preset};

const DEFAULT_INNER: i32 = 8;

type DisplayDpi = std::collections::BTreeMap<String, u32>;

/// Each display's DPI by display ID. Only Windows reports one, so gaps keep
/// their pixel sizes on other systems.
#[cfg(not(test))]
static DISPLAY_DPI: std::sync::RwLock<DisplayDpi> = std::sync::RwLock::new(DisplayDpi::new());

// Tests run in parallel threads, so each keeps its own displays.
#[cfg(test)]
thread_local! {
    static DISPLAY_DPI: std::cell::RefCell<DisplayDpi> = const { std::cell::RefCell::new(DisplayDpi::new()) };
}

/// Remembers the displays' DPI after the display arrangement changes.
pub(crate) fn set_display_dpi(screens: &[super::Screen]) {
    let next: DisplayDpi = screens
        .iter()
        .filter_map(|screen| Some((screen.id.clone(), screen.dpi?)))
        .collect();
    #[cfg(not(test))]
    if let Ok(mut current) = DISPLAY_DPI.write() {
        *current = next;
    }
    #[cfg(test)]
    DISPLAY_DPI.with_borrow_mut(|current| *current = next);
}

fn display_dpi(id: &str) -> Option<u32> {
    #[cfg(not(test))]
    return DISPLAY_DPI.read().ok()?.get(id).copied();
    #[cfg(test)]
    DISPLAY_DPI.with_borrow(|current| current.get(id).copied())
}

/// A gap in logical pixels at a display's DPI, so a gap looks the same at
/// 100% and 200% scaling.
pub(crate) fn scaled_gap(gap: i32, dpi: u32) -> i32 {
    if dpi == 0 {
        return gap;
    }
    (i64::from(gap) * i64::from(dpi) / 96) as i32
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(
    untagged,
    deny_unknown_fields,
    expecting = "`inner` must be a whole number, or whole numbers for `horizontal` and `vertical`"
)]
pub enum InnerGapInput {
    All(i32),
    Axes {
        #[serde(skip_serializing_if = "Option::is_none")]
        horizontal: Option<i32>,
        #[serde(skip_serializing_if = "Option::is_none")]
        vertical: Option<i32>,
    },
}

impl InnerGapInput {
    fn resolve(self, fallback: InnerGaps) -> InnerGaps {
        match self {
            Self::All(gap) => InnerGaps::all(gap.max(0)),
            Self::Axes {
                horizontal,
                vertical,
            } => InnerGaps {
                horizontal: horizontal.unwrap_or(fallback.horizontal).max(0),
                vertical: vertical.unwrap_or(fallback.vertical).max(0),
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(from = "EdgesInput")]
pub struct Edges {
    pub top: i32,
    pub bottom: i32,
    pub left: i32,
    pub right: i32,
}

impl Edges {
    const fn all(value: i32) -> Self {
        Self {
            top: value,
            bottom: value,
            left: value,
            right: value,
        }
    }
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(
    untagged,
    expecting = "`outer` must be a whole number, or whole numbers for `top`, `bottom`, `left` and `right`"
)]
enum EdgesInput {
    All(i32),
    Each {
        #[serde(default)]
        top: i32,
        #[serde(default)]
        bottom: i32,
        #[serde(default)]
        left: i32,
        #[serde(default)]
        right: i32,
    },
}

impl From<EdgesInput> for Edges {
    fn from(input: EdgesInput) -> Self {
        match input {
            EdgesInput::All(value) => Self::all(value),
            EdgesInput::Each {
                top,
                bottom,
                left,
                right,
            } => Self {
                top,
                bottom,
                left,
                right,
            },
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default, from = "EdgeOverridesInput")]
pub struct EdgeOverrides {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bottom: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub right: Option<i32>,
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(
    untagged,
    expecting = "`outer` must be a whole number, or whole numbers for `top`, `bottom`, `left` and `right`"
)]
enum EdgeOverridesInput {
    All(i32),
    Each {
        top: Option<i32>,
        bottom: Option<i32>,
        left: Option<i32>,
        right: Option<i32>,
    },
}

impl From<EdgeOverridesInput> for EdgeOverrides {
    fn from(input: EdgeOverridesInput) -> Self {
        match input {
            EdgeOverridesInput::All(value) => Self {
                top: Some(value),
                bottom: Some(value),
                left: Some(value),
                right: Some(value),
            },
            EdgeOverridesInput::Each {
                top,
                bottom,
                left,
                right,
            } => Self {
                top,
                bottom,
                left,
                right,
            },
        }
    }
}

impl EdgeOverrides {
    pub fn is_empty(&self) -> bool {
        self.top.is_none() && self.bottom.is_none() && self.left.is_none() && self.right.is_none()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(default, rename_all = "camelCase")]
pub struct DisplayRule {
    pub id: Option<String>,
    pub name: Option<String>,
    pub inner: Option<InnerGapInput>,
    pub outer: EdgeOverrides,
    pub layout: Option<Mode>,
    pub zone_layout: Option<String>,
    pub scrolling: DisplayScrolling,
    pub main_and_stack: super::main_stack::DisplayMainAndStack,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default, rename_all = "camelCase")]
pub struct AppRule {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub platform: Option<Platform>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bundle_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exe: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aumid: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub desktop_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wm_class: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

pub type FloatRule = AppRule;

#[derive(Clone, Copy, Debug)]
pub struct AppRef<'a> {
    pub bundle_id: Option<&'a str>,
    pub app_ids: &'a [AppId],
    pub name: &'a str,
    pub traits: &'a WindowTraits,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum AppPlacementRule {
    UseWorkspaceLayout,
    FloatOnWorkspace,
    ExcludeFromManagement,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ReleaseState {
    Releasing,
    Blocked,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingExclusionRelease {
    pub bundle_id: String,
    pub app_name: String,
    pub workspace: String,
    pub state: ReleaseState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

fn non_empty(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

pub(super) fn strip_desktop(value: &str) -> &str {
    let trimmed = value.trim();
    trimmed.strip_suffix(".desktop").unwrap_or(trimmed)
}

pub(crate) fn same_name(one: &str, other: &str) -> bool {
    one.eq_ignore_ascii_case(other)
        || (!(one.is_ascii() && other.is_ascii()) && one.to_lowercase() == other.to_lowercase())
}

fn same_windows_exe(rule: &str, target: &str) -> bool {
    let rule = rule.trim();
    let target = target.trim();
    if rule.is_empty() || target.is_empty() {
        return false;
    }
    let eq_path = |a: &str, b: &str| {
        if !(a.is_ascii() && b.is_ascii()) {
            return same_name(&a.replace('/', "\\"), &b.replace('/', "\\"));
        }
        a.len() == b.len()
            && a.bytes().zip(b.bytes()).all(|(x, y)| {
                let norm = |byte: u8| {
                    if byte == b'/' {
                        b'\\'
                    } else {
                        byte.to_ascii_lowercase()
                    }
                };
                norm(x) == norm(y)
            })
    };
    if rule.bytes().any(|b| b == b'/' || b == b'\\') {
        eq_path(rule, target)
    } else {
        let target_name = target.rsplit(['\\', '/']).next().unwrap_or(target);
        same_name(rule, target) || same_name(rule, target_name)
    }
}

/// Whether the overlay app setting names this app. On macOS it holds an app
/// name or bundle ID; on Windows an executable or AUMID; on Linux a desktop
/// ID. The local IDs are compared the way float and exclude rules compare them.
pub fn names_overlay(overlay: &str, app: AppRef<'_>) -> bool {
    let overlay = overlay.trim();
    if overlay.is_empty() {
        return false;
    }
    (!app.name.trim().is_empty() && same_name(app.name.trim(), overlay))
        || app.bundle_id == Some(overlay)
        || app.app_ids.iter().any(|id| match id {
            AppId::BundleId { id } | AppId::Aumid { id } => id.trim() == overlay,
            AppId::Exe { path } => same_windows_exe(overlay, path),
            AppId::DesktopId { id } => strip_desktop(id) == strip_desktop(overlay),
        })
}

/// Which platforms' identity fields an app rule sets.
#[derive(Clone, Copy)]
struct IdentityGroups {
    macos: bool,
    windows: bool,
    linux: bool,
}

impl IdentityGroups {
    fn has(self, platform: Platform) -> bool {
        match platform {
            Platform::Macos => self.macos,
            Platform::Windows => self.windows,
            Platform::Linux => self.linux,
        }
    }

    fn count(self) -> usize {
        usize::from(self.macos) + usize::from(self.windows) + usize::from(self.linux)
    }
}

impl AppRule {
    fn identity_groups(&self) -> IdentityGroups {
        IdentityGroups {
            macos: self.bundle_id.is_some() || self.app_name.is_some(),
            windows: self.exe.is_some() || self.aumid.is_some(),
            linux: self.desktop_id.is_some() || self.wm_class.is_some(),
        }
    }

    fn identities(&self) -> impl Iterator<Item = &str> {
        [
            self.bundle_id.as_deref(),
            self.app_name.as_deref(),
            self.exe.as_deref(),
            self.aumid.as_deref(),
            self.desktop_id.as_deref(),
            self.wm_class.as_deref(),
        ]
        .into_iter()
        .flatten()
    }

    pub fn effective_platform(&self) -> Option<Platform> {
        if let Some(platform) = self.platform {
            return Some(platform);
        }
        let IdentityGroups {
            macos,
            windows,
            linux,
        } = self.identity_groups();
        match (macos, windows, linux) {
            (true, false, false) => Some(Platform::Macos),
            (false, true, false) => Some(Platform::Windows),
            (false, false, true) => Some(Platform::Linux),
            _ => None,
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.identities().any(|value| value.trim().is_empty()) {
            return Err("An app rule identity cannot be empty.".into());
        }
        let groups = self.identity_groups();
        if groups.count() == 0 {
            return Err("Each app rule needs an app identity.".into());
        }
        if groups.count() > 1 {
            return Err("Each app rule must match a single platform.".into());
        }
        if let Some(platform) = self.platform
            && !groups.has(platform)
        {
            return Err(
                "An app rule can only use identity fields for its declared platform.".into(),
            );
        }
        Ok(())
    }

    /// Whether the rule sets only this platform's identity fields, none of
    /// them empty, and declares no other platform.
    fn usable_for(&self, platform: Platform) -> bool {
        let groups = self.identity_groups();
        groups.has(platform)
            && groups.count() == 1
            && self.platform.is_none_or(|declared| declared == platform)
            && self.identities().all(|value| !value.trim().is_empty())
    }

    pub fn matches_macos(&self, bundle_id: Option<&str>, app_name: &str) -> bool {
        if !self.usable_for(Platform::Macos) {
            return false;
        }
        let app_name = app_name.trim();
        non_empty(self.bundle_id.as_deref())
            .is_some_and(|id| bundle_id.is_some_and(|candidate| candidate == id))
            || non_empty(self.app_name.as_deref())
                .is_some_and(|name| !app_name.is_empty() && same_name(name, app_name))
    }

    pub fn matches_windows(&self, exe: Option<&str>, aumid: Option<&str>) -> bool {
        if !self.usable_for(Platform::Windows) {
            return false;
        }
        non_empty(self.exe.as_deref())
            .is_some_and(|rule| exe.is_some_and(|candidate| same_windows_exe(rule, candidate)))
            || non_empty(self.aumid.as_deref())
                .is_some_and(|rule| aumid.is_some_and(|candidate| candidate.trim() == rule))
    }

    pub fn matches_linux(&self, desktop_id: Option<&str>, wm_class: Option<&str>) -> bool {
        if !self.usable_for(Platform::Linux) {
            return false;
        }
        non_empty(self.desktop_id.as_deref()).is_some_and(|rule| {
            desktop_id.is_some_and(|candidate| strip_desktop(candidate) == strip_desktop(rule))
        }) || non_empty(self.wm_class.as_deref())
            .is_some_and(|rule| wm_class.is_some_and(|candidate| candidate.trim() == rule))
    }

    pub fn matches(&self, app: AppRef<'_>) -> bool {
        if app.app_ids.is_empty() {
            // An X11 window started without a desktop entry carries only its
            // `WM_CLASS`, as its name.
            return self.matches_macos(app.bundle_id, app.name)
                || (cfg!(target_os = "linux") && self.matches_linux(None, Some(app.name)));
        }
        app.app_ids.iter().any(|id| match id {
            AppId::BundleId { id } => self.matches_macos(Some(id), app.name),
            AppId::Exe { path } => self.matches_windows(Some(path), None),
            AppId::Aumid { id } => self.matches_windows(None, Some(id)),
            AppId::DesktopId { id } => self.matches_linux(Some(id), Some(id)),
        })
    }

    pub fn matches_app(
        &self,
        platform: Platform,
        app: &AppId,
        app_name: Option<&str>,
        wm_class: Option<&str>,
    ) -> bool {
        if self.effective_platform() != Some(platform) {
            return false;
        }
        match (platform, app) {
            (Platform::Macos, AppId::BundleId { id }) => {
                self.matches_macos(Some(id.as_str()), app_name.unwrap_or(""))
            }
            (Platform::Windows, AppId::Exe { path }) => {
                self.matches_windows(Some(path.as_str()), None)
            }
            (Platform::Windows, AppId::Aumid { id }) => {
                self.matches_windows(None, Some(id.as_str()))
            }
            (Platform::Linux, AppId::DesktopId { id }) => {
                self.matches_linux(Some(id.as_str()), wm_class)
            }
            _ => false,
        }
    }
}

/// The kind of window a `[[tiling.rules]]` entry can name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum WindowKind {
    Normal,
    Dialog,
    FixedSize,
}

/// What a `[[tiling.rules]]` entry does with the windows it matches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Manage {
    Float,
    Tile,
    Exclude,
}

/// Which new windows a rule's `workspace` sends: every one, or only the
/// app's first.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum NewWindows {
    #[default]
    Every,
    First,
}

/// Where and at what size a new window opens, each setting taken from the
/// most specific rule that sets it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Placement {
    pub workspace: Option<String>,
    pub windows: NewWindows,
    pub width: Option<u8>,
    pub height: Option<u8>,
    pub min_width: Option<u32>,
    pub min_height: Option<u32>,
}

impl Placement {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The starting size in display pixels for a floating window, centred
    /// in `area`.
    pub fn floating_frame(&self, area: Rect) -> Option<Rect> {
        if self.width.is_none() && self.height.is_none() {
            return None;
        }
        let scale = |percent: Option<u8>, length: i32, fallback: i32| {
            percent.map_or(fallback, |percent| {
                (i64::from(length) * i64::from(percent) / 100) as i32
            })
        };
        let width = scale(self.width, area.width, area.width / 2);
        let height = scale(self.height, area.height, area.height / 2);
        Some(Rect {
            x: area.x + (area.width - width) / 2,
            y: area.y + (area.height - height) / 2,
            width,
            height,
        })
    }

    /// The share of the display a Scrolling column takes, from `width`.
    pub fn column_share(&self) -> Option<f64> {
        self.width.map(|percent| f64::from(percent) / 100.0)
    }
}

/// A compiled `titleRegex`. Two are equal when their patterns are.
#[derive(Clone, Debug)]
pub struct TitlePattern(regex::Regex);

impl PartialEq for TitlePattern {
    fn eq(&self, other: &Self) -> bool {
        self.0.as_str() == other.0.as_str()
    }
}

impl Eq for TitlePattern {}

const APP_KEYS: [&str; 8] = [
    "platform",
    "bundleId",
    "appName",
    "exe",
    "aumid",
    "desktopId",
    "wmClass",
    "label",
];

const WINDOW_KEYS: [&str; 10] = [
    "title",
    "titleRegex",
    "kind",
    "manage",
    "workspace",
    "windows",
    "width",
    "height",
    "minWidth",
    "minHeight",
];

fn known_keys(entry: &serde_json::Value, known: &[&str]) -> Result<(), String> {
    let unknown = entry
        .as_object()
        .and_then(|rule| rule.keys().find(|key| !known.contains(&key.as_str())));
    match unknown {
        Some(key) => Err(format!(
            "`{key}` is not a key this rule knows. Check its spelling."
        )),
        None => Ok(()),
    }
}

/// A `[[tiling.rules]]` entry: an optional app, title, title pattern and
/// kind, and what to do with the windows that match all of them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct WindowRule {
    #[serde(flatten)]
    pub app: AppRule,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_regex: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<WindowKind>,
    pub manage: Manage,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub windows: Option<NewWindows>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 10, max = 100))]
    pub width: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 10, max = 100))]
    pub height: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_height: Option<u32>,
    #[serde(skip)]
    #[schemars(skip)]
    pattern: Option<TitlePattern>,
}

impl WindowRule {
    pub fn new(app: AppRule, manage: Manage) -> Self {
        Self {
            app,
            title: None,
            title_regex: None,
            kind: None,
            manage,
            workspace: None,
            windows: None,
            width: None,
            height: None,
            min_width: None,
            min_height: None,
            pattern: None,
        }
    }

    fn names_app(&self) -> bool {
        self.app.identities().next().is_some()
    }

    fn names_title(&self) -> bool {
        self.title.is_some() || self.title_regex.is_some()
    }

    /// Checks the rule and compiles its title pattern.
    pub fn prepare(mut self) -> Result<Self, String> {
        if self.names_app() {
            self.app.validate()?;
        }
        if let Some(title) = &self.title
            && title.trim().is_empty()
        {
            return Err("`title` cannot be empty.".into());
        }
        if let Some(pattern) = &self.title_regex {
            if pattern.is_empty() {
                return Err("`titleRegex` cannot be empty.".into());
            }
            let compiled = regex::Regex::new(pattern)
                .map_err(|error| format!("`titleRegex` is not a valid pattern: {error}"))?;
            self.pattern = Some(TitlePattern(compiled));
        }
        for (key, percent) in [("width", self.width), ("height", self.height)] {
            if percent.is_some_and(|percent| !(10..=100).contains(&percent)) {
                return Err(format!(
                    "`{key}` must be between 10 and 100 percent of the display."
                ));
            }
        }
        if let Some(workspace) = &self.workspace
            && workspace.trim().is_empty()
        {
            return Err("`workspace` cannot be empty.".into());
        }
        if self.windows.is_some() && self.workspace.is_none() {
            return Err("`windows` needs a `workspace` to send them to.".into());
        }
        if !self.names_app() && !self.names_title() && self.kind.is_none() {
            return Err("Each rule needs an app, `title`, `titleRegex` or `kind` to match.".into());
        }
        Ok(self)
    }

    /// A title rule beats a kind rule, which beats an app-only rule.
    fn specificity(&self) -> u8 {
        if self.names_title() {
            2
        } else if self.kind.is_some() {
            1
        } else {
            0
        }
    }

    fn matches_platform(&self) -> bool {
        self.app
            .platform
            .is_none_or(|platform| platform == Platform::current())
    }

    fn matches_window(&self, traits: &WindowTraits) -> bool {
        let title = traits.title.as_str();
        self.title.as_deref().is_none_or(|wanted| {
            let needle = wanted.trim();
            if needle.is_empty() {
                return true;
            }
            if title.is_ascii() && needle.is_ascii() {
                title
                    .as_bytes()
                    .windows(needle.len())
                    .any(|window| window.eq_ignore_ascii_case(needle.as_bytes()))
            } else {
                title.to_lowercase().contains(&needle.to_lowercase())
            }
        }) && (self.title_regex.is_none()
            || self
                .pattern
                .as_ref()
                .is_some_and(|pattern| pattern.0.is_match(title)))
            && self.kind.is_none_or(|kind| match kind {
                WindowKind::Normal => !traits.fixed_size && !traits.dialog,
                WindowKind::Dialog => traits.dialog,
                WindowKind::FixedSize => traits.fixed_size,
            })
    }

    pub fn matches(&self, app: AppRef<'_>) -> bool {
        (if self.names_app() {
            self.app.matches(app)
        } else {
            self.matches_platform()
        }) && self.matches_window(app.traits)
    }

    /// Whether this app-only rule matches, for checks that know only the app.
    fn matches_app_only(&self, matches: impl Fn(&AppRule) -> bool) -> bool {
        self.specificity() == 0 && self.names_app() && matches(&self.app)
    }
}

/// The `[[tiling.rules]]` entries that name a title or kind: the only rules
/// that can bring in a dialog, which each system otherwise leaves alone.
/// Each system's window list holds a copy, so it lists a dialog only when one
/// of these floats it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DialogRules(Vec<WindowRule>);

impl DialogRules {
    fn of(config: &TilingConfig) -> impl Iterator<Item = &WindowRule> {
        config.rules.iter().filter(|rule| rule.specificity() > 0)
    }

    pub fn from_config(config: &TilingConfig) -> Self {
        Self(Self::of(config).cloned().collect())
    }

    /// Whether these are the rules `config` holds, without copying them.
    pub fn same_as(&self, config: &TilingConfig) -> bool {
        self.0.iter().eq(Self::of(config))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether the most specific title or kind rule matching this dialog
    /// floats it.
    pub fn floats(&self, app: AppRef<'_>) -> bool {
        decide(
            self.0
                .iter()
                .filter(|rule| rule.matches(app))
                .map(|rule| (rule.specificity(), rule.manage)),
        ) == Some(Manage::Float)
    }
}

/// Picks what the most specific matching rule says. Among equally specific
/// rules, exclude beats the others, and otherwise the first listed wins.
fn decide(matching: impl Iterator<Item = (u8, Manage)>) -> Option<Manage> {
    let mut best: Option<(u8, Manage)> = None;
    for (rank, manage) in matching {
        best = match best {
            Some((held, _)) if rank > held => Some((rank, manage)),
            Some((held, Manage::Exclude)) if rank == held => best,
            Some((held, _)) if rank == held && manage == Manage::Exclude => Some((rank, manage)),
            Some(_) => best,
            None => Some((rank, manage)),
        };
    }
    best.map(|(_, manage)| manage)
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(
    untagged,
    expecting = "a key or gesture needs a command in quotes, or `{ run = \"…\" }`"
)]
pub enum ShortcutValue {
    Command(String),
    Run(RunCommand),
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RunCommand {
    pub run: String,
}

impl From<&str> for ShortcutValue {
    fn from(command: &str) -> Self {
        Self::Command(command.to_owned())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct ShortcutConfig {
    pub direct: std::collections::BTreeMap<String, ShortcutValue>,
    pub service: std::collections::BTreeMap<String, String>,
    pub workspace_layer: crate::leader::workspace_layer::WorkspaceLayer,
}

impl ShortcutConfig {
    fn validate_workspace_layer(&self) -> Result<(), String> {
        let layer = &self.workspace_layer;
        layer.validate()?;
        if layer.items.is_empty() {
            return Ok(());
        }
        let used = self
            .direct
            .keys()
            .filter_map(|key| crate::leader::shortcut::parse(key).ok())
            .map(|key| key.id())
            .collect::<std::collections::BTreeSet<_>>();
        for item in &layer.items {
            let key = layer.shortcut(item.key())?;
            if used.contains(&key.id()) {
                return Err(format!(
                    "{key} is already a direct shortcut. Pick another Workspace shortcut."
                ));
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct HookConfig {
    #[serde(rename = "workspaceChanged", alias = "deskChanged")]
    pub desk_changed: Option<String>,
    pub focus_changed: Option<String>,
}

use crate::runtime::known_displays::{KnownDisplay, display_label};

pub fn named_display<'a, T>(
    wanted: &str,
    displays: &'a [T],
    name: impl Fn(&T) -> &str,
) -> Option<&'a T> {
    let wanted = display_label(wanted);
    if wanted.is_empty() {
        return None;
    }
    let mut exact: Option<&'a T> = None;
    let mut exact_many = false;
    let mut partial: Option<&'a T> = None;
    let mut partial_many = false;
    for display in displays {
        let label = display_label(name(display));
        if label == wanted {
            if exact.is_some() {
                exact_many = true;
            } else {
                exact = Some(display);
            }
        } else if exact.is_none() && !partial_many && label.contains(&wanted) {
            if partial.is_some() {
                partial_many = true;
            } else {
                partial = Some(display);
            }
        }
    }
    if exact.is_some() {
        (!exact_many).then_some(exact).flatten()
    } else if !partial_many {
        partial
    } else {
        None
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(default, rename_all = "camelCase")]
pub struct TilingConfig {
    pub inner: InnerGapInput,
    pub outer: Edges,
    pub layout: Mode,
    #[schemars(length(min = 1))]
    pub cycle_layouts: Vec<Mode>,
    pub zone_layout: Option<String>,
    pub zone_layouts: Vec<ZoneLayout>,
    pub zone_drag_modifier: super::zones::DragModifier,
    pub desktop_zone_drag_modifier: super::zones::DesktopDragModifier,
    pub pointer: super::pointer::PointerConfig,
    pub gestures: std::collections::BTreeMap<String, ShortcutValue>,
    pub accordion_padding: i32,
    pub scrolling: ScrollingConfig,
    pub main_and_stack: super::main_stack::MainAndStackConfig,
    pub animation: AnimationConfig,
    pub displays: Vec<DisplayRule>,
    pub float: Vec<AppRule>,
    pub exclude: Vec<AppRule>,
    pub rules: Vec<WindowRule>,
    /// Whether an app opened again opens its window on the Workspace its
    /// closed window was on.
    pub return_reopened_apps: bool,
    pub built_in_exclusions: BuiltInExclusions,
    pub shortcuts: ShortcutConfig,
    pub hooks: HookConfig,
    #[serde(skip)]
    #[schemars(skip)]
    pub problems: Vec<String>,
}

impl Default for TilingConfig {
    fn default() -> Self {
        Self {
            inner: InnerGapInput::All(DEFAULT_INNER),
            outer: Edges::all(10),
            layout: Mode::Tiles,
            cycle_layouts: Mode::CYCLE.to_vec(),
            zone_layout: None,
            zone_layouts: Vec::new(),
            zone_drag_modifier: super::zones::DragModifier::default(),
            desktop_zone_drag_modifier: super::zones::DesktopDragModifier::default(),
            pointer: super::pointer::PointerConfig::default(),
            gestures: std::collections::BTreeMap::new(),
            accordion_padding: 30,
            scrolling: ScrollingConfig::default(),
            main_and_stack: super::main_stack::MainAndStackConfig::default(),
            animation: AnimationConfig::default(),
            displays: Vec::new(),
            float: Vec::new(),
            exclude: Vec::new(),
            rules: Vec::new(),
            return_reopened_apps: true,
            built_in_exclusions: BuiltInExclusions::default(),
            shortcuts: ShortcutConfig::default(),
            hooks: HookConfig::default(),
            problems: Vec::new(),
        }
    }
}

type ParsedNamespace = (serde_json::Value, Result<TilingConfig, String>);

static PARSED: std::sync::Mutex<Option<ParsedNamespace>> = std::sync::Mutex::new(None);

impl TilingConfig {
    pub fn from_namespace(value: Option<&serde_json::Value>) -> Result<Self, String> {
        let Some(value) = value else {
            return Ok(Self::default());
        };
        if let Some((_, parsed)) = PARSED
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .as_ref()
            .filter(|(held, _)| held == value)
        {
            return parsed.clone();
        }
        let parsed = Self::parse(value);
        *PARSED.lock().unwrap_or_else(|p| p.into_inner()) = Some((value.clone(), parsed.clone()));
        parsed
    }

    fn parse(value: &serde_json::Value) -> Result<Self, String> {
        let mut value = value.clone();
        let mut problems = Vec::new();
        let mut tables = Vec::new();
        for table in ["float", "exclude"] {
            let mut rules = Vec::new();
            let raw = value
                .as_object_mut()
                .and_then(|object| object.remove(table));
            match raw {
                None => {}
                Some(serde_json::Value::Array(entries)) => {
                    for (index, entry) in entries.into_iter().enumerate() {
                        let number = index + 1;
                        match known_keys(&entry, &APP_KEYS).and_then(|()| {
                            serde_json::from_value::<AppRule>(entry)
                                .map_err(|error| error.to_string())
                        }) {
                            Ok(rule) => {
                                if let Err(error) = rule.validate() {
                                    problems.push(format!("[[{table}]] rule {number}: {error}"));
                                }
                                rules.push(rule);
                            }
                            Err(error) => {
                                problems.push(format!("[[{table}]] rule {number}: {error}"));
                            }
                        }
                    }
                }
                Some(_) => problems.push(format!("`{table}` must be a list of [[{table}]] rules.")),
            }
            tables.push(rules);
        }
        let mut window_rules = Vec::new();
        match value
            .as_object_mut()
            .and_then(|object| object.remove("rules"))
        {
            None => {}
            Some(serde_json::Value::Array(entries)) => {
                for (index, entry) in entries.into_iter().enumerate() {
                    let number = index + 1;
                    match known_keys(&entry, &[&APP_KEYS[..], &WINDOW_KEYS[..]].concat())
                        .and_then(|()| {
                            serde_json::from_value::<WindowRule>(entry)
                                .map_err(|error| error.to_string())
                        })
                        .and_then(WindowRule::prepare)
                    {
                        Ok(rule) => window_rules.push(rule),
                        Err(error) => problems.push(format!("[[rules]] rule {number}: {error}")),
                    }
                }
            }
            Some(_) => problems.push("`rules` must be a list of [[rules]] rules.".into()),
        }
        let mut config: Self = serde_json::from_value(value)
            .map_err(|error| format!("The tiling settings are not valid: {error}"))?;
        ZoneLayout::validate_all(&config.zone_layouts)?;
        if config.cycle_layouts.is_empty() {
            return Err("`cycleLayouts` needs at least one layout.".into());
        }
        config.exclude = tables.pop().unwrap_or_default();
        config.float = tables.pop().unwrap_or_default();
        config.rules = window_rules;
        problems.extend(super::gestures::problems(&config.gestures));
        config.problems = problems;
        config.shortcuts.validate_workspace_layer()?;
        Ok(config)
    }

    pub fn rule_problems(&self) -> Vec<String> {
        self.problems.clone()
    }

    /// A problem for each rule that sends windows to a Workspace that does
    /// not exist. Their windows are placed as if the rule had no `workspace`.
    pub fn workspace_problems(&self, workspaces: &[&str]) -> Vec<String> {
        self.rules
            .iter()
            .enumerate()
            .filter_map(|(index, rule)| {
                let wanted = rule.workspace.as_deref()?;
                (!workspaces.contains(&wanted)).then(|| {
                    format!(
                        "[[rules]] rule {}: there is no Workspace with the ID `{wanted}`.",
                        index + 1
                    )
                })
            })
            .collect()
    }

    /// Where and at what size a new window opens. Each setting comes from
    /// the most specific matching rule that sets it, the first listed among
    /// equals. A `workspace` not in `workspaces` is ignored. Excluded windows
    /// get no placement.
    pub fn placement_for(&self, app: AppRef<'_>, workspaces: &[&str]) -> Placement {
        if self.excludes(app) {
            return Placement::default();
        }
        let mut matching: Vec<&WindowRule> =
            self.rules.iter().filter(|rule| rule.matches(app)).collect();
        matching.sort_by_key(|rule| std::cmp::Reverse(rule.specificity()));
        let pick = |get: &dyn Fn(&WindowRule) -> bool| matching.iter().find(|rule| get(rule));
        let sending = pick(&|rule| {
            rule.workspace
                .as_deref()
                .is_some_and(|wanted| workspaces.contains(&wanted))
        });
        Placement {
            workspace: sending.and_then(|rule| rule.workspace.clone()),
            windows: sending.and_then(|rule| rule.windows).unwrap_or_default(),
            width: pick(&|rule| rule.width.is_some()).and_then(|rule| rule.width),
            height: pick(&|rule| rule.height.is_some()).and_then(|rule| rule.height),
            min_width: pick(&|rule| rule.min_width.is_some()).and_then(|rule| rule.min_width),
            min_height: pick(&|rule| rule.min_height.is_some()).and_then(|rule| rule.min_height),
        }
    }

    /// Plain words for each rule that matches a window, most specific first,
    /// so **New rule from this window** can say what placed it.
    pub fn describe_matches(&self, app: AppRef<'_>) -> Vec<String> {
        let mut matching: Vec<(usize, &WindowRule)> = self
            .rules
            .iter()
            .enumerate()
            .filter(|(_, rule)| rule.matches(app))
            .collect();
        matching.sort_by_key(|(_, rule)| std::cmp::Reverse(rule.specificity()));
        let mut found: Vec<String> = matching
            .into_iter()
            .map(|(index, rule)| {
                let mut parts = vec![
                    match rule.manage {
                        Manage::Float => "floats it",
                        Manage::Tile => "tiles it",
                        Manage::Exclude => "excludes it",
                    }
                    .to_owned(),
                ];
                if let Some(workspace) = &rule.workspace {
                    parts.push(format!("sends it to Workspace `{workspace}`"));
                }
                if let (Some(width), Some(height)) = (rule.width, rule.height) {
                    parts.push(format!("sizes it to {width}% by {height}%"));
                } else if let Some(width) = rule.width {
                    parts.push(format!("makes it {width}% wide"));
                } else if let Some(height) = rule.height {
                    parts.push(format!("makes it {height}% high"));
                }
                if rule.min_width.is_some() || rule.min_height.is_some() {
                    parts.push("keeps a minimum size".into());
                }
                format!("[[tiling.rules]] rule {}: {}", index + 1, parts.join(", "))
            })
            .collect();
        if self.float.iter().any(|rule| rule.matches(app)) {
            found.push("[[tiling.float]]: floats it".into());
        }
        if self.exclude.iter().any(|rule| rule.matches(app)) {
            found.push("[[tiling.exclude]]: excludes it".into());
        }
        if found.is_empty() && self.excludes_by_default(app) {
            found.push("Nimble leaves this kind of window alone by default".into());
        }
        found
    }

    pub fn excludes(&self, app: AppRef<'_>) -> bool {
        self.excludes_by_rule(app) || self.excludes_by_default(app)
    }

    /// What the most specific rule matching this window says: the
    /// `[[rules]]` entries first, then the old `[[float]]` and `[[exclude]]`
    /// tables as app-only rules.
    #[inline]
    pub fn rule_for(&self, app: AppRef<'_>) -> Option<Manage> {
        if self.rules.is_empty() && self.float.is_empty() && self.exclude.is_empty() {
            return None;
        }
        self.matching_rule(app)
    }

    fn matching_rule(&self, app: AppRef<'_>) -> Option<Manage> {
        decide(
            self.rules
                .iter()
                .filter(|rule| rule.matches(app))
                .map(|rule| (rule.specificity(), rule.manage))
                .chain(
                    self.float
                        .iter()
                        .filter(|rule| rule.matches(app))
                        .map(|_| (0, Manage::Float)),
                )
                .chain(
                    self.exclude
                        .iter()
                        .filter(|rule| rule.matches(app))
                        .map(|_| (0, Manage::Exclude)),
                ),
        )
    }

    /// What the app-only rules say about an app known only by its IDs.
    fn app_rule_for(&self, matches: impl Fn(&AppRule) -> bool) -> Option<Manage> {
        decide(
            self.rules
                .iter()
                .filter(|rule| rule.matches_app_only(&matches))
                .map(|rule| (0, rule.manage))
                .chain(
                    self.float
                        .iter()
                        .filter(|rule| matches(rule))
                        .map(|_| (0, Manage::Float)),
                )
                .chain(
                    self.exclude
                        .iter()
                        .filter(|rule| matches(rule))
                        .map(|_| (0, Manage::Exclude)),
                ),
        )
    }

    /// The app-only rules that float or exclude, old tables first, for the
    /// App rules page.
    pub fn app_rules(&self, manage: Manage) -> Vec<AppRule> {
        let old = match manage {
            Manage::Float => &self.float,
            Manage::Exclude => &self.exclude,
            Manage::Tile => return Vec::new(),
        };
        old.iter()
            .cloned()
            .chain(
                self.rules
                    .iter()
                    .filter(|rule| rule.manage == manage && rule.specificity() == 0)
                    .filter(|rule| rule.names_app())
                    .map(|rule| rule.app.clone()),
            )
            .collect()
    }

    /// How many `[[rules]]` entries for this system the App rules page does
    /// not list: those that only place windows, and those for some of an
    /// app's windows.
    pub fn unlisted_rules(&self) -> usize {
        self.rules
            .iter()
            .filter(|rule| rule.manage == Manage::Tile || rule.specificity() > 0)
            .filter(|rule| {
                rule.app
                    .effective_platform()
                    .is_none_or(|platform| platform == Platform::current())
            })
            .count()
    }

    pub fn excludes_by_rule(&self, app: AppRef<'_>) -> bool {
        self.rule_for(app) == Some(Manage::Exclude)
    }

    fn excludes_by_default(&self, app: AppRef<'_>) -> bool {
        (self.built_in_exclusions.matches(app)
            && !matches!(self.rule_for(app), Some(Manage::Float | Manage::Tile)))
            || self.leaves_dialog(app)
    }

    /// Whether the most specific title or kind rule matching this dialog
    /// floats it on its Workspace.
    pub fn floats_dialog(&self, app: AppRef<'_>) -> bool {
        decide(
            DialogRules::of(self)
                .filter(|rule| rule.matches(app))
                .map(|rule| (rule.specificity(), rule.manage)),
        ) == Some(Manage::Float)
    }

    /// Dialogs are left alone unless a float rule matches them. A dialog
    /// still listed without one, such as one Nimble hid before its rule was
    /// removed, is released like an excluded window. Windows lists its
    /// unowned standard dialogs as normal windows, so they keep tiling there.
    fn leaves_dialog(&self, app: AppRef<'_>) -> bool {
        app.traits.dialog && Platform::current() != Platform::Windows && !self.floats_dialog(app)
    }

    pub fn excludes_beside_overlay(&self, app: AppRef<'_>, overlay: &str) -> bool {
        self.excludes_by_rule(app)
            || (self.excludes_by_default(app) && !names_overlay(overlay, app))
    }

    pub fn same_exclusions(&self, other: &Self) -> bool {
        self.exclude == other.exclude
            && self.rules == other.rules
            && self.built_in_exclusions == other.built_in_exclusions
    }

    pub fn floats_app(&self, app: AppRef<'_>) -> bool {
        !self.excludes(app) && self.floats_by_rule(app)
    }

    /// Whether the most specific matching rule floats the window.
    pub fn floats_by_rule(&self, app: AppRef<'_>) -> bool {
        self.rule_for(app) == Some(Manage::Float)
    }

    pub fn excludes_macos(&self, bundle_id: Option<&str>, app_name: &str) -> bool {
        self.app_rule_for(|rule| rule.matches_macos(bundle_id, app_name)) == Some(Manage::Exclude)
    }

    pub fn excludes_windows(&self, exe: Option<&str>, aumid: Option<&str>) -> bool {
        self.app_rule_for(|rule| rule.matches_windows(exe, aumid)) == Some(Manage::Exclude)
    }

    pub fn excludes_linux(&self, desktop_id: Option<&str>, wm_class: Option<&str>) -> bool {
        self.app_rule_for(|rule| rule.matches_linux(desktop_id, wm_class)) == Some(Manage::Exclude)
    }

    pub fn excludes_app(
        &self,
        platform: Platform,
        app: &AppId,
        app_name: Option<&str>,
        wm_class: Option<&str>,
    ) -> bool {
        self.app_rule_for(|rule| rule.matches_app(platform, app, app_name, wm_class))
            == Some(Manage::Exclude)
    }

    pub fn floats(&self, bundle_id: Option<&str>, app_name: &str) -> bool {
        self.app_rule_for(|rule| rule.matches_macos(bundle_id, app_name)) == Some(Manage::Float)
    }

    pub fn placement_rule_macos(
        &self,
        bundle_id: Option<&str>,
        app_name: &str,
    ) -> AppPlacementRule {
        if self.excludes_macos(bundle_id, app_name) {
            AppPlacementRule::ExcludeFromManagement
        } else if self.floats(bundle_id, app_name) {
            AppPlacementRule::FloatOnWorkspace
        } else {
            AppPlacementRule::UseWorkspaceLayout
        }
    }

    /// Points a rule saved under a display's former name at that display,
    /// unless the display already has a rule of its own.
    pub fn with_former_names(mut self, screens: &[Screen]) -> Self {
        for screen in screens {
            let Some(former) = screen.former_name.as_deref().map(display_label) else {
                continue;
            };
            let name = display_label(&screen.name);
            let named = |rule: &DisplayRule, label: &str| {
                rule.id.is_none()
                    && rule.name.as_deref().map(display_label).as_deref() == Some(label)
            };
            if self
                .displays
                .iter()
                .any(|rule| rule.id.as_deref() == Some(&screen.id) || named(rule, &name))
            {
                continue;
            }
            if let Some(rule) = self.displays.iter_mut().find(|rule| named(rule, &former)) {
                rule.id = Some(screen.id.clone());
            }
        }
        self
    }

    pub fn with_other_ids(mut self, screens: &[Screen], known: &[KnownDisplay]) -> Self {
        for screen in screens {
            let has_rule = |rule: &DisplayRule| rule.id.as_deref() == Some(&screen.id);
            if self.displays.iter().any(has_rule) {
                continue;
            }
            let Some(display) = known.iter().find(|display| display.has_id(&screen.id)) else {
                continue;
            };
            if let Some(rule) = self
                .displays
                .iter_mut()
                .find(|rule| rule.id.as_deref().is_some_and(|id| display.has_id(id)))
            {
                rule.id = Some(screen.id.clone());
            }
        }
        self
    }

    pub fn with_display_names(mut self, names: &[&str]) -> Self {
        let exact: Vec<String> = self
            .displays
            .iter()
            .filter(|rule| rule.id.is_none())
            .filter_map(|rule| rule.name.as_deref().map(display_label))
            .filter(|wanted| names.iter().any(|n| display_label(n) == *wanted))
            .collect();
        self.displays.retain_mut(|rule| {
            if rule.id.is_some() {
                return true;
            }
            let Some(wanted) = &rule.name else {
                return false;
            };
            let Some(found) = named_display(wanted, names, |n| n) else {
                return false;
            };
            let label = display_label(found);
            if label != display_label(wanted) && exact.contains(&label) {
                return false;
            }
            rule.name = Some(label);
            true
        });
        self
    }

    fn rule(&self, id: &str, name: &str) -> Option<&DisplayRule> {
        if self.displays.is_empty() {
            return None;
        }
        self.displays
            .iter()
            .find(|rule| rule.id.as_deref() == Some(id))
            .or_else(|| {
                let name = display_label(name);
                if name.is_empty() {
                    return None;
                }
                self.displays.iter().find(|rule| {
                    rule.id.is_none()
                        && rule
                            .name
                            .as_deref()
                            .is_some_and(|n| display_label(n) == name)
                })
            })
    }

    pub fn layout_for(&self, id: &str, name: &str) -> Mode {
        self.rule(id, name)
            .and_then(|rule| rule.layout)
            .unwrap_or(self.layout)
    }

    pub(super) fn own_layout(&self, id: &str, name: &str) -> Option<Mode> {
        self.rule(id, name).and_then(|rule| rule.layout)
    }

    pub fn next_layout(&self, current: Mode) -> Mode {
        let order = Mode::ALL;
        let at = order.iter().position(|mode| *mode == current).unwrap_or(0);
        (1..=order.len())
            .map(|step| order[(at + step) % order.len()])
            .find(|mode| self.cycle_layouts.contains(mode))
            .unwrap_or(current)
    }

    /// The Main and stack settings for a display, with its own side and size.
    pub fn main_and_stack_for(
        &self,
        id: &str,
        name: &str,
    ) -> super::main_stack::MainAndStackConfig {
        let mut settings = self.main_and_stack.clone();
        if let Some(rule) = self.rule(id, name) {
            settings.side = rule.main_and_stack.side.unwrap_or(settings.side);
            settings.size = rule.main_and_stack.size.unwrap_or(settings.size);
        }
        settings.size = settings
            .size
            .clamp(super::main_stack::LEAST_SIZE, super::main_stack::MOST_SIZE);
        settings
    }

    pub fn peek_for(&self, id: &str, name: &str) -> Peek {
        self.scrolling
            .peek_for(self.rule(id, name).and_then(|rule| rule.scrolling.peek))
    }

    pub(super) fn display_peeks(
        &self,
    ) -> impl Iterator<Item = (Option<&str>, Option<&str>, PeekInput)> {
        self.displays.iter().filter_map(|rule| {
            Some((
                rule.id.as_deref(),
                rule.name.as_deref(),
                rule.scrolling.peek?,
            ))
        })
    }

    pub fn zone_layout_id(&self, id: &str, name: &str) -> Option<&str> {
        self.rule(id, name)
            .and_then(|rule| rule.zone_layout.as_deref())
    }

    pub fn zones_by_id(&self, id: &str) -> Option<ZoneLayout> {
        preset(id).or_else(|| {
            self.zone_layouts
                .iter()
                .find(|layout| layout.id == id)
                .cloned()
        })
    }

    /// The display rules that set a layout, so adding or editing a gap-only rule never retiles.
    pub fn display_layouts(&self) -> Vec<(Option<&str>, Option<&str>, Mode)> {
        self.displays
            .iter()
            .filter_map(|rule| Some((rule.id.as_deref(), rule.name.as_deref(), rule.layout?)))
            .collect()
    }

    pub fn inner_for(&self, id: &str, name: &str) -> InnerGaps {
        self.spaced_inner(id, name, None)
    }

    pub fn spaced_inner(&self, id: &str, name: &str, spacing: Option<&ZoneSpacing>) -> InnerGaps {
        let global = self.inner.resolve(InnerGaps::all(DEFAULT_INNER));
        let gaps = self
            .rule(id, name)
            .and_then(|rule| rule.inner)
            .map_or(global, |inner| inner.resolve(global));
        let gaps = spacing
            .and_then(|spacing| spacing.inner)
            .map_or(gaps, |inner| inner.resolve(gaps));
        match display_dpi(id) {
            Some(dpi) => InnerGaps {
                horizontal: scaled_gap(gaps.horizontal, dpi),
                vertical: scaled_gap(gaps.vertical, dpi),
            },
            None => gaps,
        }
    }

    pub fn tiling_area(&self, id: &str, name: &str, visible: Rect) -> Rect {
        self.spaced_area(id, name, visible, None)
    }

    pub fn spaced_area(
        &self,
        id: &str,
        name: &str,
        visible: Rect,
        spacing: Option<&ZoneSpacing>,
    ) -> Rect {
        let visible = crate::bar::available_area(id, visible);
        let overrides = self.rule(id, name).map(|rule| &rule.outer);
        let own = spacing.map(|spacing| &spacing.outer);
        let dpi = display_dpi(id);
        let pick = |side: fn(&EdgeOverrides) -> Option<i32>, default: i32| {
            let gap = own
                .and_then(side)
                .or_else(|| overrides.and_then(side))
                .unwrap_or(default)
                .max(0);
            dpi.map_or(gap, |dpi| scaled_gap(gap, dpi))
        };
        let top = pick(|o| o.top, self.outer.top);
        let bottom = pick(|o| o.bottom, self.outer.bottom);
        let left = pick(|o| o.left, self.outer.left);
        let right = pick(|o| o.right, self.outer.right);
        let (top, bottom) = bounded(top, bottom, visible.height);
        let (left, right) = bounded(left, right, visible.width);
        Rect {
            x: visible.x + left,
            y: visible.y + top,
            width: (visible.width - left - right).max(0),
            height: (visible.height - top - bottom).max(0),
        }
    }
}

fn bounded(first: i32, second: i32, length: i32) -> (i32, i32) {
    let limit = (length / 2).max(0);
    let total = first + second;
    if total <= limit {
        return (first, second);
    }
    let first = (i64::from(first) * i64::from(limit) / i64::from(total)) as i32;
    (first, limit - first)
}

#[cfg(test)]
mod tests {
    #[test]
    fn gaps_follow_each_displays_scale() {
        let screen = |id: &str, dpi| super::super::Screen {
            id: id.into(),
            name: id.into(),
            work_area: Rect::default(),
            primary: false,
            built_in: false,
            app_kit_screen_index: None,
            former_name: None,
            dpi,
            bounds: None,
        };
        set_display_dpi(&[screen("dpi-200", Some(192)), screen("dpi-none", None)]);
        let config = TilingConfig {
            inner: InnerGapInput::All(10),
            outer: Edges::all(10),
            ..TilingConfig::default()
        };
        assert_eq!(config.inner_for("dpi-200", "dpi-200"), InnerGaps::all(20));
        assert_eq!(config.inner_for("dpi-none", "dpi-none"), InnerGaps::all(10));
        let visible = Rect {
            x: 0,
            y: 0,
            width: 1000,
            height: 800,
        };
        assert_eq!(
            config.tiling_area("dpi-200", "dpi-200", visible),
            Rect {
                x: 20,
                y: 20,
                width: 960,
                height: 760,
            }
        );
        assert_eq!(
            config.tiling_area("dpi-none", "dpi-none", visible),
            Rect {
                x: 10,
                y: 10,
                width: 980,
                height: 780,
            }
        );
        assert_eq!(scaled_gap(10, 96), 10);
        assert_eq!(scaled_gap(10, 144), 15);
        assert_eq!(scaled_gap(10, 0), 10);
    }

    use super::*;
    use serde_json::json;

    fn reference() -> TilingConfig {
        TilingConfig::from_namespace(Some(&json!({
            "inner": 8,
            "outer": 10,
            "displays": [
                {"name": "HISENSE", "outer": {"top": 50}},
                {"name": "SAMSUNG", "outer": {"top": 680, "bottom": 120}},
                {"id": "UUID-2", "name": "SAMSUNG", "inner": 4}
            ],
            "float": [{"bundleId": "com.apple.systempreferences"}, {"appName": "Calculator"}]
        })))
        .unwrap()
    }

    fn visible(width: i32, height: i32) -> Rect {
        Rect {
            x: 0,
            y: 25,
            width,
            height,
        }
    }

    #[test]
    fn missing_settings_use_the_reference_gaps() {
        let config = TilingConfig::from_namespace(None).unwrap();
        assert_eq!(config.inner, InnerGapInput::All(8));
        assert_eq!(config.outer, Edges::all(10));
        assert!(TilingConfig::from_namespace(Some(&json!({"inner": "wide"}))).is_err());
        let sides: TilingConfig = serde_json::from_value(json!({"outer": {"left": 3}})).unwrap();
        assert_eq!(
            sides.outer,
            Edges {
                top: 0,
                bottom: 0,
                left: 3,
                right: 0
            }
        );
    }

    #[test]
    fn split_inner_gaps_inherit_each_axis_from_the_global_setting() {
        let config = TilingConfig::from_namespace(Some(&json!({
            "inner": {"horizontal": 8, "vertical": 12},
            "displays": [
                {"name": "HISENSE", "inner": {"vertical": 25}},
                {"name": "SAMSUNG", "inner": {"horizontal": 5}},
                {"id": "UUID-2", "inner": {"horizontal": -3}},
                {"name": "Built-in", "inner": 4}
            ]
        })))
        .unwrap();
        for (id, name, horizontal, vertical) in [
            ("", "", 8, 12),
            ("UUID-1", "HISENSE", 8, 25),
            ("UUID-3", "SAMSUNG", 5, 12),
            ("UUID-2", "HISENSE", 0, 12),
            ("UUID-4", "Built-in", 4, 4),
        ] {
            assert_eq!(
                config.inner_for(id, name),
                InnerGaps {
                    horizontal,
                    vertical
                }
            );
        }

        let config =
            TilingConfig::from_namespace(Some(&json!({"inner": {"vertical": 12}}))).unwrap();
        assert_eq!(
            config.inner_for("", ""),
            InnerGaps {
                horizontal: 8,
                vertical: 12
            }
        );
        for invalid in [
            json!({"inner": {"left": 8}}),
            json!({"displays": [{"name": "HISENSE", "inner": {"vertical": "wide"}}]}),
        ] {
            assert!(
                TilingConfig::from_namespace(Some(&invalid)).is_err(),
                "{invalid}"
            );
        }
    }

    #[test]
    fn one_number_sets_every_outer_side_of_a_display_or_zone_layout() {
        let config = TilingConfig::from_namespace(Some(&json!({
            "outer": 20,
            "displays": [{"name": "Studio", "outer": 4}, {"name": "Desk", "outer": {"top": 6}}],
            "zoneLayouts": [{
                "id": "mine", "name": "Mine",
                "zones": [{"id": "all", "x": 0, "y": 0, "width": 10000, "height": 10000}],
                "spacing": {"outer": 3},
            }],
        })))
        .unwrap();
        let sides = |value| EdgeOverrides {
            top: value,
            bottom: value,
            left: value,
            right: value,
        };
        assert_eq!(config.displays[0].outer, sides(Some(4)));
        assert_eq!(
            config.displays[1].outer,
            EdgeOverrides {
                top: Some(6),
                ..EdgeOverrides::default()
            }
        );
        let spacing = config.zone_layouts[0].spacing.as_ref().unwrap();
        assert_eq!(spacing.outer, sides(Some(3)));
    }

    #[test]
    fn a_zone_layouts_spacing_wins_over_the_display_and_keeps_what_it_leaves_out() {
        let config = reference();
        let spacing: ZoneSpacing =
            serde_json::from_value(json!({"inner": {"vertical": 30}, "outer": {"top": 200}}))
                .unwrap();
        let display = config.tiling_area("UUID-3", "Samsung", visible(2560, 2160));
        let spaced = config.spaced_area("UUID-3", "Samsung", visible(2560, 2160), Some(&spacing));
        assert_eq!(spaced.y, 25 + 200);
        assert_eq!((spaced.x, spaced.width), (display.x, display.width));
        assert_eq!(spaced.y + spaced.height, display.y + display.height);
        assert_eq!(
            config.spaced_inner("UUID-3", "Samsung", Some(&spacing)),
            InnerGaps {
                horizontal: config.inner_for("UUID-3", "Samsung").horizontal,
                vertical: 30
            }
        );
        assert_eq!(
            config.spaced_area("UUID-3", "Samsung", visible(2560, 2160), None),
            display
        );
        assert_eq!(
            serde_json::to_value(&spacing).unwrap(),
            json!({"inner": {"vertical": 30}, "outer": {"top": 200}})
        );
    }

    #[test]
    fn a_display_can_have_its_own_layout() {
        let config = TilingConfig::from_namespace(Some(&json!({
            "layout": "tiles",
            "displays": [
                {"id": "UUID-1", "layout": "accordion"},
                {"name": "DELL", "inner": 4}
            ]
        })))
        .unwrap();
        assert_eq!(config.layout_for("UUID-1", "HISENSE"), Mode::Accordion);
        assert_eq!(config.layout_for("UUID-2", "DELL"), Mode::Tiles);
        assert_eq!(config.layout_for("UUID-3", "LG"), Mode::Tiles);
        assert_eq!(
            config.display_layouts(),
            [(Some("UUID-1"), None, Mode::Accordion)]
        );
    }

    #[test]
    fn scrolling_settings_read_with_an_amount_for_one_display() {
        use super::super::scrolling::{Ends, MainZones, Peek, Shared, Sides, Single};
        let config = TilingConfig::from_namespace(Some(&json!({
            "layout": "scrolling",
            "scrolling": {
                "peek": {"left": 12, "right": 25}, "sides": "edge", "shared": "tuck",
                "zones": "main-and-two", "ends": "wrap", "single": "fill",
                "animate": false, "duration": 300
            },
            "displays": [{"id": "UUID-1", "scrolling": {"peek": 18}}]
        })))
        .unwrap();
        let amounts = |left, right| Peek { left, right };
        assert_eq!(config.layout, Mode::Scrolling);
        assert_eq!(config.peek_for("UUID-1", "LG"), amounts(18.0, 18.0));
        assert_eq!(config.peek_for("UUID-2", "DELL"), amounts(12.0, 25.0));
        let scrolling = &config.scrolling;
        assert_eq!(scrolling.sides, Sides::Edge);
        assert_eq!(scrolling.shared, Shared::Tuck);
        assert_eq!(scrolling.zones, MainZones::MainAndTwo);
        assert_eq!(scrolling.ends, Ends::Wrap);
        assert_eq!(scrolling.single, Single::Fill);
        assert_eq!((scrolling.animate, scrolling.duration), (false, 300));
        let missing = TilingConfig::from_namespace(Some(&json!({}))).unwrap();
        assert_eq!(missing.peek_for("UUID-1", "LG"), amounts(12.0, 12.0));
        assert_eq!(missing.scrolling, ScrollingConfig::default());
    }

    #[test]
    fn the_cycle_keeps_its_order_and_refuses_an_empty_list_or_an_unknown_layout() {
        let read = |layouts| TilingConfig::from_namespace(Some(&json!({"cycleLayouts": layouts})));
        let some = read(json!(["zones", "tiles"])).unwrap();
        assert_eq!(some.next_layout(Mode::Tiles), Mode::Zones);
        assert_eq!(some.next_layout(Mode::Zones), Mode::Tiles);
        assert_eq!(some.next_layout(Mode::Scrolling), Mode::Zones);
        let one = read(json!(["scrolling"])).unwrap();
        assert_eq!(one.next_layout(Mode::Scrolling), Mode::Scrolling);
        assert!(read(json!([])).is_err());
        assert!(read(json!(["tiles", "columns"])).is_err());
        assert_eq!(
            TilingConfig::default().next_layout(Mode::Accordion),
            Mode::Scrolling
        );
        assert_eq!(
            TilingConfig::default().next_layout(Mode::Zones),
            Mode::Tiles
        );
        let float = read(json!(["tiles", "float"])).unwrap();
        assert_eq!(float.next_layout(Mode::Tiles), Mode::Float);
        assert_eq!(float.next_layout(Mode::Float), Mode::Tiles);
    }

    #[test]
    fn display_gaps_match_the_stable_id_before_the_name() {
        let config = reference();
        assert_eq!(
            config.tiling_area("UUID-1", "HISENSE", visible(3840, 2135)),
            Rect {
                x: 10,
                y: 75,
                width: 3820,
                height: 2075
            }
        );
        assert_eq!(
            config.tiling_area("UUID-3", "Samsung", visible(2560, 2160)),
            Rect {
                x: 10,
                y: 705,
                width: 2540,
                height: 1360
            }
        );
        assert_eq!(config.inner_for("UUID-3", "SAMSUNG"), InnerGaps::all(8));
        assert_eq!(config.inner_for("UUID-2", "SAMSUNG"), InnerGaps::all(4));
        assert_eq!(
            config.tiling_area("UUID-2", "SAMSUNG", visible(1000, 1000)),
            Rect {
                x: 10,
                y: 35,
                width: 980,
                height: 980
            }
        );
        assert_eq!(
            config.inner_for("Built-in", "Built-in Retina Display"),
            InnerGaps::all(8)
        );
    }

    #[test]
    fn display_rules_match_a_unique_part_of_a_name_after_an_exact_name() {
        let config = TilingConfig::from_namespace(Some(&json!({
            "displays": [
                {"name": "hisense", "inner": 1},
                {"name": "sams", "inner": 2},
                {"name": "DELL", "inner": 3},
                {"name": "Retina", "inner": 4},
                {"id": "UUID-1", "name": "LG", "inner": 5}
            ]
        })))
        .unwrap();
        let names = [
            "HISENSE",
            "HISENSE 2",
            "SAMSUNG Odyssey",
            "DELL U2720Q",
            "DELL P2419H",
            "Built-in Retina Display",
            "LG UltraFine",
        ];
        let resolved = config.with_display_names(&names);
        assert_eq!(resolved.inner_for("a", "HISENSE"), InnerGaps::all(1));
        assert_eq!(resolved.inner_for("b", "HISENSE 2"), InnerGaps::all(8));
        assert_eq!(
            resolved.inner_for("c", "Samsung Odyssey"),
            InnerGaps::all(2)
        );
        assert_eq!(resolved.inner_for("d", "DELL U2720Q"), InnerGaps::all(8));
        assert_eq!(
            resolved.inner_for("e", "Built-in Retina Display"),
            InnerGaps::all(4)
        );
        assert_eq!(resolved.inner_for("f", "LG UltraFine"), InnerGaps::all(8));
        assert_eq!(
            resolved.inner_for("UUID-1", "LG UltraFine"),
            InnerGaps::all(5)
        );
        assert_eq!(named_display("", &names, |n| n), None);
    }

    #[test]
    fn duplicate_labels_only_apply_the_rule_for_the_selected_id() {
        let config = TilingConfig::from_namespace(Some(&json!({
            "displays": [{"name": "DELL", "inner": 2}, {"id": "second", "inner": 4}]
        })))
        .unwrap();
        let both = config.clone().with_display_names(&["DELL", "dell"]);
        assert_eq!(both.inner_for("first", "DELL"), InnerGaps::all(8));
        assert_eq!(both.inner_for("second", "dell"), InnerGaps::all(4));
        assert_eq!(
            config
                .with_display_names(&["dell"])
                .inner_for("new", "dell"),
            InnerGaps::all(2)
        );
    }

    #[test]
    fn a_rule_saved_under_a_former_display_name_still_applies() {
        let config = TilingConfig::from_namespace(Some(&json!({
            "layout": "scrolling",
            "displays": [{"name": r"\\.\DISPLAY1", "layout": "tiles"}]
        })))
        .unwrap();
        let primary = r"\\?\DISPLAY#HKM2700#1";
        let second = r"\\?\DISPLAY#DELA0B5#2";
        assert_eq!(
            config
                .clone()
                .with_display_names(&["HKM 2700", "DELL P2219H"])
                .layout_for(primary, "HKM 2700"),
            Mode::Scrolling
        );
        let screen = |id: &str, name: &str, former: Option<&str>| -> Screen {
            serde_json::from_value(json!({
                "id": id, "name": name, "formerName": former, "primary": false,
                "workArea": {"x": 0, "y": 0, "width": 100, "height": 100}
            }))
            .unwrap()
        };
        let layouts = |config: &TilingConfig, screens: &[Screen]| -> Vec<Mode> {
            let names: Vec<&str> = screens.iter().map(|s| s.name.as_str()).collect();
            let config = config
                .clone()
                .with_former_names(screens)
                .with_display_names(&names);
            screens
                .iter()
                .map(|s| config.layout_for(&s.id, &s.name))
                .collect()
        };
        let first = screen(primary, "HKM 2700", Some(r"\\.\DISPLAY1"));
        let dell = screen(second, "DELL P2219H", None);
        assert_eq!(
            layouts(&config, &[first.clone(), dell]),
            [Mode::Tiles, Mode::Scrolling]
        );

        let twin = screen(r"\\?\DISPLAY#HKM2700#2", "HKM 2700", Some(r"\\.\DISPLAY2"));
        assert_eq!(
            layouts(&config, &[first.clone(), twin]),
            [Mode::Tiles, Mode::Scrolling]
        );

        let edited = TilingConfig::from_namespace(Some(&json!({
            "layout": "scrolling",
            "displays": [
                {"name": r"\\.\DISPLAY1", "layout": "tiles"},
                {"name": "HKM 2700", "layout": "accordion"}
            ]
        })))
        .unwrap();
        assert_eq!(layouts(&edited, &[first]), [Mode::Accordion]);
    }

    #[test]
    fn an_exact_display_rule_wins_over_an_earlier_partial_one() {
        let config = TilingConfig::from_namespace(Some(&json!({
            "displays": [
                {"name": "U2720", "inner": 5},
                {"name": "dell u2720q", "inner": 10},
                {"name": "P2419", "inner": 6}
            ]
        })))
        .unwrap()
        .with_display_names(&["DELL U2720Q", "DELL P2419H"]);
        assert_eq!(config.inner_for("a", "DELL U2720Q"), InnerGaps::all(10));
        assert_eq!(config.inner_for("b", "DELL P2419H"), InnerGaps::all(6));
    }

    #[test]
    fn shortcut_values_and_hooks_read_from_the_namespace() {
        let config = TilingConfig::from_namespace(Some(&json!({
            "shortcuts": {"direct": {"Alt+1": "desk-switch 1", "Alt+C": {"run": "open -a Calendar"}}},
            "hooks": {"deskChanged": "bar --desk", "focusChanged": "bar --app"}
        })))
        .unwrap();
        assert_eq!(config.shortcuts.direct["Alt+1"], "desk-switch 1".into());
        assert_eq!(
            config.shortcuts.direct["Alt+C"],
            ShortcutValue::Run(RunCommand {
                run: "open -a Calendar".into()
            })
        );
        assert_eq!(config.hooks.desk_changed.as_deref(), Some("bar --desk"));
        assert_eq!(config.hooks.focus_changed.as_deref(), Some("bar --app"));
        for bad in [
            json!({"shortcuts": {"direct": {"Alt+C": {"run": "x", "cwd": "/"}}}}),
            json!({"hooks": {"onFocus": "x"}}),
        ] {
            assert!(TilingConfig::from_namespace(Some(&bad)).is_err(), "{bad}");
        }
    }

    #[test]
    fn small_displays_keep_half_their_visible_area() {
        let config = reference();
        let area = config.tiling_area("UUID-9", "SAMSUNG", visible(1280, 800));
        assert_eq!(area.height, 400);
        assert_eq!(area.y, 25 + 340);
        assert!(area.y + area.height <= 25 + 800);
    }

    #[test]
    fn rules_match_the_windows_and_linux_apps_a_window_carries() {
        let config: TilingConfig = serde_json::from_value(serde_json::json!({
            "exclude": [{"exe": "notepad.exe"}, {"desktopId": "org.gnome.Calculator"}],
            "float": [{"aumid": "Vendor.App!Main"}, {"wmClass": "Gimp"}, {"appName": "Notes"}]
        }))
        .unwrap();
        let app = |ids: &[AppId], excluded, floating| {
            let app = AppRef {
                bundle_id: None,
                app_ids: ids,
                name: "Notes",
                traits: &crate::tiling::built_in::UNKNOWN_TRAITS,
            };
            assert_eq!(config.excludes(app), excluded, "{ids:?}");
            assert_eq!(config.floats_app(app), floating, "{ids:?}");
        };
        let exe = AppId::Exe {
            path: "C:\\Windows\\notepad.exe".into(),
        };
        let aumid = AppId::Aumid {
            id: "Vendor.App!Main".into(),
        };
        let desktop = |id: &str| AppId::DesktopId { id: id.into() };
        app(std::slice::from_ref(&exe), true, false);
        app(std::slice::from_ref(&aumid), false, true);
        app(&[exe, aumid], true, false);
        app(&[desktop("org.gnome.Calculator.desktop")], true, false);
        app(&[desktop("Gimp")], false, true);
        app(&[desktop("other")], false, false);
        app(&[], false, true);
    }

    #[test]
    fn the_overlay_matches_the_local_app_ids_a_window_carries() {
        let ids = |ids: &[AppId], name: &str, overlay: &str| {
            names_overlay(
                overlay,
                AppRef {
                    bundle_id: None,
                    app_ids: ids,
                    name,
                    traits: &crate::tiling::built_in::UNKNOWN_TRAITS,
                },
            )
        };
        let exe = AppId::Exe {
            path: "C:\\Program Files\\OpenWhispr\\OpenWhispr.exe".into(),
        };
        assert!(ids(std::slice::from_ref(&exe), "", "openwhispr.exe"));
        assert!(ids(
            std::slice::from_ref(&exe),
            "",
            "C:/Program Files/OpenWhispr/OpenWhispr.exe"
        ));
        assert!(!ids(
            std::slice::from_ref(&exe),
            "",
            "C:\\Other\\OpenWhispr.exe"
        ));
        let aumid = AppId::Aumid {
            id: "Vendor.Whispr!App".into(),
        };
        assert!(ids(std::slice::from_ref(&aumid), "", "Vendor.Whispr!App"));
        assert!(!ids(std::slice::from_ref(&aumid), "", "vendor.whispr!app"));
        let desktop = AppId::DesktopId {
            id: "org.whispr.Whispr.desktop".into(),
        };
        assert!(ids(std::slice::from_ref(&desktop), "", "org.whispr.Whispr"));
        assert!(ids(
            std::slice::from_ref(&desktop),
            "",
            "org.whispr.Whispr.desktop"
        ));
        assert!(!ids(std::slice::from_ref(&desktop), "", "Whispr"));
        assert!(ids(&[], "OpenWhispr", "openwhispr"));
        assert!(!ids(std::slice::from_ref(&desktop), "OpenWhispr", " "));
        let mac = AppId::BundleId {
            id: "com.openwhispr.app".into(),
        };
        assert!(ids(std::slice::from_ref(&mac), "", "com.openwhispr.app"));
        assert!(names_overlay(
            "com.openwhispr.app",
            AppRef {
                bundle_id: Some("com.openwhispr.app"),
                app_ids: &[],
                name: "OpenWhispr",
                traits: &crate::tiling::built_in::UNKNOWN_TRAITS,
            }
        ));
    }

    #[test]
    fn float_rules_match_bundle_ids_exactly_and_names_without_case() {
        let config = reference();
        assert!(config.floats(Some("com.apple.systempreferences"), "System Settings"));
        assert!(config.floats(None, "calculator"));
        assert!(!config.floats(Some("com.apple.Safari"), "Safari"));
        assert!(!config.floats(Some("com.apple.systempreferences.extra"), "System Settings"));
        assert!(!config.floats(None, "Calculator Plus"));
    }

    #[test]
    fn exclude_rules_qualify_by_platform_and_win_over_float() {
        let config = TilingConfig::from_namespace(Some(&json!({
            "float": [
                {"bundleId": "com.grabit.app"},
                {"platform": "macos", "appName": "Calculator"}
            ],
            "exclude": [
                {"platform": "macos", "bundleId": "com.grabit.app"},
                {"platform": "macos", "bundleId": "com.grabit.app"},
                {"appName": "BentoBox"},
                {"platform": "windows", "exe": "C:\\Program Files\\GrabIt\\GrabIt.exe"},
                {"platform": "windows", "exe": "Tool.exe"},
                {"platform": "windows", "aumid": "Contoso.GrabIt_8wekyb3d8bbwe!App"},
                {"platform": "linux", "desktopId": "org.grabit.App.desktop"},
                {"platform": "linux", "wmClass": "GrabIt"}
            ]
        })))
        .unwrap();

        assert!(config.excludes_macos(Some("com.grabit.app"), "Grab-it"));
        assert!(!config.floats(Some("com.grabit.app"), "Grab-it"));
        assert_eq!(
            config.placement_rule_macos(Some("com.grabit.app"), "Grab-it"),
            AppPlacementRule::ExcludeFromManagement
        );
        assert_eq!(
            config.placement_rule_macos(None, "Calculator"),
            AppPlacementRule::FloatOnWorkspace
        );
        assert_eq!(
            config.placement_rule_macos(Some("com.apple.Safari"), "Safari"),
            AppPlacementRule::UseWorkspaceLayout
        );
        assert!(config.excludes_macos(None, "bentobox"));
        assert!(!config.excludes_macos(None, "BentoBox Helper"));

        assert!(config.excludes_windows(Some("c:/program files/grabit/grabit.exe"), None));
        assert!(!config.excludes_windows(Some("D:\\Other\\GrabIt.exe"), None));
        assert!(config.excludes_windows(Some("D:\\Tools\\tool.EXE"), None));
        assert!(!config.excludes_windows(Some("D:\\Tools\\OtherTool.exe"), None));
        assert!(config.excludes_windows(None, Some("Contoso.GrabIt_8wekyb3d8bbwe!App")));
        assert!(!config.excludes_windows(None, Some("Contoso.GrabIt_8wekyb3d8bbwe!Other")));

        assert!(config.excludes_linux(Some("org.grabit.App"), None));
        assert!(config.excludes_linux(Some("org.grabit.App.desktop"), None));
        assert!(!config.excludes_linux(Some("org.grabit.Other"), None));
        assert!(config.excludes_linux(None, Some("GrabIt")));
        assert!(!config.excludes_linux(None, Some("grabit")));

        assert!(!config.excludes_app(
            Platform::Windows,
            &AppId::BundleId {
                id: "com.grabit.app".into()
            },
            Some("BentoBox"),
            None,
        ));
        assert!(!config.excludes_app(
            Platform::Linux,
            &AppId::DesktopId {
                id: "com.grabit.app".into()
            },
            Some("BentoBox"),
            Some("BentoBox"),
        ));
        assert!(config.excludes_app(
            Platform::Macos,
            &AppId::BundleId {
                id: "com.grabit.app".into()
            },
            None,
            None,
        ));
        assert!(config.excludes_app(
            Platform::Windows,
            &AppId::Exe {
                path: "C:\\Program Files\\GrabIt\\GrabIt.exe".into()
            },
            None,
            None,
        ));
        assert!(config.excludes_app(
            Platform::Linux,
            &AppId::DesktopId {
                id: "org.other.App".into()
            },
            None,
            Some("GrabIt"),
        ));

        for invalid in [
            json!({}),
            json!({"bundleId": "   "}),
            json!({"bundleId": "com.a.b", "exe": "a.exe"}),
            json!({"platform": "macos", "bundleId": "com.a.b", "exe": "a.exe"}),
            json!({"platform": "windows", "bundleId": "com.a.b"}),
            json!({"platform": "linux", "exe": "a.exe"}),
            json!({"platform": "macos", "desktopId": "org.a.b"}),
        ] {
            let config = TilingConfig::from_namespace(Some(&json!({
                "float": [{"appName": "Calculator"}],
                "exclude": [invalid.clone(), {"bundleId": "com.grabit.app"}]
            })))
            .unwrap();
            assert_eq!(config.rule_problems().len(), 1, "{invalid}");
            assert!(config.rule_problems()[0].starts_with("[[exclude]] rule 1: "));
            assert!(config.excludes_macos(Some("com.grabit.app"), "Grab-it"));
            assert!(!config.excludes_macos(Some("com.a.b"), ""));
            assert!(!config.excludes_windows(Some("a.exe"), None));
            assert!(!config.excludes_linux(Some("org.a.b"), None));
        }
        assert!(config.rule_problems().is_empty());

        let config = TilingConfig::from_namespace(Some(&json!({
            "inner": 4,
            "float": [{"appName": "Calculator"}, {"bundleId": 5}],
            "exclude": [
                {"platform": "amiga", "bundleId": "com.a.b"},
                {"bundleId": "com.grabit.app"}
            ]
        })))
        .unwrap();
        assert_eq!(config.float.len(), 1);
        assert_eq!(config.exclude.len(), 1);
        assert!(config.excludes_macos(Some("com.grabit.app"), "Grab-it"));
        assert!(config.floats(None, "Calculator"));
        let problems = config.rule_problems();
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(problems[0].starts_with("[[float]] rule 2: "));
        assert!(problems[1].starts_with("[[exclude]] rule 1: "));
        let not_a_list =
            TilingConfig::from_namespace(Some(&json!({"exclude": "com.grabit.app"}))).unwrap();
        assert!(not_a_list.exclude.is_empty());
        assert_eq!(not_a_list.rule_problems().len(), 1);
        assert!(TilingConfig::from_namespace(Some(&json!({"inner": "wide"}))).is_err());
    }

    #[test]
    fn repeated_reads_of_the_settings_follow_every_change() {
        let narrow = json!({"inner": 4, "float": [{"appName": "Calculator"}, {"bundleId": 5}]});
        let wide = json!({"inner": 12, "exclude": [{"appName": "Music"}]});
        let first = TilingConfig::from_namespace(Some(&narrow)).unwrap();
        assert_eq!(TilingConfig::from_namespace(Some(&narrow)).unwrap(), first);
        assert_eq!(first.rule_problems().len(), 1);
        let second = TilingConfig::from_namespace(Some(&wide)).unwrap();
        assert_ne!(second, first);
        assert!(second.float.is_empty());
        assert_eq!(second.exclude.len(), 1);
        assert_eq!(TilingConfig::from_namespace(Some(&narrow)).unwrap(), first);
        let invalid = json!({"inner": "wide"});
        let error = TilingConfig::from_namespace(Some(&invalid)).unwrap_err();
        assert_eq!(
            TilingConfig::from_namespace(Some(&invalid)).unwrap_err(),
            error
        );
        assert_eq!(TilingConfig::from_namespace(Some(&wide)).unwrap(), second);
    }
    fn window_rules(rules: serde_json::Value) -> TilingConfig {
        TilingConfig::from_namespace(Some(&serde_json::json!({ "rules": rules }))).unwrap()
    }

    fn rider_window(title: &str, fixed_size: bool) -> (Vec<AppId>, WindowTraits) {
        (
            vec![AppId::BundleId {
                id: "com.jetbrains.rider".into(),
            }],
            WindowTraits {
                class: String::new(),
                title: title.into(),
                fixed_size,
                dialog: false,
            },
        )
    }

    fn rule_for(config: &TilingConfig, title: &str, fixed_size: bool) -> Option<Manage> {
        let (ids, traits) = rider_window(title, fixed_size);
        config.rule_for(AppRef {
            bundle_id: Some("com.jetbrains.rider"),
            app_ids: &ids,
            name: "Rider",
            traits: &traits,
        })
    }

    #[test]
    fn a_title_rule_matches_text_anywhere_in_any_case_or_a_pattern() {
        let config = window_rules(serde_json::json!([
            {"bundleId": "com.jetbrains.rider", "title": "settings", "manage": "float"},
            {"titleRegex": "^Picture-in-Picture$", "manage": "exclude"},
        ]));
        assert!(
            config.rule_problems().is_empty(),
            "{:?}",
            config.rule_problems()
        );
        assert_eq!(
            rule_for(&config, "Rider Settings", false),
            Some(Manage::Float)
        );
        assert_eq!(rule_for(&config, "main.rs", false), None);
        assert_eq!(
            rule_for(&config, "Picture-in-Picture", false),
            Some(Manage::Exclude)
        );
        assert_eq!(rule_for(&config, "Picture-in-Picture 2", false), None);
        let other = AppRef {
            bundle_id: Some("com.other"),
            app_ids: &[],
            name: "Other",
            traits: &WindowTraits {
                class: String::new(),
                title: "Settings".into(),
                fixed_size: false,
                dialog: false,
            },
        };
        assert_eq!(config.rule_for(other), None, "the app must match too");
    }

    #[test]
    fn a_kind_rule_matches_fixed_size_or_normal_windows() {
        let config = window_rules(serde_json::json!([
            {"kind": "fixed-size", "manage": "float"},
            {"bundleId": "com.jetbrains.rider", "kind": "normal", "manage": "exclude"},
        ]));
        assert_eq!(rule_for(&config, "About", true), Some(Manage::Float));
        assert_eq!(rule_for(&config, "main.rs", false), Some(Manage::Exclude));
    }

    #[test]
    fn the_most_specific_rule_wins_then_exclude_then_the_first_listed() {
        let config = window_rules(serde_json::json!([
            {"bundleId": "com.jetbrains.rider", "manage": "exclude"},
            {"bundleId": "com.jetbrains.rider", "kind": "fixed-size", "manage": "float"},
            {"bundleId": "com.jetbrains.rider", "title": "Commit", "manage": "tile"},
        ]));
        assert_eq!(rule_for(&config, "main.rs", false), Some(Manage::Exclude));
        assert_eq!(rule_for(&config, "About", true), Some(Manage::Float));
        assert_eq!(rule_for(&config, "Commit", true), Some(Manage::Tile));

        let equals = window_rules(serde_json::json!([
            {"title": "Commit", "manage": "tile"},
            {"title": "commit", "manage": "float"},
            {"titleRegex": "Settings", "manage": "float"},
            {"title": "Settings", "manage": "exclude"},
        ]));
        assert_eq!(rule_for(&equals, "Commit", false), Some(Manage::Tile));
        assert_eq!(rule_for(&equals, "Settings", false), Some(Manage::Exclude));
    }

    #[test]
    fn a_tile_rule_keeps_a_matching_window_in_the_layout() {
        let config = TilingConfig::from_namespace(Some(&serde_json::json!({
            "float": [{"bundleId": "com.jetbrains.rider"}],
            "rules": [{"bundleId": "com.jetbrains.rider", "title": "main", "manage": "tile"}],
        })))
        .unwrap();
        let (ids, traits) = rider_window("main.rs", false);
        let main = AppRef {
            bundle_id: Some("com.jetbrains.rider"),
            app_ids: &ids,
            name: "Rider",
            traits: &traits,
        };
        assert!(!config.floats_app(main));
        assert!(!config.excludes(main));
        let (ids, traits) = rider_window("Settings", false);
        let settings = AppRef {
            bundle_id: Some("com.jetbrains.rider"),
            app_ids: &ids,
            name: "Rider",
            traits: &traits,
        };
        assert!(
            config.floats_app(settings),
            "the old [[float]] rule still applies"
        );
    }

    #[test]
    fn counts_the_rules_for_this_system_that_the_app_rules_page_leaves_out() {
        let (here, there) = if cfg!(target_os = "windows") {
            (
                serde_json::json!({"exe": "chat.exe"}),
                serde_json::json!({"bundleId": "com.example.chat"}),
            )
        } else if cfg!(target_os = "macos") {
            (
                serde_json::json!({"bundleId": "com.example.chat"}),
                serde_json::json!({"exe": "chat.exe"}),
            )
        } else {
            (
                serde_json::json!({"desktopId": "org.example.Chat"}),
                serde_json::json!({"exe": "chat.exe"}),
            )
        };
        let rule = |app: &serde_json::Value, more: serde_json::Value| {
            let mut rule = app.clone();
            rule.as_object_mut()
                .unwrap()
                .extend(more.as_object().unwrap().clone());
            rule
        };
        let config = window_rules(serde_json::json!([
            rule(&here, serde_json::json!({"manage": "float"})),
            rule(&here, serde_json::json!({"manage": "tile", "workspace": "chat"})),
            rule(&here, serde_json::json!({"manage": "float", "title": "Settings"})),
            {"kind": "dialog", "manage": "exclude"},
            rule(&there, serde_json::json!({"manage": "tile", "workspace": "chat"})),
        ]));
        assert_eq!(config.app_rules(Manage::Float).len(), 1);
        assert_eq!(config.unlisted_rules(), 3);
    }

    #[test]
    fn app_only_rules_in_rules_work_like_the_old_tables() {
        let config = window_rules(serde_json::json!([
            {"bundleId": "com.grabit.app", "manage": "exclude"},
            {"appName": "Calculator", "label": "Calculator", "manage": "float"},
            {"appName": "Calculator", "title": "Help", "manage": "exclude"},
        ]));
        assert!(config.excludes_macos(Some("com.grabit.app"), "Grab-it"));
        assert!(config.floats(None, "calculator"));
        assert!(!config.excludes_macos(None, "Calculator"));
        assert_eq!(
            config.app_rules(Manage::Float),
            [AppRule {
                app_name: Some("Calculator".into()),
                label: Some("Calculator".into()),
                ..AppRule::default()
            }]
        );
        assert_eq!(config.app_rules(Manage::Exclude).len(), 1);
    }

    #[test]
    fn a_bad_pattern_unknown_kind_or_empty_match_is_a_problem_and_skipped() {
        let config = window_rules(serde_json::json!([
            {"titleRegex": "([", "manage": "float"},
            {"kind": "popup", "manage": "float"},
            {"manage": "float"},
            {"title": " ", "manage": "float"},
            {"title": "Settings"},
            {"bundleId": "a", "exe": "a.exe", "title": "x", "manage": "float"},
            {"title": "Settings", "manage": "exclude"},
        ]));
        let problems = config.rule_problems();
        assert_eq!(problems.len(), 6, "{problems:?}");
        assert!(
            problems[0].starts_with("[[rules]] rule 1: `titleRegex`"),
            "{problems:?}"
        );
        assert!(
            problems[1].starts_with("[[rules]] rule 2: "),
            "{problems:?}"
        );
        assert!(problems[1].contains("popup"), "{problems:?}");
        assert!(problems[2].contains("needs an app"), "{problems:?}");
        assert!(
            problems[5].starts_with("[[rules]] rule 6: "),
            "{problems:?}"
        );
        assert_eq!(config.rules.len(), 1);
        assert_eq!(rule_for(&config, "Settings", false), Some(Manage::Exclude));

        let not_a_list =
            TilingConfig::from_namespace(Some(&serde_json::json!({"rules": {"title": "x"}})))
                .unwrap();
        assert_eq!(not_a_list.rule_problems().len(), 1);
    }

    #[test]
    fn a_rule_for_another_platform_matches_nothing_here() {
        let elsewhere = if Platform::current() == Platform::Windows {
            "linux"
        } else {
            "windows"
        };
        let config = window_rules(serde_json::json!([
            {"platform": elsewhere, "title": "Settings", "manage": "float"},
        ]));
        assert_eq!(rule_for(&config, "Settings", false), None);
    }
    #[test]
    fn a_kind_tile_rule_brings_back_a_fixed_size_window_excluded_by_default() {
        let traits = WindowTraits {
            class: String::new(),
            title: "Properties".into(),
            fixed_size: true,
            dialog: false,
        };
        let window = AppRef {
            bundle_id: None,
            app_ids: &[],
            name: "wizard",
            traits: &traits,
        };
        assert!(
            TilingConfig::default().excludes(window),
            "excluded with no rule"
        );
        let config = window_rules(serde_json::json!([
            {"kind": "fixed-size", "manage": "tile"},
        ]));
        assert!(!config.excludes(window));
        assert!(!config.floats_app(window));
        let normal = WindowTraits {
            fixed_size: false,
            ..traits.clone()
        };
        let other = AppRef {
            traits: &normal,
            ..window
        };
        assert!(!config.excludes(other) && config.rule_for(other).is_none());
    }

    #[test]
    fn app_and_program_names_match_in_any_case_with_accented_and_non_latin_letters() {
        let named = |name: &str| AppRule {
            app_name: Some(name.into()),
            ..Default::default()
        };
        assert!(named("übersicht").matches_macos(None, "Übersicht"));
        assert!(named("ЗАМЕТКИ").matches_macos(None, "Заметки"));
        assert!(!named("ubersicht").matches_macos(None, "Übersicht"));
        let program = |exe: &str| AppRule {
            exe: Some(exe.into()),
            ..Default::default()
        };
        let path = Some("C:\\Programme\\Übersicht\\Übersicht.exe");
        assert!(program("übersicht.exe").matches_windows(path, None));
        assert!(program("c:/programme/übersicht/übersicht.exe").matches_windows(path, None));
        let traits = WindowTraits::default();
        let app = AppRef {
            bundle_id: None,
            app_ids: &[],
            name: "Éditeur",
            traits: &traits,
        };
        assert!(names_overlay("éditeur", app));
    }

    #[test]
    fn a_dialog_rule_matches_only_dialogs() {
        let config = window_rules(serde_json::json!([
            {"kind": "dialog", "manage": "float"},
        ]));
        let dialog = WindowTraits {
            class: String::new(),
            title: "Save as".into(),
            fixed_size: false,
            dialog: true,
        };
        let app = |traits| AppRef {
            bundle_id: None,
            app_ids: &[],
            name: "Editor",
            traits,
        };
        assert!(config.floats_app(app(&dialog)));
        let normal = WindowTraits {
            dialog: false,
            ..dialog.clone()
        };
        assert!(!config.floats_app(app(&normal)));
        let normal_rule = window_rules(serde_json::json!([
            {"kind": "normal", "manage": "float"},
        ]));
        assert!(!normal_rule.floats_app(app(&dialog)));
        assert!(normal_rule.floats_app(app(&normal)));
    }

    #[test]
    fn only_a_title_or_kind_float_rule_brings_in_a_dialog() {
        let dialog = WindowTraits {
            class: String::new(),
            title: "Save as".into(),
            fixed_size: false,
            dialog: true,
        };
        let app = AppRef {
            bundle_id: Some("com.example.editor"),
            app_ids: &[],
            name: "Editor",
            traits: &dialog,
        };
        let brings_in = |rules| {
            let config = window_rules(rules);
            let shared = DialogRules::from_config(&config);
            assert!(shared.same_as(&config));
            assert_eq!(shared.floats(app), config.floats_dialog(app));
            shared.floats(app)
        };
        assert!(brings_in(serde_json::json!([
            {"kind": "dialog", "manage": "float"},
        ])));
        assert!(brings_in(serde_json::json!([
            {"bundleId": "com.example.editor", "title": "save", "manage": "float"},
        ])));
        assert!(
            !brings_in(serde_json::json!([
                {"bundleId": "com.example.editor", "manage": "float"},
            ])),
            "an app-only rule leaves its dialogs alone"
        );
        assert!(
            !brings_in(serde_json::json!([
                {"kind": "dialog", "manage": "float"},
                {"title": "Save", "manage": "exclude"},
            ])),
            "a title rule beats a kind rule"
        );
        assert!(DialogRules::from_config(&TilingConfig::default()).is_empty());
    }

    #[test]
    fn a_dialog_with_no_float_rule_is_left_alone() {
        let dialog = WindowTraits {
            dialog: true,
            ..WindowTraits::default()
        };
        let app = AppRef {
            bundle_id: None,
            app_ids: &[],
            name: "Editor",
            traits: &dialog,
        };
        // Windows lists its unowned standard dialogs as normal windows, so
        // they keep tiling there; elsewhere a dialog is left alone.
        assert_eq!(
            TilingConfig::default().excludes(app),
            Platform::current() != Platform::Windows
        );
        let floated = window_rules(serde_json::json!([
            {"kind": "dialog", "manage": "float"},
        ]));
        assert!(!floated.excludes(app) && floated.floats_app(app));
    }

    fn placement(config: &TilingConfig, title: &str, workspaces: &[&str]) -> Placement {
        let (ids, traits) = rider_window(title, false);
        config.placement_for(
            AppRef {
                bundle_id: Some("com.jetbrains.rider"),
                app_ids: &ids,
                name: "Rider",
                traits: &traits,
            },
            workspaces,
        )
    }

    #[test]
    fn describes_each_rule_that_matches_a_window_most_specific_first() {
        let config = window_rules(json!([
            {"bundleId": "com.jetbrains.rider", "manage": "tile", "workspace": "code", "width": 60, "minWidth": 800},
            {"bundleId": "com.jetbrains.rider", "title": "Commit", "manage": "float", "height": 40},
            {"bundleId": "com.example.other", "manage": "exclude"},
        ]));
        let (ids, traits) = rider_window("Commit changes", false);
        let app = AppRef {
            bundle_id: Some("com.jetbrains.rider"),
            app_ids: &ids,
            name: "Rider",
            traits: &traits,
        };
        assert_eq!(
            config.describe_matches(app),
            [
                "[[tiling.rules]] rule 2: floats it, makes it 40% high",
                "[[tiling.rules]] rule 1: tiles it, sends it to Workspace `code`, makes it 60% wide, keeps a minimum size",
            ]
        );
        assert!(TilingConfig::default().describe_matches(app).is_empty());
    }

    #[test]
    fn each_placement_setting_comes_from_the_most_specific_rule_that_sets_it() {
        let config = window_rules(json!([
            {"bundleId": "com.jetbrains.rider", "manage": "tile", "workspace": "code", "width": 60, "minWidth": 800},
            {"bundleId": "com.jetbrains.rider", "title": "Commit", "manage": "float", "workspace": "review", "windows": "first", "height": 40},
            {"bundleId": "com.jetbrains.rider", "manage": "tile", "workspace": "other", "width": 90},
        ]));
        assert!(config.rule_problems().is_empty());
        let commit = placement(&config, "Commit changes", &["code", "review", "other"]);
        assert_eq!(
            commit,
            Placement {
                workspace: Some("review".into()),
                windows: NewWindows::First,
                width: Some(60),
                height: Some(40),
                min_width: Some(800),
                min_height: None,
            }
        );
        let editor = placement(&config, "main.rs", &["code", "review", "other"]);
        assert_eq!(editor.workspace.as_deref(), Some("code"));
        assert_eq!(editor.windows, NewWindows::Every);
        assert_eq!(editor.width, Some(60));
        assert_eq!(editor.height, None);
    }

    #[test]
    fn an_unknown_workspace_is_a_problem_and_the_rule_places_as_if_it_had_none() {
        let config = window_rules(json!([
            {"bundleId": "com.jetbrains.rider", "title": "Commit", "manage": "tile", "workspace": "gone", "width": 50},
            {"bundleId": "com.jetbrains.rider", "manage": "tile", "workspace": "code"},
        ]));
        assert_eq!(
            config.workspace_problems(&["code"]),
            vec!["[[rules]] rule 1: there is no Workspace with the ID `gone`.".to_owned()]
        );
        let commit = placement(&config, "Commit", &["code"]);
        assert_eq!(commit.workspace.as_deref(), Some("code"));
        assert_eq!(commit.width, Some(50));
        assert!(placement(&config, "Commit", &[]).workspace.is_none());
    }

    #[test]
    fn an_excluded_window_gets_no_placement() {
        let config = window_rules(json!([
            {"bundleId": "com.jetbrains.rider", "manage": "tile", "workspace": "code", "width": 50},
            {"bundleId": "com.jetbrains.rider", "title": "Commit", "manage": "exclude"},
        ]));
        assert!(placement(&config, "Commit", &["code"]).is_empty());
        assert!(!placement(&config, "main.rs", &["code"]).is_empty());
    }

    #[test]
    fn a_misspelt_key_in_an_app_rule_is_a_problem_and_the_rule_matches_nothing() {
        let config = TilingConfig::from_namespace(Some(&serde_json::json!({
            "rules": [
                {"appName": "Mail", "titel": "Drafts", "manage": "exclude"},
                {"appName": "Notes", "manage": "exclude"},
            ],
            "float": [{"appName": "Chat", "tittle": "Call"}],
        })))
        .unwrap();
        let problems = config.rule_problems();
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(
            problems[0].starts_with("[[float]] rule 1: `tittle`"),
            "{problems:?}"
        );
        assert!(
            problems[1].starts_with("[[rules]] rule 1: `titel`"),
            "{problems:?}"
        );
        assert_eq!(config.rules.len(), 1);
        assert!(config.float.is_empty());
    }

    #[test]
    fn every_key_of_an_app_rule_is_known() {
        let keys = |schema: schemars::Schema| {
            let mut keys: Vec<String> = schema.as_value()["properties"]
                .as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect();
            keys.sort();
            keys
        };
        let sorted = |known: &[&str]| {
            let mut known: Vec<String> = known.iter().map(|key| (*key).to_owned()).collect();
            known.sort();
            known
        };
        assert_eq!(keys(schemars::schema_for!(AppRule)), sorted(&APP_KEYS));
        assert_eq!(
            keys(schemars::schema_for!(WindowRule)),
            sorted(&[&APP_KEYS[..], &WINDOW_KEYS[..]].concat())
        );
    }

    #[test]
    fn sizes_out_of_range_and_windows_without_a_workspace_are_problems() {
        let config = window_rules(json!([
            {"bundleId": "a", "manage": "float", "width": 5},
            {"bundleId": "a", "manage": "float", "height": 101},
            {"bundleId": "a", "manage": "float", "windows": "first"},
            {"bundleId": "a", "manage": "float", "workspace": " "},
            {"bundleId": "a", "manage": "float", "windows": "some", "workspace": "code"},
            {"bundleId": "a", "manage": "float", "width": 10, "height": 100, "workspace": "code", "windows": "every"},
        ]));
        assert_eq!(config.rule_problems().len(), 5);
        assert_eq!(config.rules.len(), 1);
    }

    #[test]
    fn a_floating_size_opens_centred_and_a_width_sets_a_column_share() {
        let area = Rect {
            x: 0,
            y: 0,
            width: 1000,
            height: 800,
        };
        let sized = Placement {
            width: Some(60),
            height: Some(50),
            ..Placement::default()
        };
        assert_eq!(
            sized.floating_frame(area),
            Some(Rect {
                x: 200,
                y: 200,
                width: 600,
                height: 400,
            })
        );
        assert_eq!(sized.column_share(), Some(0.6));
        assert_eq!(Placement::default().floating_frame(area), None);
        assert_eq!(Placement::default().column_share(), None);
    }
}
