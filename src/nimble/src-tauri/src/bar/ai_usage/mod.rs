#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

pub(crate) mod accounts;
mod model;
pub(in crate::bar) mod providers;
mod schedule;
mod state;
mod view;
mod worker;

use serde::{Deserialize, Serialize};
#[cfg(any(target_os = "macos", target_os = "linux"))]
use tauri::Manager;

pub(super) use state::Changes;
pub(crate) use state::Usage;
pub(super) use worker::clock;
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub(super) use worker::{catch_up_panel, configured, send_current, start};
pub(super) use worker::{needs_catch_up, set_visible, shows_widget};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(default, rename_all = "camelCase")]
pub struct AiUsageSettings {
    /// Accounts the user tracks, in the order they added them.
    pub accounts: Vec<AiAccount>,
    /// Older settings listed one sign-in per provider. Each becomes an account
    /// whose id is the provider id, so its cached reading carries over.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub providers: Vec<ProviderId>,
    #[serde(deserialize_with = "check_interval")]
    #[schemars(extend("enum" = [1, 2, 5, 10, 15, 30]))]
    pub interval_minutes: u8,
    pub display: AiUsageDisplay,
}

impl Default for AiUsageSettings {
    fn default() -> Self {
        Self {
            accounts: Vec::new(),
            providers: Vec::new(),
            interval_minutes: 5,
            display: AiUsageDisplay::ByProvider,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AiAccount {
    /// Stable identity for this account's readings, errors and retry state.
    #[schemars(length(min = 1, max = 64))]
    pub id: String,
    pub provider: ProviderId,
    /// The name Nimble chose from the connected identity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nickname: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub paused: bool,
    /// The Codex profile folder (`CODEX_HOME`) this account signs in with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    /// The subscription this account connected to, used to spot duplicates.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity: Option<String>,
}

/// One account the worker checks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Tracked {
    pub id: String,
    pub provider: ProviderId,
    pub name: String,
    pub profile: Option<std::path::PathBuf>,
}

impl AiAccount {
    fn shown_name(&self) -> String {
        [&self.nickname, &self.name]
            .into_iter()
            .flatten()
            .map(|name| name.trim())
            .find(|name| !name.is_empty())
            .unwrap_or(self.provider.name())
            .to_owned()
    }
}

impl AiUsageSettings {
    pub(super) fn tracked_as(&self, identity: &str, except: &str) -> Option<String> {
        self.accounts
            .iter()
            .find(|account| account.id != except && account.identity.as_deref() == Some(identity))
            .map(AiAccount::shown_name)
    }

    /// Accounts to check, without paused or repeated ones. Old provider
    /// selections become accounts keyed by the provider id.
    pub(super) fn tracked(&self) -> Vec<Tracked> {
        let mut seen = std::collections::BTreeSet::new();
        let legacy = self.providers.iter().map(|&provider| AiAccount {
            id: provider.id().to_owned(),
            provider,
            name: None,
            nickname: None,
            paused: false,
            profile: None,
            identity: None,
        });
        self.accounts
            .iter()
            .cloned()
            .chain(legacy)
            .filter(|account| !account.id.trim().is_empty() && seen.insert(account.id.clone()))
            .filter(|account| !account.paused)
            .map(|account| Tracked {
                name: account.shown_name(),
                profile: account
                    .profile
                    .filter(|profile| {
                        matches!(account.provider, ProviderId::Codex) && !profile.is_empty()
                    })
                    .map(std::path::PathBuf::from),
                id: account.id,
                provider: account.provider,
            })
            .collect()
    }
}

fn check_interval<'de, D: serde::Deserializer<'de>>(input: D) -> Result<u8, D::Error> {
    let minutes = u8::deserialize(input)?;
    if [1, 2, 5, 10, 15, 30].contains(&minutes) {
        Ok(minutes)
    } else {
        Err(serde::de::Error::custom(
            "AI usage interval must be 1, 2, 5, 10, 15 or 30 minutes",
        ))
    }
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize, schemars::JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum ProviderId {
    Claude,
    Codex,
    Copilot,
    Antigravity,
}

impl ProviderId {
    pub(super) fn id(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::Copilot => "copilot",
            Self::Antigravity => "antigravity",
        }
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Claude => "Claude",
            Self::Codex => "Codex",
            Self::Copilot => "GitHub Copilot",
            Self::Antigravity => "Antigravity",
        }
    }
}

#[derive(
    Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum AiUsageDisplay {
    Lowest,
    #[default]
    ByProvider,
    Numbers,
}

pub(super) const WIDGET: &str = "ai";

#[tauri::command]
pub(crate) fn ai_usage(window: tauri::WebviewWindow) -> Result<Usage, String> {
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        #[cfg(target_os = "linux")]
        if !worker::started(window.app_handle()) {
            return Err(crate::bar::window::UNSUPPORTED.into());
        }
        if !window.label().starts_with("bar-") && window.label() != "main" {
            return Err("This window has no Workspace bar.".into());
        }
        Ok(worker::current_with_providers(window.app_handle()))
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = window;
        Err(crate::bar::window::UNSUPPORTED.into())
    }
}

#[tauri::command]
pub(crate) fn ai_usage_refresh(window: tauri::WebviewWindow) -> Result<(), String> {
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        #[cfg(target_os = "linux")]
        if !worker::started(window.app_handle()) {
            return Err(crate::bar::window::UNSUPPORTED.into());
        }
        let app = window.app_handle().clone();
        if !super::registry::has_detail(&app, window.label(), super::panels::PanelId::AiUsage) {
            return Err("Open the AI usage panel to refresh it.".into());
        }
        worker::refresh(&app)
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = window;
        Err(crate::bar::window::UNSUPPORTED.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::settings;
    use serde_json::json;

    #[test]
    fn checks_the_provider_settings_and_ignores_old_commands() {
        let defaults: AiUsageSettings =
            serde_json::from_value(json!({"refreshCommand": "old-script"})).unwrap();
        assert!(defaults.providers.is_empty() && defaults.accounts.is_empty());
        assert_eq!(defaults.interval_minutes, 5);
        assert_eq!(defaults.display, AiUsageDisplay::ByProvider);
        let saved: AiUsageSettings = serde_json::from_value(json!({"display": "lowest"})).unwrap();
        assert_eq!(saved.display, AiUsageDisplay::Lowest);
        let configured: AiUsageSettings = serde_json::from_value(json!({
            "providers": ["claude", "codex", "copilot", "antigravity"],
            "intervalMinutes": 2, "display": "byProvider"
        }))
        .unwrap();
        assert_eq!(configured.providers.len(), 4);
        assert_eq!(configured.interval_minutes, 2);
        assert_eq!(configured.display, AiUsageDisplay::ByProvider);
        for invalid in [
            json!({"accounts": [{"provider": "codex"}]}),
            json!({"accounts": [{"id": "codex-2", "provider": "script"}]}),
            json!({"intervalMinutes": 0}),
            json!({"intervalMinutes": 3}),
            json!({"providers": ["script"]}),
            json!({"display": "each"}),
        ] {
            assert!(settings::check_settings(&json!({"aiUsage": invalid})).is_err());
        }
    }

    #[test]
    fn old_provider_selections_become_accounts_keyed_by_provider() {
        let old: AiUsageSettings = serde_json::from_value(json!({
            "providers": ["claude", "codex"], "intervalMinutes": 15, "display": "lowest"
        }))
        .unwrap();
        let tracked = old.tracked();
        assert_eq!(
            tracked
                .iter()
                .map(|account| (account.id.as_str(), account.name.as_str()))
                .collect::<Vec<_>>(),
            [("claude", "Claude"), ("codex", "Codex")]
        );
        assert_eq!(old.interval_minutes, 15);
        assert_eq!(old.display, AiUsageDisplay::Lowest);
    }

    #[test]
    fn accounts_use_their_nickname_and_skip_paused_and_repeated_ones() {
        let settings: AiUsageSettings = serde_json::from_value(json!({
            "accounts": [
                {"id": "codex", "provider": "codex", "name": "Codex · me@example.com"},
                {"id": "codex-2", "provider": "codex", "name": "Codex · me@example.com (Team)",
                 "nickname": " Work ", "profile": "/profiles/work"},
                {"id": "codex-3", "provider": "codex", "paused": true},
                {"id": "codex-2", "provider": "codex"},
                {"id": "claude", "provider": "claude", "profile": "/ignored"}
            ],
            "providers": ["codex", "copilot"]
        }))
        .unwrap();
        let tracked = settings.tracked();
        let summary: Vec<_> = tracked
            .iter()
            .map(|account| {
                (
                    account.id.as_str(),
                    account.name.as_str(),
                    account.profile.is_some(),
                )
            })
            .collect();
        assert_eq!(
            summary,
            [
                ("codex", "Codex · me@example.com", false),
                ("codex-2", "Work", true),
                ("claude", "Claude", false),
                ("copilot", "GitHub Copilot", false),
            ]
        );
    }
}
