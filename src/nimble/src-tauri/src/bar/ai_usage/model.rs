use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Provider {
    pub name: Option<String>,
    /// Which integration this account uses, such as `codex`.
    pub provider: Option<String>,
    pub detail: Option<String>,
    pub checked_at: Option<i64>,
    #[serde(skip)]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry_at: Option<i64>,
    /// The last check needs the user to sign in again.
    #[serde(skip)]
    pub sign_in: bool,
    pub limits: Vec<Limit>,
    pub resets: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Limit {
    pub name: String,
    pub group: Option<String>,
    pub remaining: f64,
    pub resets_at: Option<i64>,
    pub window_seconds: Option<i64>,
}

impl Provider {
    pub(super) fn worth_saving(&self) -> bool {
        self.retry_at.is_some() || (self.checked_at.is_some() && !self.limits.is_empty())
    }
}

pub(super) type Readings = BTreeMap<String, Provider>;
