use super::panels::PanelId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReadingKind {
    System,
    Device,
    AiUsage,
    Watched,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PanelSpec {
    pub id: PanelId,
    pub command: Option<&'static str>,
    pub panel_name: &'static str,
    pub width: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Widget {
    pub id: &'static str,
    pub name: &'static str,
    pub panel: Option<PanelSpec>,
    pub reading: Option<ReadingKind>,
    pub opt_in: bool,
    pub windows: bool,
}

impl Widget {
    pub(crate) const fn draws(self) -> bool {
        self.windows || cfg!(not(target_os = "windows"))
    }
}

pub(crate) const WIDGETS: [Widget; 12] = [
    Widget {
        id: "frontApp",
        name: "Front app",
        panel: None,
        reading: None,
        opt_in: false,
        windows: true,
    },
    Widget {
        id: "workspaces",
        name: "Workspaces",
        panel: Some(PanelSpec {
            id: PanelId::Overview,
            command: Some("overview"),
            panel_name: "overview",
            width: 720,
        }),
        reading: None,
        opt_in: false,
        windows: true,
    },
    Widget {
        id: "cpu",
        name: "CPU",
        panel: Some(PanelSpec {
            id: PanelId::Cpu,
            command: Some("cpu"),
            panel_name: "cpu",
            width: 380,
        }),
        reading: Some(ReadingKind::System),
        opt_in: false,
        windows: true,
    },
    Widget {
        id: "memory",
        name: "Memory",
        panel: Some(PanelSpec {
            id: PanelId::Memory,
            command: Some("memory"),
            panel_name: "memory",
            width: 380,
        }),
        reading: Some(ReadingKind::System),
        opt_in: false,
        windows: true,
    },
    Widget {
        id: "ai",
        name: "AI usage",
        panel: Some(PanelSpec {
            id: PanelId::AiUsage,
            command: Some("ai"),
            panel_name: "aiUsage",
            width: 400,
        }),
        reading: Some(ReadingKind::AiUsage),
        opt_in: true,
        windows: false,
    },
    Widget {
        id: "network",
        name: "Network",
        panel: Some(PanelSpec {
            id: PanelId::Network,
            command: Some("network"),
            panel_name: "network",
            width: 320,
        }),
        reading: Some(ReadingKind::Watched),
        opt_in: true,
        windows: true,
    },
    Widget {
        id: "bluetooth",
        name: "Bluetooth",
        panel: Some(PanelSpec {
            id: PanelId::Bluetooth,
            command: Some("bluetooth"),
            panel_name: "bluetooth",
            width: 340,
        }),
        reading: Some(ReadingKind::Watched),
        opt_in: true,
        windows: true,
    },
    Widget {
        id: "teams",
        name: "Teams",
        panel: Some(PanelSpec {
            id: PanelId::Teams,
            command: Some("teams"),
            panel_name: "teams",
            width: 300,
        }),
        reading: Some(ReadingKind::Watched),
        opt_in: true,
        windows: true,
    },
    Widget {
        id: "github",
        name: "GitHub",
        panel: Some(PanelSpec {
            id: PanelId::Github,
            command: Some("github"),
            panel_name: "github",
            width: 396,
        }),
        reading: Some(ReadingKind::Watched),
        opt_in: true,
        windows: true,
    },
    Widget {
        id: "battery",
        name: "Battery",
        panel: Some(PanelSpec {
            id: PanelId::Battery,
            command: Some("battery"),
            panel_name: "battery",
            width: 340,
        }),
        reading: Some(ReadingKind::Device),
        opt_in: false,
        windows: true,
    },
    Widget {
        id: "volume",
        name: "Volume",
        panel: Some(PanelSpec {
            id: PanelId::Volume,
            command: Some("volume"),
            panel_name: "volume",
            width: 320,
        }),
        reading: Some(ReadingKind::Device),
        opt_in: false,
        windows: true,
    },
    Widget {
        id: "clock",
        name: "Clock",
        panel: Some(PanelSpec {
            id: PanelId::Clock,
            command: Some("clock"),
            panel_name: "clock",
            width: 312,
        }),
        reading: Some(ReadingKind::Device),
        opt_in: false,
        windows: true,
    },
];

const fn ids() -> [&'static str; WIDGETS.len()] {
    let mut out = [""; WIDGETS.len()];
    let mut index = 0;
    while index < WIDGETS.len() {
        out[index] = WIDGETS[index].id;
        index += 1;
    }
    out
}

pub(crate) const IDS: [&str; WIDGETS.len()] = ids();

pub(crate) fn find(id: &str) -> Option<Widget> {
    WIDGETS.iter().copied().find(|widget| widget.id == id)
}

pub(crate) fn command_of(panel: PanelId) -> Option<&'static str> {
    by_panel(panel)?.panel?.command
}

pub(crate) fn by_panel(panel: PanelId) -> Option<Widget> {
    WIDGETS
        .iter()
        .copied()
        .find(|widget| widget.panel.is_some_and(|spec| spec.id == panel))
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn panel_width(panel: PanelId) -> f64 {
    f64::from(
        by_panel(panel)
            .and_then(|widget| widget.panel)
            .map_or(320, |spec| spec.width),
    )
}

pub(crate) fn by_panel_name(name: &str) -> Option<Widget> {
    WIDGETS
        .iter()
        .copied()
        .find(|widget| widget.panel.is_some_and(|spec| spec.panel_name == name))
}

pub(crate) fn panel_command(name: &str) -> Option<&'static str> {
    WIDGETS.iter().find_map(|widget| {
        let spec = widget.panel?;
        (spec.command == Some(name)).then_some(spec.panel_name)
    })
}

#[cfg(test)]
pub(crate) fn opt_in() -> impl Iterator<Item = Widget> {
    WIDGETS.iter().copied().filter(|widget| widget.opt_in)
}

pub(crate) fn watched() -> impl Iterator<Item = (PanelId, &'static str)> {
    WIDGETS.iter().filter_map(|widget| {
        (widget.reading == Some(ReadingKind::Watched))
            .then(|| Some((widget.panel?.id, widget.id)))?
    })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::tiling::actions::Action;

    fn typescript_widget_ids(source: &str) -> Vec<String> {
        let start = source
            .find("export const WIDGETS")
            .expect("WIDGETS table in TypeScript");
        let after = &source[start..];
        let end = after.find("\n];").expect("end of WIDGETS table");
        after[..end]
            .lines()
            .filter_map(|line| {
                let (_, rest) = line.split_once("id: \"")?;
                let (id, _) = rest.split_once('"')?;
                Some(id.to_owned())
            })
            .collect()
    }

    #[test]
    fn rust_and_typescript_tables_list_the_same_widget_ids() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/bar/widgets.ts");
        let source = std::fs::read_to_string(&path).unwrap();
        let ts_ids = typescript_widget_ids(&source);
        let rust_ids: Vec<&str> = IDS.to_vec();
        assert_eq!(ts_ids, rust_ids);
    }

    #[test]
    fn every_panel_command_parses_and_resolves_to_its_panel() {
        for widget in WIDGETS {
            let Some(spec) = widget.panel else {
                assert_eq!(Action::parse(&format!("bar-panel {}", widget.id)), None);
                continue;
            };
            let Some(command) = spec.command else {
                continue;
            };
            assert_eq!(
                Action::parse(&format!("bar-panel {command}")),
                Some(Action::BarPanel(spec.panel_name)),
                "{command}"
            );
            let parsed: PanelId =
                serde_json::from_str(&format!("\"{}\"", spec.panel_name)).unwrap();
            assert_eq!(parsed, spec.id, "{command}");
        }
        assert_eq!(
            Action::parse("bar-panel github"),
            Some(Action::BarPanel("github"))
        );
        assert_eq!(
            by_panel(PanelId::Github).map(|widget| (widget.id, widget.opt_in)),
            Some(("github", true))
        );
    }

    #[test]
    fn module_widget_constants_match_the_table() {
        for (id, panel) in [
            (crate::bar::ai_usage::WIDGET, PanelId::AiUsage),
            (crate::bar::network::WIDGET, PanelId::Network),
            (crate::bar::bluetooth::WIDGET, PanelId::Bluetooth),
            (crate::bar::teams::WIDGET, PanelId::Teams),
            (crate::bar::github::WIDGET, PanelId::Github),
        ] {
            assert_eq!(by_panel(panel).map(|widget| widget.id), Some(id));
        }
    }
}
