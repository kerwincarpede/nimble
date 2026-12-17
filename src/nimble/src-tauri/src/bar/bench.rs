use serde::Serialize;

use crate::runtime::action::{AppId, Target};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum BenchMode {
    Activate,
    Switch,
    Restore,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum BenchState {
    Running,
    Cancelling,
    Finished,
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum BenchItemKind {
    App,
    Command,
    Url,
    Folder,
    Other,
}

impl BenchItemKind {
    pub(crate) fn from_target(target: &Target) -> Self {
        match target {
            Target::App { .. } => Self::App,
            Target::Command { .. } => Self::Command,
            Target::Url { .. } | Target::Urls { .. } => Self::Url,
            Target::Folder { .. } => Self::Folder,
            Target::Unavailable => Self::Other,
        }
    }
}

pub(crate) fn target_app(target: &Target) -> Option<AppId> {
    match target {
        Target::App { app, .. } => Some(app.clone()),
        _ => None,
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BenchProgress {
    pub id: u32,
    pub sequence: u64,
    pub profile_id: String,
    pub profile_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub glyph: Option<String>,
    pub mode: BenchMode,
    pub state: BenchState,
    pub settled: usize,
    pub total: usize,
    pub failed: usize,
    pub unplaced: usize,
    pub unavailable: usize,
    pub layout_issue: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_kind: Option<BenchItemKind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_icon: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub landing_desk: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    pub duration_ms: u64,
}

/// A Bench whose key was just pressed, for the bars to catch before it runs.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CaughtBench {
    pub profile_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub glyph: Option<String>,
    /// When the key was pressed, in the page's clock.
    pub at: f64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::action::{CommandMode, CommandSpec};

    #[test]
    fn maps_every_target_to_a_bench_item_kind() {
        let app = AppId::BundleId {
            id: "dev.zed.Zed".into(),
        };
        let app_target = Target::App {
            app: app.clone(),
            folder: None,
            args: Vec::new(),
        };
        assert_eq!(BenchItemKind::from_target(&app_target), BenchItemKind::App);
        assert_eq!(target_app(&app_target), Some(app));
        let cmd = Target::Command {
            command: CommandSpec {
                mode: CommandMode::Shell {
                    script: "pnpm dev".into(),
                },
                cwd: None,
                env: Vec::new(),
                timeout_ms: 5000,
                max_output_bytes: 1024,
            },
        };
        assert_eq!(BenchItemKind::from_target(&cmd), BenchItemKind::Command);
        assert_eq!(target_app(&cmd), None);
        assert_eq!(
            BenchItemKind::from_target(&Target::Url {
                url: "https://example.com".into()
            }),
            BenchItemKind::Url
        );
        assert_eq!(
            BenchItemKind::from_target(&Target::Urls {
                urls: vec!["https://example.com".into()]
            }),
            BenchItemKind::Url
        );
        assert_eq!(
            BenchItemKind::from_target(&Target::Folder {
                path: "/tmp".into()
            }),
            BenchItemKind::Folder
        );
        assert_eq!(
            BenchItemKind::from_target(&Target::Unavailable),
            BenchItemKind::Other
        );
    }
}
