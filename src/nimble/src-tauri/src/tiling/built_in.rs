use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::rules::{AppRef, strip_desktop};
use crate::runtime::action::{AppId, Platform};

pub const NAMESPACE_KEY: &str = "builtInExclusions";

pub static UNKNOWN_TRAITS: WindowTraits = WindowTraits {
    class: String::new(),
    title: String::new(),
    fixed_size: false,
    dialog: false,
};

#[derive(Clone, Debug, Default, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct WindowTraits {
    pub class: String,
    pub title: String,
    pub fixed_size: bool,
    /// A dialog: an Owned or transient window, or one of the system's dialog
    /// classes.
    pub dialog: bool,
}

impl PartialEq for WindowTraits {
    fn eq(&self, other: &Self) -> bool {
        let Self {
            class,
            title,
            fixed_size,
            dialog,
        } = self;
        *fixed_size == other.fixed_size
            && *dialog == other.dialog
            && equal_without_reading_empty(class, &other.class)
            && equal_without_reading_empty(title, &other.title)
    }
}

fn equal_without_reading_empty(one: &str, other: &str) -> bool {
    one.len() == other.len() && (one.is_empty() || one == other)
}

impl WindowTraits {
    pub fn is_unknown(&self) -> bool {
        *self == UNKNOWN_TRAITS
    }

    pub fn never_tiles(&self) -> bool {
        self.fixed_size && Platform::current() == Platform::Macos
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(default, rename_all = "camelCase")]
pub struct BuiltInExclusions {
    pub off: Vec<String>,
}

enum Match {
    Bundle(&'static str),
    Exe(&'static str),
    PackageFamily(&'static str),
    Class(&'static str),
    TitledExe(&'static str, &'static str),
    LinuxApp(&'static str),
}

use Match::{Bundle, Class, Exe, LinuxApp, PackageFamily, TitledExe};

struct Entry {
    id: &'static str,
    label: &'static str,
    platform: Platform,
    matches: &'static [Match],
}

struct Group {
    id: &'static str,
    label: &'static str,
    hint: &'static str,
    entries: &'static [Entry],
}

const fn entry(
    platform: Platform,
    id: &'static str,
    label: &'static str,
    matches: &'static [Match],
) -> Entry {
    Entry {
        id,
        label,
        platform,
        matches,
    }
}

use Platform::{Linux, Macos, Windows};

const CONTROL_PANEL: &str = "Control Panel";
const FIXED_SIZE: &str = "fixed-size-windows";
const FIXED_SIZE_PLATFORMS: [Platform; 2] = [Windows, Linux];

const GROUPS: &[Group] = &[
    Group {
        id: "system-settings",
        label: "System settings",
        hint: "The system’s own settings windows.",
        entries: &[
            entry(
                Macos,
                "system-settings.macos",
                "System Settings",
                &[Bundle("com.apple.systempreferences")],
            ),
            entry(
                Windows,
                "system-settings.windows",
                "Settings",
                &[PackageFamily("windows.immersivecontrolpanel_cw5n1h2txyewy")],
            ),
            entry(
                Windows,
                "system-settings.control-panel",
                CONTROL_PANEL,
                &[TitledExe("explorer.exe", CONTROL_PANEL)],
            ),
            entry(
                Linux,
                "system-settings.gnome",
                "GNOME Settings",
                &[LinuxApp("org.gnome.Settings")],
            ),
            entry(
                Linux,
                "system-settings.kde",
                "KDE System Settings",
                &[LinuxApp("systemsettings"), LinuxApp("kdesystemsettings")],
            ),
            entry(
                Linux,
                "system-settings.cinnamon",
                "Cinnamon System Settings",
                &[LinuxApp("cinnamon-settings")],
            ),
        ],
    },
    Group {
        id: "installers",
        label: "Installers",
        hint: "Windows that install, update or remove apps.",
        entries: &[
            entry(
                Macos,
                "installers.macos",
                "Installer",
                &[Bundle("com.apple.installer")],
            ),
            entry(
                Windows,
                "installers.windows-installer",
                "Windows Installer",
                &[Exe("msiexec.exe"), Class("MsiDialogCloseClass")],
            ),
            entry(
                Windows,
                "installers.windows-update",
                "Windows Update Standalone Installer",
                &[Exe("wusa.exe")],
            ),
            entry(
                Windows,
                "installers.inno-setup",
                "Inno Setup",
                &[Class("TWizardForm")],
            ),
            entry(
                Windows,
                "installers.smart-install-maker",
                "Smart Install Maker",
                &[Class("obj_App"), Class("obj_Form")],
            ),
            entry(Linux, "installers.gdebi", "GDebi", &[LinuxApp("gdebi")]),
            entry(
                Linux,
                "installers.captain",
                "Captain",
                &[LinuxApp("captain")],
            ),
        ],
    },
    Group {
        id: "system-prompts",
        label: "System prompts",
        hint: "Windows that ask for a password or permission.",
        entries: &[
            entry(
                Windows,
                "system-prompts.windows-security",
                "Windows Security",
                &[Exe("CredentialUIBroker.exe")],
            ),
            entry(
                Windows,
                "system-prompts.git-credential-manager",
                "Git Credential Manager",
                &[Exe("git-credential-manager.exe")],
            ),
            entry(
                Linux,
                "system-prompts.kde-polkit",
                "KDE password prompt",
                &[
                    LinuxApp("polkit-kde-authentication-agent-1"),
                    LinuxApp("org.kde.polkit-kde-authentication-agent-1"),
                ],
            ),
        ],
    },
    Group {
        id: "file-dialogs",
        label: "File dialogs",
        hint: "Windows that choose files or show copy progress.",
        entries: &[
            entry(
                Windows,
                "file-dialogs.copy-progress",
                "File copy progress",
                &[Class("OperationStatusWindow")],
            ),
            entry(
                Windows,
                "file-dialogs.windows-dialogs",
                "Standard Windows dialogs",
                &[Class("#32770")],
            ),
            entry(
                Linux,
                "file-dialogs.gtk-portal",
                "GTK file picker",
                &[LinuxApp("xdg-desktop-portal-gtk")],
            ),
            entry(
                Linux,
                "file-dialogs.gnome-portal",
                "GNOME file picker",
                &[LinuxApp("xdg-desktop-portal-gnome")],
            ),
            entry(
                Linux,
                "file-dialogs.kde-portal",
                "KDE file picker",
                &[
                    LinuxApp("xdg-desktop-portal-kde"),
                    LinuxApp("org.freedesktop.impl.portal.desktop.kde"),
                ],
            ),
        ],
    },
    Group {
        id: "launchers",
        label: "Launchers",
        hint: "Apps that open other apps from a search box.",
        entries: &[
            entry(
                Macos,
                "launchers.raycast",
                "Raycast",
                &[Bundle("com.raycast.macos")],
            ),
            entry(
                Macos,
                "launchers.alfred",
                "Alfred",
                &[
                    Bundle("com.runningwithcrayons.Alfred"),
                    Bundle("com.runningwithcrayons.Alfred-Preferences"),
                ],
            ),
            entry(
                Windows,
                "launchers.powertoys-run",
                "PowerToys Run",
                &[Exe("PowerToys.PowerLauncher.exe")],
            ),
            entry(
                Windows,
                "launchers.command-palette",
                "Command Palette",
                &[
                    PackageFamily("Microsoft.CommandPalette_8wekyb3d8bbwe"),
                    Exe("Microsoft.CmdPal.UI.exe"),
                ],
            ),
            entry(Windows, "launchers.ueli", "Ueli", &[Exe("ueli.exe")]),
            entry(
                Linux,
                "launchers.ulauncher",
                "Ulauncher",
                &[LinuxApp("io.ulauncher.Ulauncher")],
            ),
            entry(
                Linux,
                "launchers.vicinae",
                "Vicinae",
                &[LinuxApp("vicinae")],
            ),
            entry(Linux, "launchers.albert", "Albert", &[LinuxApp("albert")]),
        ],
    },
    Group {
        id: FIXED_SIZE,
        label: "Fixed-size windows",
        hint: "Windows with a title bar that can’t be resized.",
        entries: &[],
    },
];

fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path).trim()
}

fn package_family(aumid: &str) -> &str {
    aumid.split('!').next().unwrap_or(aumid).trim()
}

fn runs(app: AppRef<'_>, exe: &str) -> bool {
    app.app_ids
        .iter()
        .any(|id| matches!(id, AppId::Exe { path } if file_name(path).eq_ignore_ascii_case(exe)))
}

impl Match {
    fn matches(&self, app: AppRef<'_>) -> bool {
        match self {
            Bundle(bundle) => {
                app.bundle_id == Some(*bundle)
                    || app
                        .app_ids
                        .iter()
                        .any(|id| matches!(id, AppId::BundleId { id } if id == bundle))
            }
            Exe(exe) => runs(app, exe),
            PackageFamily(family) => app.app_ids.iter().any(|id| {
                matches!(id, AppId::Aumid { id }
                    if package_family(id).eq_ignore_ascii_case(family))
            }),
            Class(class) => app.traits.class == *class,
            TitledExe(exe, title) => app.traits.title == *title && runs(app, exe),
            LinuxApp(name) => {
                app.traits.class.eq_ignore_ascii_case(name)
                    || app.app_ids.iter().any(|id| {
                        matches!(id, AppId::DesktopId { id }
                            if strip_desktop(id).eq_ignore_ascii_case(name))
                    })
            }
        }
    }

    const fn name(&self) -> &'static str {
        match self {
            Bundle(name)
            | Exe(name)
            | PackageFamily(name)
            | Class(name)
            | LinuxApp(name)
            | TitledExe(_, name) => name,
        }
    }
}

struct NameFilter {
    lengths_by_first_letter: [u64; 256],
    lengths_by_last_letter: [u64; 256],
}

static LISTED_NAMES: NameFilter = NameFilter::of(GROUPS);

impl NameFilter {
    const fn of(groups: &[Group]) -> Self {
        let mut filter = Self {
            lengths_by_first_letter: [0; 256],
            lengths_by_last_letter: [0; 256],
        };
        let mut group = 0;
        while group < groups.len() {
            let entries = groups[group].entries;
            let mut entry = 0;
            while entry < entries.len() {
                let matches = entries[entry].matches;
                let mut one = 0;
                while one < matches.len() {
                    filter.add(matches[one].name().as_bytes());
                    one += 1;
                }
                entry += 1;
            }
            group += 1;
        }
        filter
    }

    const fn add(&mut self, name: &[u8]) {
        let length = 1 << name.len();
        self.lengths_by_first_letter[name[0].to_ascii_lowercase() as usize] |= length;
        self.lengths_by_last_letter[name[name.len() - 1].to_ascii_lowercase() as usize] |= length;
    }

    fn may_hold(&self, name: &str) -> bool {
        let (&[first, ..], &[.., last]) = (name.as_bytes(), name.as_bytes()) else {
            return false;
        };
        let lengths = self.lengths_by_first_letter[first.to_ascii_lowercase() as usize]
            & self.lengths_by_last_letter[last.to_ascii_lowercase() as usize];
        name.len() < 64 && lengths >> name.len() & 1 == 1
    }

    fn may_match(&self, app: AppRef<'_>) -> bool {
        self.may_hold(&app.traits.class)
            || self.may_hold(&app.traits.title)
            || app.bundle_id.is_some_and(|id| self.may_hold(id))
            || app.app_ids.iter().any(|id| {
                self.may_hold(match id {
                    AppId::BundleId { id } => id,
                    AppId::Exe { path } => file_name(path),
                    AppId::Aumid { id } => package_family(id),
                    AppId::DesktopId { id } => strip_desktop(id),
                })
            })
    }
}

pub fn lasting_title(held: &str, now: String) -> String {
    if held == CONTROL_PANEL {
        held.to_owned()
    } else {
        now
    }
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuiltInEntry {
    pub id: &'static str,
    pub label: &'static str,
    pub on: bool,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuiltInGroup {
    pub id: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
    pub on: bool,
    pub entries: Vec<BuiltInEntry>,
}

impl BuiltInExclusions {
    fn on(&self, id: &str) -> bool {
        !self.off.iter().any(|off| off.trim() == id)
    }

    pub fn matches(&self, app: AppRef<'_>) -> bool {
        if LISTED_NAMES.may_match(app) {
            for group in GROUPS {
                for entry in group.entries {
                    if entry.matches.iter().any(|one| one.matches(app)) {
                        return self.on(group.id) && self.on(entry.id);
                    }
                }
            }
        }
        app.traits.fixed_size && self.on(FIXED_SIZE)
    }

    pub fn listed_for(&self, platform: Platform) -> Vec<BuiltInGroup> {
        GROUPS
            .iter()
            .filter_map(|group| {
                let entries: Vec<_> = group
                    .entries
                    .iter()
                    .filter(|entry| entry.platform == platform)
                    .map(|entry| BuiltInEntry {
                        id: entry.id,
                        label: entry.label,
                        on: self.on(entry.id),
                    })
                    .collect();
                let applies = !entries.is_empty()
                    || (group.id == FIXED_SIZE && FIXED_SIZE_PLATFORMS.contains(&platform));
                applies.then(|| BuiltInGroup {
                    id: group.id,
                    label: group.label,
                    hint: group.hint,
                    on: self.on(group.id),
                    entries,
                })
            })
            .collect()
    }
}

fn known(id: &str) -> bool {
    GROUPS
        .iter()
        .any(|group| group.id == id || group.entries.iter().any(|entry| entry.id == id))
}

pub fn switch(namespace: Option<Value>, id: &str, on: bool) -> Result<Value, String> {
    if !known(id) {
        return Err("Nimble doesn’t know that built-in exclusion.".into());
    }
    let mut namespace = namespace.unwrap_or_else(|| json!({}));
    let fields = namespace
        .as_object_mut()
        .ok_or("The tiling settings are not a table.")?;
    let table = fields
        .entry(NAMESPACE_KEY)
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or_else(|| format!("[{NAMESPACE_KEY}] is not a table."))?;
    let off = table
        .entry("off")
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .ok_or_else(|| format!("`off` under [{NAMESPACE_KEY}] is not a list."))?;
    off.retain(|held| held.as_str().map(str::trim) != Some(id));
    if !on {
        off.push(json!(id));
    }
    if off.is_empty() {
        table.remove("off");
    }
    if table.is_empty() {
        fields.remove(NAMESPACE_KEY);
    }
    super::rules::TilingConfig::from_namespace(Some(&namespace)).map_err(|error| {
        format!("{error} Fix the configuration in your editor, then change the exclusion.")
    })?;
    Ok(namespace)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tiling::TilingConfig;

    struct App {
        ids: Vec<AppId>,
        traits: WindowTraits,
    }

    impl App {
        fn excluded(&self, config: &TilingConfig) -> bool {
            config.excludes(self.app())
        }

        fn app(&self) -> AppRef<'_> {
            AppRef {
                bundle_id: None,
                app_ids: &self.ids,
                name: "App",
                traits: &self.traits,
            }
        }
    }

    fn app(id: AppId) -> App {
        App {
            ids: vec![id],
            traits: WindowTraits::default(),
        }
    }

    fn bundle(id: &str) -> App {
        app(AppId::BundleId { id: id.into() })
    }

    fn exe(file: &str) -> App {
        app(AppId::Exe {
            path: format!("C:\\Windows\\{file}"),
        })
    }

    fn aumid(id: &str) -> App {
        app(AppId::Aumid { id: id.into() })
    }

    fn desktop(id: &str) -> App {
        app(AppId::DesktopId { id: id.into() })
    }

    fn classed(class: &str) -> App {
        App {
            traits: WindowTraits {
                class: class.into(),
                ..WindowTraits::default()
            },
            ..exe("setup.exe")
        }
    }

    fn linux_class(class: &str) -> App {
        App {
            ids: Vec::new(),
            ..classed(class)
        }
    }

    fn titled(file: &str, title: &str) -> App {
        App {
            traits: WindowTraits {
                class: "CabinetWClass".into(),
                title: title.into(),
                fixed_size: false,
                dialog: false,
            },
            ..exe(file)
        }
    }

    fn fixed(mut app: App) -> App {
        app.traits.fixed_size = true;
        app
    }

    fn config(value: Value) -> TilingConfig {
        TilingConfig::from_namespace(Some(&value)).unwrap()
    }

    fn without(off: &[&str]) -> TilingConfig {
        config(json!({"builtInExclusions": {"off": off}}))
    }

    fn every_window() -> Vec<(&'static str, App)> {
        vec![
            (
                "system-settings.macos",
                bundle("com.apple.systempreferences"),
            ),
            (
                "system-settings.windows",
                aumid(
                    "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel",
                ),
            ),
            (
                "system-settings.control-panel",
                titled("explorer.exe", "Control Panel"),
            ),
            ("system-settings.gnome", desktop("org.gnome.Settings")),
            ("system-settings.kde", desktop("systemsettings.desktop")),
            ("system-settings.kde", linux_class("systemsettings")),
            ("system-settings.kde", desktop("kdesystemsettings")),
            ("system-settings.cinnamon", desktop("cinnamon-settings")),
            ("installers.macos", bundle("com.apple.installer")),
            ("installers.windows-installer", exe("MSIEXEC.EXE")),
            (
                "installers.windows-installer",
                classed("MsiDialogCloseClass"),
            ),
            ("installers.windows-update", exe("wusa.exe")),
            ("installers.inno-setup", classed("TWizardForm")),
            ("installers.smart-install-maker", classed("obj_App")),
            ("installers.smart-install-maker", classed("obj_Form")),
            ("installers.gdebi", desktop("gdebi")),
            ("installers.captain", linux_class("captain")),
            (
                "system-prompts.windows-security",
                exe("CredentialUIBroker.exe"),
            ),
            (
                "system-prompts.git-credential-manager",
                exe("git-credential-manager.exe"),
            ),
            (
                "system-prompts.kde-polkit",
                linux_class("polkit-kde-authentication-agent-1"),
            ),
            (
                "system-prompts.kde-polkit",
                desktop("org.kde.polkit-kde-authentication-agent-1"),
            ),
            (
                "file-dialogs.copy-progress",
                classed("OperationStatusWindow"),
            ),
            ("file-dialogs.windows-dialogs", classed("#32770")),
            (
                "file-dialogs.gtk-portal",
                linux_class("xdg-desktop-portal-gtk"),
            ),
            (
                "file-dialogs.gnome-portal",
                desktop("xdg-desktop-portal-gnome"),
            ),
            (
                "file-dialogs.kde-portal",
                linux_class("xdg-desktop-portal-kde"),
            ),
            (
                "file-dialogs.kde-portal",
                desktop("org.freedesktop.impl.portal.desktop.kde"),
            ),
            ("launchers.raycast", bundle("com.raycast.macos")),
            ("launchers.alfred", bundle("com.runningwithcrayons.Alfred")),
            (
                "launchers.alfred",
                bundle("com.runningwithcrayons.Alfred-Preferences"),
            ),
            (
                "launchers.powertoys-run",
                exe("PowerToys.PowerLauncher.exe"),
            ),
            (
                "launchers.command-palette",
                aumid("Microsoft.CommandPalette_8wekyb3d8bbwe!App"),
            ),
            ("launchers.command-palette", exe("Microsoft.CmdPal.UI.exe")),
            ("launchers.ueli", exe("ueli.exe")),
            ("launchers.ulauncher", desktop("io.ulauncher.Ulauncher")),
            ("launchers.vicinae", desktop("vicinae")),
            ("launchers.albert", linux_class("albert")),
        ]
    }

    #[test]
    fn every_entry_excludes_its_windows_until_it_or_its_group_is_switched_off() {
        let defaults = TilingConfig::default();
        let windows = every_window();
        for (id, window) in &windows {
            assert!(window.excluded(&defaults), "{id}");
            assert!(!window.excluded(&without(&[id])), "{id} off");
            let group = id.split('.').next().unwrap();
            assert!(!window.excluded(&without(&[group])), "{group} off");
        }
        for group in GROUPS {
            for entry in group.entries {
                assert!(
                    windows.iter().any(|(id, _)| *id == entry.id),
                    "{}",
                    entry.id
                );
                assert!(entry.id.starts_with(&format!("{}.", group.id)));
            }
        }
    }

    #[test]
    fn similar_windows_stay_managed() {
        let defaults = TilingConfig::default();
        for (name, window) in [
            ("File Explorer", titled("explorer.exe", "Documents")),
            (
                "a folder named after Control Panel",
                titled("explorer.exe", "Control Panel backups"),
            ),
            (
                "a page about Control Panel",
                titled("msedge.exe", "Control Panel"),
            ),
            (
                "Calculator",
                aumid("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"),
            ),
            (
                "Photos",
                aumid("Microsoft.Windows.Photos_8wekyb3d8bbwe!App"),
            ),
            ("the shared frame process", exe("ApplicationFrameHost.exe")),
            ("another msiexec", exe("not-msiexec.exe")),
            ("System Information", bundle("com.apple.SystemProfiler")),
            ("Raycast Notes", bundle("com.raycast.macos.notes")),
            ("GNOME Files", desktop("org.gnome.Nautilus")),
            ("Albert Heijn", desktop("albert-heijn")),
            ("a resizable window", classed("Notepad")),
        ] {
            assert!(!window.excluded(&defaults), "{name}");
        }
    }

    #[test]
    fn fixed_size_windows_are_excluded_until_the_group_is_off() {
        let window = || fixed(exe("calc-classic.exe"));
        assert!(window().excluded(&TilingConfig::default()));
        assert!(!window().excluded(&without(&["fixed-size-windows"])));
        assert!(
            !fixed(classed("TWizardForm")).excluded(&without(&["installers.inno-setup"])),
            "a named entry decides for its own fixed-size windows"
        );
    }

    #[test]
    fn the_users_own_rules_win() {
        let raycast = || bundle("com.raycast.macos");
        let floating = config(json!({"float": [{"bundleId": "com.raycast.macos"}]}));
        assert!(!raycast().excluded(&floating));
        assert!(floating.floats_app(raycast().app()));
        let excluded = config(json!({
            "exclude": [{"bundleId": "com.raycast.macos"}],
            "builtInExclusions": {"off": ["launchers"]}
        }));
        assert!(raycast().excluded(&excluded));
        assert!(excluded.excludes_by_rule(raycast().app()));
        assert!(!TilingConfig::default().excludes_by_rule(raycast().app()));
    }

    #[test]
    fn a_chosen_overlay_app_is_not_left_out() {
        let ueli = exe("ueli.exe");
        let defaults = TilingConfig::default();
        assert!(defaults.excludes_beside_overlay(ueli.app(), ""));
        assert!(!defaults.excludes_beside_overlay(ueli.app(), "ueli.exe"));
        let ruled = config(json!({"exclude": [{"exe": "ueli.exe"}]}));
        assert!(ruled.excludes_beside_overlay(ueli.app(), "ueli.exe"));
    }

    #[test]
    fn each_platform_lists_only_its_own_entries() {
        let listed = |platform| {
            BuiltInExclusions {
                off: vec!["launchers".into(), "installers.inno-setup".into()],
            }
            .listed_for(platform)
        };
        let ids = |platform| {
            listed(platform)
                .iter()
                .map(|group| group.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(Macos), ["system-settings", "installers", "launchers"]);
        assert_eq!(ids(Windows).len(), 6);
        assert_eq!(ids(Linux).len(), 6);
        let windows = listed(Windows);
        assert!(!windows[4].on);
        assert!(windows[4].entries.iter().all(|entry| entry.on));
        assert!(windows[1].on);
        let off: Vec<_> = windows[1]
            .entries
            .iter()
            .filter(|entry| !entry.on)
            .map(|entry| entry.id)
            .collect();
        assert_eq!(off, ["installers.inno-setup"]);
    }

    #[test]
    fn only_switched_off_ids_are_saved_and_unknown_ones_are_kept() {
        let before = json!({"inner": 4, "builtInExclusions": {"off": ["later.entry"]}});
        let off = switch(Some(before.clone()), "launchers", false).unwrap();
        assert_eq!(
            off,
            json!({"inner": 4, "builtInExclusions": {"off": ["later.entry", "launchers"]}})
        );
        assert_eq!(
            switch(Some(off.clone()), "launchers", false).unwrap(),
            off,
            "switching off twice saves one ID"
        );
        assert_eq!(switch(Some(off), "launchers", true).unwrap(), before);
        let alone = switch(None, "installers.gdebi", false).unwrap();
        assert_eq!(
            alone,
            json!({"builtInExclusions": {"off": ["installers.gdebi"]}})
        );
        assert_eq!(
            switch(Some(alone), "installers.gdebi", true).unwrap(),
            json!({})
        );
        assert!(switch(None, "later.entry", false).is_err());
        assert!(switch(Some(json!({"builtInExclusions": []})), "launchers", false).is_err());
    }

    #[test]
    fn control_panel_keeps_its_title_while_you_browse_it() {
        assert_eq!(
            lasting_title("Documents", "Control Panel".into()),
            "Control Panel"
        );
        assert_eq!(
            lasting_title("Control Panel", "Programs and Features".into()),
            "Control Panel"
        );
        assert_eq!(lasting_title("Documents", "Music".into()), "Music");
    }
}
