use serde::{Deserialize, Serialize};

use super::calendar;
use super::counts::{Counts, LAYOUTS, PANELS};
use crate::update::UpdateChannel;
use crate::wayland::Session;

const SCHEMA: u8 = 1;
const OWN: &str = "custom";
const THEMES: [&str; 9] = [
    "monolith",
    "ember",
    "halo",
    "capsule",
    "overdrive",
    "orchid",
    "folio",
    "transit",
    "tide",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Route {
    Quick,
    Custom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(super) enum LinuxDesktop {
    X11,
    Wayland(Option<Session>),
}

impl LinuxDesktop {
    const fn name(self) -> &'static str {
        match self {
            Self::X11 => "x11",
            Self::Wayland(Some(Session::Gnome)) => "gnome-wayland",
            Self::Wayland(Some(Session::Kde)) => "kde-wayland",
            Self::Wayland(Some(Session::Sway)) => "sway",
            Self::Wayland(Some(Session::Hyprland)) => "hyprland",
            Self::Wayland(None) => "other-wayland",
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct Facts {
    pub version: semver::Version,
    pub channel: UpdateChannel,
    pub displays: usize,
    pub desktop: Option<LinuxDesktop>,
    pub theme: String,
    pub widgets: Vec<String>,
    pub window_management: bool,
    pub hyper_key: bool,
    pub focus_highlight: bool,
    pub workspaces: usize,
    pub benches: usize,
    pub leader_cuts: usize,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Dates {
    pub today: i64,
    pub installed: Option<i64>,
    pub last_sent: Option<i64>,
}

#[derive(Debug, Serialize)]
pub(super) struct Summary {
    schema: u8,
    app: App,
    system: System,
    install: Install,
    setup: Setup,
    used: Used,
    health: Health,
}

#[derive(Debug, Serialize)]
struct App {
    version: String,
    channel: &'static str,
}

#[derive(Debug, Serialize)]
struct System {
    os: &'static str,
    displays: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    desktop: Option<&'static str>,
}

#[derive(Debug, Serialize)]
struct Install {
    age: &'static str,
    first_this_week: bool,
    first_this_month: bool,
}

#[derive(Debug, Serialize)]
struct Setup {
    route: &'static str,
    theme: &'static str,
    widgets: Vec<&'static str>,
    window_management: bool,
    hyper_key: bool,
    focus_highlight: bool,
    workspaces: &'static str,
    benches: &'static str,
    leader_cuts: &'static str,
}

#[derive(Debug, Serialize)]
struct Used {
    workspace_switch: &'static str,
    window_focus_move: &'static str,
    snap: &'static str,
    leader_cut: &'static str,
    bench_open: &'static str,
    cli: &'static str,
    layouts: Vec<&'static str>,
    panels_opened: Vec<&'static str>,
}

#[derive(Debug, Serialize)]
struct Health {
    unclean_exit: bool,
    config_error: bool,
    permission_missing: bool,
}

impl Summary {
    pub fn build(facts: &Facts, dates: Dates, route: Option<Route>, counts: &Counts) -> Self {
        let version = &facts.version;
        Self {
            schema: SCHEMA,
            app: App {
                version: format!("{}.{}.{}", version.major, version.minor, version.patch),
                channel: match facts.channel {
                    UpdateChannel::Stable => "stable",
                    UpdateChannel::Edge => "edge",
                },
            },
            system: System {
                os: if cfg!(target_os = "windows") {
                    "windows"
                } else if cfg!(target_os = "macos") {
                    "macos"
                } else {
                    "linux"
                },
                displays: match facts.displays {
                    0 | 1 => "1",
                    2 => "2",
                    _ => "3+",
                },
                desktop: facts.desktop.map(LinuxDesktop::name),
            },
            install: Install {
                age: age(dates),
                first_this_week: is_first(dates, calendar::week),
                first_this_month: is_first(dates, calendar::month),
            },
            setup: Setup {
                route: match route {
                    Some(Route::Quick) => "quick",
                    Some(Route::Custom) => "custom",
                    None => "unknown",
                },
                theme: listed(&THEMES, |theme| facts.theme == theme)
                    .first()
                    .copied()
                    .unwrap_or(OWN),
                widgets: listed(&crate::bar::widgets::IDS, |id| {
                    facts.widgets.iter().any(|shown| shown == id)
                }),
                window_management: facts.window_management,
                hyper_key: facts.hyper_key,
                focus_highlight: facts.focus_highlight,
                workspaces: amount(facts.workspaces),
                benches: amount(facts.benches),
                leader_cuts: amount(facts.leader_cuts),
            },
            used: Used {
                workspace_switch: uses(counts.workspace_switch),
                window_focus_move: uses(counts.window_focus_move),
                snap: uses(counts.snap),
                leader_cut: uses(counts.leader_cut),
                bench_open: uses(counts.bench_open),
                cli: uses(counts.cli),
                layouts: listed(&LAYOUTS, |name| counts.layouts.contains(name)),
                panels_opened: listed(&PANELS, |name| counts.panels_opened.contains(name)),
            },
            health: Health {
                unclean_exit: counts.unclean_exit,
                config_error: counts.config_error,
                permission_missing: counts.permission_missing,
            },
        }
    }

    pub fn json(&self) -> String {
        serde_json::to_string_pretty(self).expect("a summary of fixed values serialises")
    }
}

fn listed(names: &[&'static str], wanted: impl Fn(&str) -> bool) -> Vec<&'static str> {
    names.iter().copied().filter(|name| wanted(name)).collect()
}

fn age(dates: Dates) -> &'static str {
    match dates.installed.map(|installed| dates.today - installed) {
        None => "unknown",
        Some(..7) => "under 1 week",
        Some(7..28) => "1-4 weeks",
        Some(28..91) => "1-3 months",
        Some(91..) => "3+ months",
    }
}

fn is_first<T: PartialEq>(dates: Dates, period: impl Fn(i64) -> T) -> bool {
    dates
        .last_sent
        .is_none_or(|sent| period(sent) != period(dates.today))
}

const fn amount(count: usize) -> &'static str {
    match count {
        0 => "0",
        1 => "1",
        2..=5 => "2-5",
        6..=20 => "6-20",
        _ => "21+",
    }
}

const fn uses(count: u32) -> &'static str {
    match count {
        0 => "none",
        1 => "1",
        2..=9 => "2-9",
        10..=49 => "10-49",
        _ => "50+",
    }
}

#[cfg(test)]
pub(super) mod tests {
    use serde_json::{Value, json};

    use super::*;

    pub(in crate::statistics) fn facts() -> Facts {
        Facts {
            version: semver::Version::new(0, 48, 2),
            channel: UpdateChannel::Edge,
            displays: 2,
            desktop: None,
            theme: "halo".into(),
            widgets: vec!["clock".into(), "ai".into()],
            window_management: true,
            hyper_key: false,
            focus_highlight: true,
            workspaces: 4,
            benches: 0,
            leader_cuts: 21,
        }
    }

    fn built(facts: &Facts, dates: Dates, counts: &Counts) -> Value {
        serde_json::from_str(&Summary::build(facts, dates, Some(Route::Quick), counts).json())
            .unwrap()
    }

    const FRESH: Dates = Dates {
        today: 100,
        installed: Some(100),
        last_sent: None,
    };

    #[test]
    fn a_summary_holds_every_field_the_worker_lists_and_no_other() {
        let mut counts = Counts {
            workspace_switch: 50,
            window_focus_move: 9,
            snap: 1,
            leader_cut: 10,
            config_error: true,
            ..Counts::default()
        };
        counts
            .layouts
            .extend(["zones".into(), "main-and-stack".into()]);
        counts
            .panels_opened
            .extend(["overview".into(), "ai".into()]);
        let os = std::env::consts::OS;
        assert_eq!(
            built(&facts(), FRESH, &counts),
            json!({
                "schema": 1,
                "app": { "version": "0.48.2", "channel": "edge" },
                "system": { "os": os, "displays": "2" },
                "install": { "age": "under 1 week", "first_this_week": true, "first_this_month": true },
                "setup": {
                    "route": "quick", "theme": "halo", "widgets": ["ai", "clock"],
                    "window_management": true, "hyper_key": false, "focus_highlight": true,
                    "workspaces": "2-5", "benches": "0", "leader_cuts": "21+"
                },
                "used": {
                    "workspace_switch": "50+", "window_focus_move": "2-9", "snap": "1",
                    "leader_cut": "10-49", "bench_open": "none", "cli": "none",
                    "layouts": ["main-and-stack", "zones"], "panels_opened": ["overview", "ai"]
                },
                "health": { "unclean_exit": false, "config_error": true, "permission_missing": false }
            })
        );
    }

    #[test]
    fn names_the_user_made_never_leave_the_computer() {
        let mut facts = facts();
        facts.theme = "acme-secret-theme".into();
        facts.widgets.push("acme-secret-widget".into());
        facts.version = "0.48.2-acme+secret".parse().unwrap();
        let mut counts = Counts::default();
        counts.layouts.insert("acme-secret-layout".into());
        counts.panels_opened.insert("acme-secret-panel".into());
        let sent = built(&facts, FRESH, &counts);
        assert!(!sent.to_string().contains("acme"), "{sent}");
        assert_eq!(sent["setup"]["theme"], "custom");
        assert_eq!(sent["setup"]["widgets"], json!(["ai", "clock"]));
        assert_eq!(sent["app"]["version"], "0.48.2");
        assert_eq!(sent["used"]["layouts"], json!([]));
    }

    #[test]
    fn the_fixed_lists_match_nimble_s_own_names() {
        let themes: Vec<_> = crate::bar::theme_ids().collect();
        assert_eq!(themes, THEMES);
        let layouts = crate::tiling::tree::Mode::ALL.map(super::super::layout_name);
        assert_eq!(layouts, LAYOUTS);
        for layout in LAYOUTS {
            assert!(
                crate::tiling::actions::Action::parse(&format!("layout {layout}")).is_some(),
                "{layout}"
            );
        }
        for panel in PANELS {
            assert!(
                crate::tiling::actions::Action::parse(&format!("bar-panel {panel}")).is_some(),
                "{panel}"
            );
        }
        assert_eq!(
            crate::bar::widgets::IDS,
            [
                "frontApp",
                "workspaces",
                "cpu",
                "memory",
                "ai",
                "network",
                "bluetooth",
                "teams",
                "github",
                "battery",
                "volume",
                "clock"
            ]
        );
    }

    #[test]
    fn linux_desktops_are_sent_by_kind() {
        let name = |desktop| {
            let facts = Facts {
                desktop: Some(desktop),
                ..facts()
            };
            built(&facts, FRESH, &Counts::default())["system"]["desktop"].clone()
        };
        assert_eq!(name(LinuxDesktop::X11), "x11");
        for (session, sent) in [
            (Some(Session::Gnome), "gnome-wayland"),
            (Some(Session::Kde), "kde-wayland"),
            (Some(Session::Sway), "sway"),
            (Some(Session::Hyprland), "hyprland"),
            (None, "other-wayland"),
        ] {
            assert_eq!(name(LinuxDesktop::Wayland(session)), sent);
        }
    }

    #[test]
    fn displays_and_install_age_are_sent_as_ranges() {
        for (displays, sent) in [(0, "1"), (1, "1"), (2, "2"), (3, "3+"), (6, "3+")] {
            let facts = Facts {
                displays,
                ..facts()
            };
            assert_eq!(
                built(&facts, FRESH, &Counts::default())["system"]["displays"],
                sent
            );
        }
        for (days, sent) in [
            (0, "under 1 week"),
            (6, "under 1 week"),
            (7, "1-4 weeks"),
            (27, "1-4 weeks"),
            (28, "1-3 months"),
            (90, "1-3 months"),
            (91, "3+ months"),
        ] {
            let dates = Dates {
                today: 100 + days,
                ..FRESH
            };
            assert_eq!(age(dates), sent, "{days}");
        }
        assert_eq!(
            age(Dates {
                installed: None,
                ..FRESH
            }),
            "unknown"
        );
    }

    #[test]
    fn the_first_summary_of_a_week_and_month_says_so() {
        let tuesday_22_december_2026 = 20_809;
        let flags = |last_sent: i64, today: i64| {
            let dates = Dates {
                today,
                installed: None,
                last_sent: Some(last_sent),
            };
            let install = built(&facts(), dates, &Counts::default())["install"].clone();
            (
                install["first_this_week"].as_bool().unwrap(),
                install["first_this_month"].as_bool().unwrap(),
            )
        };
        let today = tuesday_22_december_2026;
        assert_eq!(flags(today - 1, today), (false, false));
        assert_eq!(flags(today - 2, today), (true, false));
        assert_eq!(flags(today + 9, today + 10), (false, true));
        assert_eq!(flags(today, today + 14), (true, true));
    }
}
