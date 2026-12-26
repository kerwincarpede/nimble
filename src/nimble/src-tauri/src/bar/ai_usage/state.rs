use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use super::model::Readings;
use super::providers::{Error, Reading};
use super::view::{self, ProviderView, Summary, View};
use super::{AiUsageDisplay, AiUsageSettings, ProviderId};
use crate::runtime::action::Platform;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Refresh {
    configured: bool,
    running: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Usage {
    revision: u64,
    summary: Summary,
    providers: Option<Vec<ProviderView>>,
    refresh: Refresh,
    display: AiUsageDisplay,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Changes {
    pub summary: bool,
    pub detail: bool,
}

impl Changes {
    pub(crate) fn any(self) -> bool {
        self.summary || self.detail
    }

    pub(super) fn include(&mut self, other: Self) {
        self.summary |= other.summary;
        self.detail |= other.detail;
    }
}

#[derive(Default)]
pub(super) struct State {
    readings: Readings,
    untracked: Readings,
    paused: BTreeSet<String>,
    accounts: BTreeMap<String, (ProviderId, bool)>,
    interval_minutes: u8,
    running: bool,
    display: AiUsageDisplay,
    view: View,
    revision: u64,
}

impl State {
    pub(super) fn configure(&mut self, settings: &AiUsageSettings, now: i64) -> Changes {
        self.interval_minutes = settings.interval_minutes;
        let tracked = settings.tracked();
        self.paused = settings
            .accounts
            .iter()
            .filter(|account| account.paused)
            .map(|account| account.id.clone())
            .collect();
        self.untracked.append(&mut self.readings);
        self.accounts.extend(tracked.iter().map(|account| {
            (
                account.id.clone(),
                (account.provider, account.profile.is_some()),
            )
        }));
        for account in tracked {
            let id = account.provider.id();
            let mut reading = self
                .untracked
                .remove(&account.id)
                .filter(|reading| reading.provider.as_deref().is_none_or(|kept| kept == id))
                .unwrap_or_default();
            reading.name = Some(account.name);
            reading.provider = Some(id.to_owned());
            if reading.error.is_none() && reading.retry_at.is_some_and(|at| now < at) {
                reading.error =
                    Some(Error::RateLimited.message(account.provider, Platform::current()));
            }
            self.readings.insert(account.id, reading);
        }
        let display_changed = settings.display != self.display;
        self.display = settings.display;
        let mut changes = self.recompute(now);
        if display_changed && !changes.summary {
            changes.summary = true;
            self.revision += 1;
        }
        changes
    }

    pub(super) fn checked(
        &mut self,
        account: &str,
        result: Result<Reading, Error>,
        now: i64,
    ) -> Changes {
        let (Some(provider), Some(&(id, managed))) = (
            self.readings
                .get_mut(account)
                .or_else(|| self.untracked.get_mut(account)),
            self.accounts.get(account),
        ) else {
            return Changes::default();
        };
        provider.sign_in = matches!(result, Err(Error::SignIn));
        match result {
            Ok(reading) => {
                provider.detail = reading.detail;
                provider.limits = reading.limits;
                provider.resets = reading.resets;
                provider.checked_at = Some(now);
                provider.error = None;
            }
            Err(Error::SignIn) if managed => {
                provider.error = Some(format!(
                    "Reconnect {} on the Widgets page to check limits.",
                    provider.name.as_deref().unwrap_or(id.name())
                ));
            }
            Err(error) => provider.error = Some(error.message(id, Platform::current())),
        }
        self.recompute(now)
    }

    /// Clears an account's sign-in request once the user reconnects it.
    pub(super) fn reconnected(&mut self, account: &str, now: i64) -> Changes {
        let Some(provider) = self.readings.get_mut(account) else {
            return Changes::default();
        };
        if !provider.sign_in {
            return Changes::default();
        }
        provider.sign_in = false;
        provider.error = None;
        provider.retry_at = None;
        self.recompute(now)
    }

    pub(super) fn restore(&mut self, saved: Readings) {
        for (id, provider) in saved {
            if provider.worth_saving() {
                self.readings.entry(id).or_insert(provider);
            }
        }
    }

    pub(super) fn saved(&self) -> Readings {
        self.readings
            .iter()
            .chain(
                self.untracked
                    .iter()
                    .filter(|(id, _)| self.paused.contains(*id)),
            )
            .filter(|(_, provider)| provider.worth_saving())
            .map(|(id, provider)| (id.clone(), provider.clone()))
            .collect()
    }

    pub(super) fn checked_at(&self, id: &str) -> Option<i64> {
        self.readings.get(id)?.checked_at
    }

    pub(super) fn retry_at(&self, id: &str) -> Option<i64> {
        self.readings.get(id)?.retry_at
    }

    pub(super) fn set_retry(&mut self, id: &str, at: Option<i64>, now: i64) -> Changes {
        let Some(provider) = self
            .readings
            .get_mut(id)
            .or_else(|| self.untracked.get_mut(id))
        else {
            return Changes::default();
        };
        if provider.retry_at == at {
            return Changes::default();
        }
        provider.retry_at = at;
        self.recompute(now)
    }

    pub(super) fn recompute(&mut self, now: i64) -> Changes {
        let stale_after = view::STALE_AFTER.max((i64::from(self.interval_minutes) + 1) * 60);
        let next = view::build(&self.readings, now, stale_after);
        let changes = Changes {
            summary: next.summary != self.view.summary,
            detail: next.providers != self.view.providers,
        };
        self.view = next;
        self.bump(changes)
    }

    pub(super) fn set_running(&mut self, running: bool) -> Changes {
        let changed = running != self.running;
        self.running = running;
        self.bump(Changes {
            summary: false,
            detail: changed,
        })
    }

    fn bump(&mut self, changes: Changes) -> Changes {
        if changes.any() {
            self.revision += 1;
        }
        changes
    }

    pub(super) fn usage(&self, detail: bool) -> Usage {
        Usage {
            revision: self.revision,
            summary: self.view.summary.clone(),
            providers: detail.then(|| self.view.providers.clone()),
            refresh: Refresh {
                configured: !self.readings.is_empty(),
                running: self.running,
            },
            display: self.display,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::model::Limit;
    use super::*;
    use ProviderId::Claude;

    fn reading(remaining: f64) -> Reading {
        Reading {
            detail: None,
            resets: None,
            limits: vec![Limit {
                name: "Daily".into(),
                group: None,
                remaining,
                resets_at: None,
                window_seconds: None,
            }],
        }
    }

    fn account(id: &str, provider: ProviderId) -> super::super::AiAccount {
        super::super::AiAccount {
            id: id.into(),
            provider,
            name: None,
            nickname: None,
            paused: false,
            profile: None,
            identity: None,
        }
    }

    fn configured(interval_minutes: u8) -> State {
        let mut state = State::default();
        state.configure(
            &AiUsageSettings {
                accounts: vec![account("claude", Claude)],
                interval_minutes,
                ..Default::default()
            },
            1000,
        );
        state
    }

    #[test]
    fn good_readings_are_saved_without_errors_and_come_back_after_a_restart() {
        let mut state = configured(5);
        assert!(state.saved().is_empty(), "nothing checked yet");
        state.checked("claude", Ok(reading(50.0)), 1000);
        state.checked("claude", Err(Error::RateLimited), 1100);
        let json = serde_json::to_string(&state.saved()).unwrap();
        assert!(!json.contains("limiting"), "errors are never saved: {json}");

        let mut restarted = State::default();
        restarted.restore(serde_json::from_str(&json).unwrap());
        restarted.configure(
            &AiUsageSettings {
                accounts: vec![account("claude", Claude)],
                interval_minutes: 5,
                ..Default::default()
            },
            1200,
        );
        assert_eq!(restarted.checked_at("claude"), Some(1000));
        assert_eq!(restarted.usage(true).summary.percent, Some(50));
    }

    #[test]
    fn a_provider_limiting_checks_says_when_it_is_tried_again() {
        let mut state = configured(5);
        state.checked("claude", Err(Error::RateLimited), 1000);
        assert!(state.set_retry("claude", Some(1600), 1000).any());
        assert!(!state.set_retry("claude", Some(1600), 1000).any());
        let providers = state.usage(true).providers.unwrap();
        assert_eq!(providers[0].retry_at, Some(1600));
    }

    #[test]
    fn an_unchanged_reading_announces_nothing_and_new_balance_reaches_both_views() {
        let mut state = configured(5);
        let first = state.checked("claude", Ok(reading(50.0)), 1000);
        assert!(first.summary && first.detail);
        let revision = state.usage(false).revision;
        assert_eq!(
            state.checked("claude", Ok(reading(50.0)), 1000),
            Changes::default()
        );
        assert_eq!(state.recompute(1030), Changes::default());
        assert_eq!(state.usage(false).revision, revision);
        let changes = state.checked("claude", Ok(reading(49.0)), 1030);
        assert!(changes.summary && changes.detail);
    }

    #[test]
    fn a_login_claude_code_renews_keeps_the_reading_without_asking_for_sign_in() {
        let mut state = configured(5);
        state.checked("claude", Ok(reading(50.0)), 1000);
        state.checked("claude", Err(Error::Renew), 1010);
        let providers = state.usage(true).providers.unwrap();
        assert_eq!(
            (providers[0].status, providers[0].sign_in),
            ("stale", false)
        );
        assert!(
            providers[0]
                .message
                .as_ref()
                .is_some_and(|message| message.contains("to renew its sign-in"))
        );
        assert_eq!(state.usage(true).summary.percent, Some(50));
    }

    #[test]
    fn a_failed_check_keeps_the_reading_and_can_recover() {
        let mut state = configured(5);
        state.checked("claude", Ok(reading(50.0)), 1000);
        let changes = state.checked("claude", Err(Error::SignIn), 1010);
        assert!(changes.summary && changes.detail);
        let last = state.usage(true);
        assert!(last.summary.stale);
        assert_eq!(last.summary.percent, Some(50));
        assert_eq!(
            last.providers.unwrap()[0].message.as_deref(),
            Some(if cfg!(windows) {
                "Sign in with Claude Code on Windows to check limits."
            } else if cfg!(target_os = "linux") {
                "Sign in with Claude Code on this computer to check limits."
            } else {
                "Sign in with Claude Code to check limits."
            })
        );
        state.checked("claude", Err(Error::RateLimited), 1020);
        assert_eq!(
            state.usage(true).providers.unwrap()[0].message.as_deref(),
            Some("Claude is limiting usage checks, so Nimble is waiting.")
        );
        state.checked("claude", Ok(reading(60.0)), 1030);
        assert!(!state.usage(false).summary.stale);
        assert_eq!(state.usage(true).providers.unwrap()[0].message, None);
    }

    #[test]
    fn ageing_changes_the_panel_each_minute_and_the_ring_only_when_stale() {
        let mut state = configured(30);
        state.checked("claude", Ok(reading(50.0)), 1000);
        assert_eq!(
            state.recompute(1060),
            Changes {
                summary: false,
                detail: true
            }
        );
        assert!(!state.recompute(1000 + 1800).summary);
        let stale = state.recompute(1000 + 1861);
        assert!(stale.summary && stale.detail);
        assert!(state.recompute(1000 + 1921).summary);
        assert_eq!(state.usage(false).summary.age_minutes, Some(32));
    }

    #[test]
    fn only_a_bar_with_the_panel_open_gets_providers_and_removal_drops_cached_limits() {
        let mut state = configured(5);
        state.checked("claude", Ok(reading(50.0)), 1000);
        assert!(state.usage(false).providers.is_none());
        assert_eq!(state.usage(true).providers.unwrap().len(), 1);
        let changes = state.configure(&AiUsageSettings::default(), 1001);
        assert!(changes.summary && changes.detail);
        assert!(!state.usage(true).refresh.configured);
        assert!(state.usage(true).providers.unwrap().is_empty());
    }

    #[test]
    fn a_refresh_status_reaches_only_the_panel_and_display_changes_the_ring() {
        let mut state = State::default();
        assert_eq!(
            state.set_running(true),
            Changes {
                summary: false,
                detail: true
            }
        );
        assert!(state.usage(true).refresh.running);
        assert!(!state.set_running(true).any());
        let settings = AiUsageSettings {
            display: AiUsageDisplay::Lowest,
            ..Default::default()
        };
        assert_eq!(
            state.configure(&settings, 1000),
            Changes {
                summary: true,
                detail: false
            }
        );
        assert_eq!(state.usage(false).display, AiUsageDisplay::Lowest);
        assert!(!state.configure(&settings, 1000).any());
    }

    #[test]
    fn saved_multi_provider_readings_restore_ring_and_panel_without_network() {
        use ProviderId::{Antigravity, Codex, Copilot};

        let settings = AiUsageSettings {
            providers: vec![Claude, Codex, Copilot, Antigravity],
            display: AiUsageDisplay::Lowest,
            interval_minutes: 15,
            ..Default::default()
        };
        let mut first = State::default();
        first.configure(&settings, 1000);
        first.checked("claude", Ok(reading(60.0)), 1000);
        first.checked("codex", Ok(reading(35.0)), 1001);
        first.checked("copilot", Ok(reading(80.0)), 1002);
        first.checked("antigravity", Ok(reading(50.0)), 1003);
        let saved = serde_json::to_string(&first.saved()).unwrap();

        let mut restored = State::default();
        restored.restore(serde_json::from_str(&saved).unwrap());
        restored.configure(&settings, 1060);
        let ring = restored.usage(false);
        assert_eq!(ring.summary.percent, Some(35));
        assert!(ring.providers.is_none());
        let panel = restored.usage(true);
        let providers = panel.providers.unwrap();
        let ids: Vec<&str> = providers.iter().map(|entry| entry.id.as_str()).collect();
        assert_eq!(ids, ["antigravity", "claude", "codex", "copilot"]);
    }

    #[test]
    fn two_codex_accounts_keep_their_own_reading_error_and_removal() {
        let mut work = account("codex-work", ProviderId::Codex);
        work.name = Some("Codex · me@example.com (Team)".into());
        work.profile = Some("/profiles/work".into());
        let mut personal = account("codex", ProviderId::Codex);
        personal.name = Some("Codex · me@example.com".into());
        let mut settings = AiUsageSettings {
            accounts: vec![personal, work],
            ..Default::default()
        };
        let mut state = State::default();
        state.configure(&settings, 1000);
        state.checked("codex", Ok(reading(70.0)), 1000);
        state.checked("codex-work", Ok(reading(20.0)), 1000);
        state.checked("codex-work", Err(Error::SignIn), 1010);
        let providers = state.usage(true).providers.unwrap();
        let work = providers
            .iter()
            .find(|view| view.id == "codex-work")
            .unwrap();
        assert!(work.sign_in);
        assert_eq!(
            work.message.as_deref(),
            Some("Reconnect Codex · me@example.com (Team) on the Widgets page to check limits.")
        );
        let personal = providers.iter().find(|view| view.id == "codex").unwrap();
        assert_eq!(
            (personal.message.as_deref(), personal.sign_in),
            (None, false)
        );
        assert_eq!(personal.provider, "codex");

        assert!(state.reconnected("codex-work", 1015).detail);
        let providers = state.usage(true).providers.unwrap();
        let work = providers
            .iter()
            .find(|view| view.id == "codex-work")
            .unwrap();
        assert_eq!((work.sign_in, work.message.as_deref()), (false, None));
        assert!(!state.reconnected("codex-work", 1016).any());

        settings.accounts[1].paused = true;
        state.configure(&settings, 1020);
        assert_eq!(state.usage(false).summary.balances.len(), 1);
        assert!(!state.checked("codex-work", Ok(reading(90.0)), 1030).any());
        assert_eq!(state.usage(false).summary.percent, Some(70));
        assert_eq!(
            state.saved().keys().collect::<Vec<_>>(),
            ["codex", "codex-work"],
            "a paused account keeps its reading"
        );
    }

    #[test]
    fn a_paused_or_removed_account_keeps_its_reading_and_its_wait() {
        let mut settings = AiUsageSettings {
            accounts: vec![account("claude", Claude)],
            ..Default::default()
        };
        let mut state = State::default();
        state.configure(&settings, 1000);
        state.checked("claude", Ok(reading(50.0)), 1000);
        state.checked("claude", Err(Error::RateLimited), 1100);
        state.set_retry("claude", Some(1700), 1100);
        let waiting = state.usage(true).providers;

        settings.accounts[0].paused = true;
        state.configure(&settings, 1100);
        assert!(state.usage(true).providers.unwrap().is_empty());
        let paused = serde_json::to_string(&state.saved()).unwrap();
        settings.accounts[0].paused = false;
        state.configure(&settings, 1100);
        assert_eq!(state.usage(true).providers, waiting);

        let removed = AiUsageSettings::default();
        state.configure(&removed, 1100);
        assert!(state.saved().is_empty(), "a removed account is not saved");
        state.configure(&settings, 1100);
        assert_eq!(state.usage(true).providers, waiting);

        let mut restarted = State::default();
        restarted.restore(serde_json::from_str(&paused).unwrap());
        restarted.configure(&settings, 1100);
        assert_eq!(restarted.usage(true).providers, waiting);
    }
}
