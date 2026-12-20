#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use serde::Serialize;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Overview {
    pub displays: Vec<OverviewDisplay>,
    /// The direct key bound to Choose Workspace layout, for the header hint.
    pub layout_chord: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct OverviewDisplay {
    pub id: Option<String>,
    pub name: String,
    pub workspaces: Vec<OverviewWorkspace>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OverviewWorkspace {
    pub name: String,
    pub showing: bool,
    pub windows: usize,
    pub chord: Option<String>,
    pub layout: crate::tiling::tree::Mode,
    pub zone_layout_name: Option<String>,
    pub layout_override: bool,
    /// The Workspace's undo steps by name, the next one to undo first.
    pub undo_steps: Vec<String>,
    /// Its redo steps by name, the next one to redo first.
    pub redo_steps: Vec<String>,
}
