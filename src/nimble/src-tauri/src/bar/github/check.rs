use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use serde_json::{Value, json};

use super::cards::{self, Entry};
use super::{GithubBuildAnimation, GithubCount, GithubSettings};
use crate::bar::ai_usage::providers::Error as CliError;
use crate::bar::ai_usage::providers::transport::{
    MAX_RESPONSE, Machine, capture, connection_error,
};

const GRAPHQL: &str = "https://api.github.com/graphql";
const MINUTE: i64 = 60;
const HTTP_TIMEOUT: Duration = Duration::from_secs(15);

pub(super) fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| i64::try_from(time.as_secs()).unwrap_or(i64::MAX))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Status {
    #[default]
    Empty,
    Missing,
    SignedOut,
    Ready,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Problem {
    Format,
    NotFound,
    NoAccess,
    Missing,
    SignedOut,
    Unavailable,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Snapshot {
    status: Status,
    login: Option<String>,
    checked_at: Option<i64>,
    retry_at: Option<i64>,
    stale: bool,
    checking: bool,
    count: GithubCount,
    build_animation: GithubBuildAnimation,
    repositories: Vec<Entry>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Loaded { login: String, entries: Vec<Entry> },
    Missing,
    SignedOut,
    RateLimited { retry_at: Option<i64> },
    Failed,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Plan {
    pub names: Vec<String>,
    pub login: Option<String>,
    pub publish_first: bool,
}

#[derive(Default)]
pub(super) struct Schedule {
    shown: Snapshot,
    last_attempt: Option<i64>,
    checked: Vec<String>,
    strikes: u32,
}

impl Schedule {
    pub fn snapshot(&self) -> Snapshot {
        self.shown.clone()
    }

    pub fn checking(&self) -> bool {
        self.shown.checking
    }

    pub fn waiting(&self, now: i64) -> bool {
        self.shown.retry_at.is_some_and(|at| now < at)
    }

    pub fn plan(&mut self, settings: &GithubSettings, refresh: bool, now: i64) -> Option<Plan> {
        let names = &settings.repositories;
        self.shown.count = settings.count;
        self.shown.build_animation = settings.build_animation;
        if names.is_empty() {
            self.shown = Snapshot {
                login: self.shown.login.take(),
                count: settings.count,
                build_animation: settings.build_animation,
                ..Snapshot::default()
            };
            self.checked.clear();
            return None;
        }
        self.shown
            .repositories
            .retain(|entry| names.contains(&entry.name));
        self.shown
            .repositories
            .sort_by_key(|entry| names.iter().position(|name| *name == entry.name));
        self.checked.retain(|name| names.contains(name));
        if self.waiting(now) {
            return None;
        }
        self.shown.retry_at = None;
        let interval = i64::from(settings.interval_minutes) * MINUTE;
        let due = self.last_attempt.is_none_or(|last| now - last >= interval);
        let changed = names.iter().any(|name| !self.checked.contains(name));
        if !(refresh || due || changed) {
            return None;
        }
        self.shown.checking = true;
        if self.shown.status == Status::Empty {
            self.shown.status = Status::Ready;
        }
        Some(Plan {
            names: names.clone(),
            login: self.shown.login.clone(),
            publish_first: true,
        })
    }

    pub fn finish(&mut self, plan: &Plan, outcome: Outcome, now: i64) {
        self.shown.checking = false;
        self.last_attempt = Some(now);
        self.checked.clone_from(&plan.names);
        match outcome {
            Outcome::Loaded { login, entries } => {
                self.strikes = 0;
                self.shown = Snapshot {
                    status: Status::Ready,
                    login: Some(login),
                    checked_at: Some(now),
                    retry_at: None,
                    stale: false,
                    checking: false,
                    count: self.shown.count,
                    build_animation: self.shown.build_animation,
                    repositories: entries,
                };
            }
            Outcome::Missing | Outcome::SignedOut => {
                self.shown = Snapshot {
                    status: if outcome == Outcome::Missing {
                        Status::Missing
                    } else {
                        Status::SignedOut
                    },
                    count: self.shown.count,
                    build_animation: self.shown.build_animation,
                    ..Snapshot::default()
                };
            }
            Outcome::RateLimited { retry_at } => {
                self.strikes = (self.strikes + 1).min(3);
                let earliest = now + 10 * MINUTE;
                let latest = now + 30 * MINUTE;
                let backoff = now + 10 * MINUTE * i64::from(self.strikes);
                self.shown.retry_at = Some(
                    retry_at
                        .unwrap_or(backoff)
                        .max(backoff)
                        .clamp(earliest, latest),
                );
                self.shown.stale = true;
            }
            Outcome::Failed => self.shown.stale = true,
        }
    }
}

pub(super) struct Response {
    pub status: u16,
    pub retry_after: Option<i64>,
    pub reset: Option<i64>,
    pub remaining: Option<u64>,
    pub body: Value,
}

pub(super) fn interpret(
    response: Result<Response, CliError>,
    names: &[String],
    login: Option<&str>,
    now: i64,
) -> Outcome {
    let Ok(response) = response else {
        return Outcome::Failed;
    };
    let limited_at = response
        .retry_after
        .map(|seconds| now + seconds)
        .or(response.reset);
    if response.status == 429
        || (response.status == 403
            && (response.remaining == Some(0) || response.retry_after.is_some()))
    {
        return Outcome::RateLimited {
            retry_at: limited_at,
        };
    }
    if response.status == 401 {
        return Outcome::SignedOut;
    }
    if !(200..300).contains(&response.status) {
        return Outcome::Failed;
    }
    let errors = response.body["errors"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    if errors
        .iter()
        .any(|error| error["type"].as_str() == Some("RATE_LIMITED"))
    {
        return Outcome::RateLimited {
            retry_at: limited_at,
        };
    }
    let data = &response.body["data"];
    let Some(viewer) = data["viewer"]["login"].as_str() else {
        return Outcome::Failed;
    };
    let mut entries = cards::entries(data, names, Some(viewer));
    if login.is_none_or(|login| !login.eq_ignore_ascii_case(viewer)) {
        for card in entries.iter_mut().filter_map(|entry| entry.card.as_mut()) {
            card.assigned = None;
        }
    }
    Outcome::Loaded {
        login: viewer.to_owned(),
        entries,
    }
}

const GH_TIMEOUT: Duration = Duration::from_secs(5);

fn token(machine: &Machine) -> Result<String, Outcome> {
    let command = machine.command("gh");
    let bytes = command
        .and_then(|mut command| {
            capture(
                command.args(["auth", "token", "--hostname", "github.com"]),
                GH_TIMEOUT.min(machine.longest_wait),
            )
        })
        .map_err(|error| match error {
            CliError::Missing => Outcome::Missing,
            CliError::TimedOut | CliError::Unavailable => Outcome::Failed,
            CliError::RateLimited => Outcome::RateLimited { retry_at: None },
            _ => Outcome::SignedOut,
        })?;
    let token = String::from_utf8(bytes).map_err(|_| Outcome::SignedOut)?;
    let token = token.trim();
    if token.is_empty() {
        Err(Outcome::SignedOut)
    } else {
        Ok(token.to_owned())
    }
}

fn cli_login(machine: &Machine) -> Option<String> {
    let mut command = machine.command("gh").ok()?;
    let bytes = capture(
        command.args(["config", "get", "user", "--host", "github.com"]),
        Duration::from_secs(5),
    )
    .ok()?;
    let login = String::from_utf8(bytes).ok()?.trim().to_owned();
    (!login.is_empty()).then_some(login)
}

fn header(response: &reqwest::Response, name: &str) -> Option<i64> {
    response
        .headers()
        .get(name)?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()
}

fn post(token: &str, body: &Value) -> Result<Response, CliError> {
    tauri::async_runtime::block_on(async {
        if rustls::crypto::CryptoProvider::get_default().is_none() {
            let _ = rustls::crypto::ring::default_provider().install_default();
        }
        let client = reqwest::Client::builder()
            .user_agent("Nimble")
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .timeout(HTTP_TIMEOUT)
            .build()
            .map_err(connection_error)?;
        let mut response = client
            .post(GRAPHQL)
            .bearer_auth(token)
            .header("Content-Type", "application/json")
            .body(serde_json::to_vec(body).map_err(|_| CliError::InvalidResponse)?)
            .send()
            .await
            .map_err(connection_error)?;
        let status = response.status().as_u16();
        let retry_after = header(&response, "retry-after");
        let reset = header(&response, "x-ratelimit-reset");
        let remaining =
            header(&response, "x-ratelimit-remaining").and_then(|left| u64::try_from(left).ok());
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(connection_error)? {
            if bytes.len() + chunk.len() > 4 * MAX_RESPONSE as usize {
                return Err(CliError::InvalidResponse);
            }
            bytes.extend_from_slice(&chunk);
        }
        Ok(Response {
            status,
            retry_after,
            reset,
            remaining,
            body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        })
    })
}

fn request(names: &[String], login: Option<&str>) -> Value {
    json!({
        "query": cards::query(names.len(), login.is_some()),
        "variables": cards::variables(names, login),
    })
}

pub(super) fn run(names: &[String], saved_login: Option<&str>) -> Outcome {
    let machine = Machine::current();
    let token = match token(&machine) {
        Ok(token) => token,
        Err(outcome) => return outcome,
    };
    let login = cli_login(&machine).or_else(|| saved_login.map(str::to_owned));
    let response = post(&token, &request(names, login.as_deref()));
    interpret(response, names, login.as_deref(), now())
}

pub(super) fn account() -> Option<(Status, Option<String>)> {
    let machine = Machine::current();
    match token(&machine) {
        Ok(_) => Some((Status::Ready, cli_login(&machine))),
        Err(Outcome::Missing) => Some((Status::Missing, None)),
        Err(Outcome::SignedOut) => Some((Status::SignedOut, None)),
        Err(_) => None,
    }
}

pub(super) fn probe(name: &str) -> Option<Problem> {
    let machine = Machine::current();
    let token = match token(&machine) {
        Ok(token) => token,
        Err(Outcome::Missing) => return Some(Problem::Missing),
        Err(Outcome::Failed | Outcome::RateLimited { .. }) => return Some(Problem::Unavailable),
        Err(_) => return Some(Problem::SignedOut),
    };
    let names = [name.to_owned()];
    probe_answer(post(&token, &request(&names, None)))
}

fn probe_answer(response: Result<Response, CliError>) -> Option<Problem> {
    let Ok(response) = response else {
        return Some(Problem::Unavailable);
    };
    if !(200..300).contains(&response.status) {
        return Some(Problem::Unavailable);
    }
    if !response.body["data"]["r0"].is_null() {
        return None;
    }
    let errors = response.body["errors"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    if errors
        .iter()
        .any(|error| matches!(error["type"].as_str(), Some("FORBIDDEN")))
    {
        Some(Problem::NoAccess)
    } else if errors.is_empty() {
        Some(Problem::Unavailable)
    } else {
        Some(Problem::NotFound)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bar::github::cards::tests::repository;

    fn settings(names: &[&str], minutes: u8) -> GithubSettings {
        GithubSettings {
            repositories: names.iter().map(|&name| name.to_owned()).collect(),
            interval_minutes: minutes,
            ..GithubSettings::default()
        }
    }

    fn ok(body: Value) -> Result<Response, CliError> {
        Ok(Response {
            status: 200,
            retry_after: None,
            reset: None,
            remaining: Some(4000),
            body,
        })
    }

    #[cfg(unix)]
    #[test]
    fn a_slow_gh_is_a_failed_check_and_not_a_lost_sign_in() {
        use std::os::unix::fs::PermissionsExt;
        let folder = tempfile::tempdir().unwrap();
        let answer = |script: &str, wait: Duration| {
            let gh = folder.path().join("gh");
            std::fs::write(&gh, format!("#!/bin/sh\n{script}\n")).unwrap();
            std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
            token(&Machine {
                path: std::env::join_paths([folder.path(), "/bin".as_ref(), "/usr/bin".as_ref()])
                    .unwrap(),
                longest_wait: wait,
                ..Machine::current()
            })
        };
        assert_eq!(
            answer("sleep 5", Duration::from_millis(50)),
            Err(Outcome::Failed)
        );
        assert_eq!(
            answer("echo 'no oauth token' >&2; exit 1", Duration::MAX),
            Err(Outcome::SignedOut)
        );
    }

    fn loaded() -> Outcome {
        Outcome::Loaded {
            login: "me".into(),
            entries: Vec::new(),
        }
    }

    #[test]
    fn the_reading_carries_the_chosen_count_and_motion_through_every_outcome() {
        let mut schedule = Schedule::default();
        let mut chosen = settings(&["a/one"], 5);
        chosen.count = GithubCount::PullRequests;
        chosen.build_animation = GithubBuildAnimation::Off;
        let plan = schedule.plan(&chosen, false, 0).expect("first check");
        schedule.finish(&plan, loaded(), 0);
        assert_eq!(schedule.snapshot().count, GithubCount::PullRequests);
        assert_eq!(
            schedule.snapshot().build_animation,
            GithubBuildAnimation::Off
        );
        let plan = schedule.plan(&chosen, true, 60).expect("refresh");
        schedule.finish(&plan, Outcome::SignedOut, 60);
        assert_eq!(schedule.snapshot().count, GithubCount::PullRequests);
        assert_eq!(
            schedule.snapshot().build_animation,
            GithubBuildAnimation::Off
        );
        chosen.count = GithubCount::NeedsYou;
        assert_eq!(schedule.plan(&chosen, false, 61), None);
        assert_eq!(
            schedule.snapshot().count,
            GithubCount::NeedsYou,
            "changes without a check"
        );
    }

    #[test]
    fn checks_when_due_on_refresh_or_for_a_new_repository_and_not_otherwise() {
        let mut schedule = Schedule::default();
        let two = settings(&["a/one", "a/two"], 5);
        assert_eq!(schedule.plan(&settings(&[], 5), false, 0), None);
        let plan = schedule.plan(&two, false, 0).expect("first check");
        assert!(schedule.snapshot().checking);
        schedule.finish(&plan, loaded(), 0);
        assert_eq!(schedule.plan(&two, false, 60), None, "not due yet");
        assert!(
            schedule.plan(&two, true, 60).is_some(),
            "Refresh checks now"
        );
        schedule.finish(&plan, loaded(), 60);
        let three = settings(&["a/one", "a/two", "a/three"], 5);
        assert!(
            schedule.plan(&three, false, 90).is_some(),
            "a new repository is checked"
        );
        schedule.finish(
            &Plan {
                names: three.repositories.clone(),
                login: None,
                publish_first: true,
            },
            loaded(),
            90,
        );
        assert!(
            schedule.plan(&three, false, 90 + 300).is_some(),
            "due after the interval"
        );
    }

    #[test]
    fn waits_ten_to_thirty_minutes_after_a_rate_limit_and_keeps_saved_results() {
        let mut schedule = Schedule::default();
        let one = settings(&["a/one"], 1);
        let plan = schedule.plan(&one, false, 0).unwrap();
        schedule.finish(
            &plan,
            Outcome::Loaded {
                login: "me".into(),
                entries: vec![Entry {
                    name: "a/one".into(),
                    card: None,
                }],
            },
            0,
        );
        let plan = schedule.plan(&one, true, 100).unwrap();
        schedule.finish(
            &plan,
            Outcome::RateLimited {
                retry_at: Some(160),
            },
            100,
        );
        let shown = schedule.snapshot();
        assert_eq!(shown.retry_at, Some(100 + 600), "at least ten minutes");
        assert!(shown.stale && shown.checked_at == Some(0) && shown.repositories.len() == 1);
        assert!(schedule.waiting(500));
        assert_eq!(
            schedule.plan(&one, true, 500),
            None,
            "Refresh is off meanwhile"
        );
        let plan = schedule.plan(&one, false, 700).unwrap();
        schedule.finish(
            &plan,
            Outcome::RateLimited {
                retry_at: Some(700 + 7200),
            },
            700,
        );
        assert_eq!(
            schedule.snapshot().retry_at,
            Some(700 + 1800),
            "at most thirty minutes"
        );
    }

    #[test]
    fn a_first_check_that_fails_or_is_rate_limited_keeps_the_saved_repositories_in_view() {
        let one = settings(&["a/one"], 5);
        for outcome in [Outcome::Failed, Outcome::RateLimited { retry_at: None }] {
            let mut schedule = Schedule::default();
            let plan = schedule.plan(&one, false, 0).unwrap();
            let checking = schedule.snapshot();
            assert!(checking.checking);
            assert_eq!(checking.status, Status::Ready, "never No repositories yet");
            assert!(schedule.checking());
            schedule.finish(&plan, outcome, 0);
            let shown = schedule.snapshot();
            assert_eq!(shown.status, Status::Ready);
            assert!(shown.stale && !shown.checking && shown.checked_at.is_none());
        }
    }

    #[test]
    fn signing_out_clears_personal_results_and_a_failure_keeps_them_stale() {
        let mut schedule = Schedule::default();
        let one = settings(&["a/one"], 1);
        let plan = schedule.plan(&one, false, 0).unwrap();
        schedule.finish(
            &plan,
            Outcome::Loaded {
                login: "me".into(),
                entries: vec![Entry {
                    name: "a/one".into(),
                    card: None,
                }],
            },
            0,
        );
        let plan = schedule.plan(&one, true, 10).unwrap();
        schedule.finish(&plan, Outcome::Failed, 10);
        assert!(schedule.snapshot().stale);
        assert_eq!(schedule.snapshot().repositories.len(), 1);
        let plan = schedule.plan(&one, true, 20).unwrap();
        schedule.finish(&plan, Outcome::SignedOut, 20);
        assert_eq!(schedule.snapshot().status, Status::SignedOut);
        assert!(schedule.snapshot().repositories.is_empty());
    }

    #[test]
    fn reads_rate_limits_sign_out_and_a_changed_account_from_the_response() {
        let names = vec!["kerwincarpede/nimble".to_owned()];
        let limited = Response {
            status: 403,
            retry_after: Some(120),
            reset: None,
            remaining: Some(0),
            body: Value::Null,
        };
        assert_eq!(
            interpret(Ok(limited), &names, None, 1000),
            Outcome::RateLimited {
                retry_at: Some(1120)
            }
        );
        let errors = json!({"errors": [{"type": "RATE_LIMITED"}]});
        assert!(matches!(
            interpret(ok(errors), &names, None, 0),
            Outcome::RateLimited { .. }
        ));
        let unauthorised = Response {
            status: 401,
            retry_after: None,
            reset: None,
            remaining: None,
            body: Value::Null,
        };
        assert_eq!(
            interpret(Ok(unauthorised), &names, None, 0),
            Outcome::SignedOut
        );
        assert_eq!(
            interpret(Err(CliError::TimedOut), &names, None, 0),
            Outcome::Failed
        );
        let body = json!({"data": {"viewer": {"login": "kerwincarpede"},
            "r0": repository(vec![], json!({"totalCount": 0, "nodes": []}))}});
        let Outcome::Loaded { entries, login } =
            interpret(ok(body.clone()), &names, Some("kerwincarpede"), 0)
        else {
            panic!("loaded")
        };
        assert_eq!(login, "kerwincarpede");
        assert_eq!(entries[0].card.as_ref().unwrap().assigned, Some(3));
        let Outcome::Loaded { entries, .. } = interpret(ok(body), &names, Some("someone-else"), 0)
        else {
            panic!("loaded")
        };
        assert_eq!(
            entries[0].card.as_ref().unwrap().assigned,
            None,
            "another account's count is dropped"
        );
    }

    #[test]
    fn adding_a_repository_tells_missing_from_forbidden() {
        assert_eq!(
            probe_answer(ok(
                json!({"data": {"viewer": {"login": "me"}, "r0": {"nameWithOwner": "a/b"}}})
            )),
            None
        );
        assert_eq!(
            probe_answer(ok(
                json!({"data": {"r0": null}, "errors": [{"type": "NOT_FOUND"}]})
            )),
            Some(Problem::NotFound)
        );
        assert_eq!(
            probe_answer(ok(
                json!({"data": {"r0": null}, "errors": [{"type": "FORBIDDEN"}]})
            )),
            Some(Problem::NoAccess)
        );
        assert_eq!(
            probe_answer(Err(CliError::Unavailable)),
            Some(Problem::Unavailable)
        );
    }

    fn loaded_names(names: &[&str]) -> Outcome {
        Outcome::Loaded {
            login: "me".into(),
            entries: names
                .iter()
                .map(|&name| Entry {
                    name: name.to_owned(),
                    card: None,
                })
                .collect(),
        }
    }

    #[test]
    fn a_repository_removed_and_added_again_is_checked_at_once() {
        let both = settings(&["a/one", "a/two"], 30);
        let mut schedule = Schedule::default();
        let plan = schedule.plan(&both, false, 0).unwrap();
        schedule.finish(&plan, loaded_names(&["a/one", "a/two"]), 0);
        assert!(
            schedule
                .plan(&settings(&["a/one"], 30), false, 20)
                .is_none()
        );
        let again = schedule.plan(&both, false, 40).unwrap();
        assert_eq!(again.names, both.repositories);
        schedule.finish(&again, loaded_names(&["a/one", "a/two"]), 40);
        assert!(schedule.plan(&both, false, 60).is_none());
    }

    #[test]
    fn a_repository_added_again_still_waits_after_a_rate_limit() {
        let both = settings(&["a/one", "a/two"], 30);
        let mut schedule = Schedule::default();
        let plan = schedule.plan(&both, false, 0).unwrap();
        schedule.finish(&plan, Outcome::RateLimited { retry_at: None }, 0);
        assert!(
            schedule
                .plan(&settings(&["a/one"], 30), false, 20)
                .is_none()
        );
        assert!(schedule.plan(&both, false, 40).is_none());
        assert!(schedule.plan(&both, false, 600).is_some());
    }

    #[test]
    fn reordered_repositories_are_shown_in_the_new_order_without_a_check() {
        let mut schedule = Schedule::default();
        let plan = schedule
            .plan(&settings(&["a/one", "a/two"], 30), false, 0)
            .unwrap();
        schedule.finish(&plan, loaded_names(&["a/one", "a/two"]), 0);
        assert!(
            schedule
                .plan(&settings(&["a/two", "a/one"], 30), false, 20)
                .is_none()
        );
        let shown = schedule.snapshot().repositories;
        assert_eq!(
            shown
                .iter()
                .map(|entry| entry.name.as_str())
                .collect::<Vec<_>>(),
            ["a/two", "a/one"]
        );
    }
}
