mod antigravity;
mod claude;
mod codex;
mod copilot;
mod process_tree;
mod reset;
#[cfg(test)]
mod tests;
mod transport;

use serde_json::Value;

use super::{ProviderId, model::Limit};
use crate::runtime::action::Platform;
use transport::Machine;

const FIVE_HOURS: i64 = 5 * 60 * 60;
const WEEK: i64 = 7 * 24 * 60 * 60;

pub(super) struct Reading {
    pub detail: Option<String>,
    pub limits: Vec<Limit>,
    pub resets: Option<u32>,
}

impl Reading {
    fn new(limits: Vec<Limit>, detail: Option<String>) -> Result<Self, Error> {
        if limits.is_empty() {
            Err(Error::NoLimits)
        } else {
            Ok(Self {
                detail,
                limits,
                resets: None,
            })
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Error {
    Missing,
    SignIn,
    RateLimited,
    Http(u16),
    TimedOut,
    Unavailable,
    NoLimits,
    InvalidResponse,
}

impl Error {
    pub(super) fn message(&self, provider: ProviderId, platform: Platform) -> String {
        let tool = match provider {
            ProviderId::Claude => "Claude Code",
            ProviderId::Codex => "the Codex CLI",
            ProviderId::Copilot => "the GitHub CLI",
            ProviderId::Antigravity => "the Antigravity CLI",
        };
        let place = match platform {
            Platform::Macos => "",
            Platform::Windows => " on Windows",
            Platform::Linux => " on this computer",
        };
        let name = provider.name();
        match self {
            Self::Missing => format!("Install {tool}{place} to check limits."),
            Self::SignIn => format!("Sign in with {tool}{place} to check limits."),
            Self::RateLimited => format!("{name} is limiting usage checks, so Nimble is waiting."),
            Self::Http(code) => format!("{name} returned HTTP {code}."),
            Self::TimedOut => format!("The {name} check timed out."),
            Self::Unavailable => format!("Could not check {name} limits."),
            Self::NoLimits => format!("{name} returned no limits for this account."),
            Self::InvalidResponse => format!("Could not read the {name} usage response."),
        }
    }
}

pub(super) fn check(provider: ProviderId) -> Result<Reading, Error> {
    check_on(&Machine::current(), provider)
}

fn check_on(machine: &Machine, provider: ProviderId) -> Result<Reading, Error> {
    match provider {
        ProviderId::Claude => claude::check(machine),
        ProviderId::Codex => codex::check(machine),
        ProviderId::Copilot => copilot::check(machine),
        ProviderId::Antigravity => antigravity::check(machine),
    }
}

fn limit(name: String, remaining: f64, at: &Value, seconds: Option<i64>) -> Option<Limit> {
    (0.0..=100.0).contains(&remaining).then(|| Limit {
        name,
        group: None,
        remaining,
        resets_at: reset::timestamp(at),
        window_seconds: seconds.filter(|seconds| *seconds > 0),
    })
}

fn label(key: &str) -> String {
    key.split('_')
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut chars = word.chars();
            chars.next().unwrap().to_uppercase().collect::<String>() + chars.as_str()
        })
        .collect::<Vec<_>>()
        .join(" ")
}
