mod cards;
mod check;

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use super::{
    opt_in::{Cause, Source, Wanted, Watch},
    panels::PanelId,
    registry,
};
use crate::runtime::{
    action::{Platform, Target},
    executor::{Launcher, SystemLauncher, opener},
};
use check::{Problem, Schedule, Snapshot, Status};

pub(super) const WIDGET: &str = "github";
const INTERVALS: [u8; 6] = [1, 2, 5, 10, 15, 30];

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(default, rename_all = "camelCase")]
pub struct GithubSettings {
    #[serde(deserialize_with = "check_repositories")]
    pub repositories: Vec<String>,
    #[serde(deserialize_with = "check_interval")]
    #[schemars(extend("enum" = [1, 2, 5, 10, 15, 30]))]
    pub interval_minutes: u8,
}

impl Default for GithubSettings {
    fn default() -> Self {
        Self {
            repositories: Vec::new(),
            interval_minutes: 5,
        }
    }
}

pub(super) fn repository_name(text: &str) -> Option<String> {
    let text = text.trim();
    let path = ["https://", "http://", ""]
        .iter()
        .find_map(|scheme| {
            let rest = text.get(scheme.len()..)?;
            if !text[..scheme.len()].eq_ignore_ascii_case(scheme) {
                return None;
            }
            let rest = rest.strip_prefix("www.").unwrap_or(rest);
            let lower = rest.to_ascii_lowercase();
            lower
                .starts_with("github.com/")
                .then(|| rest["github.com/".len()..].to_owned())
        })
        .unwrap_or_else(|| text.to_owned());
    let mut parts = path.split(['/', '?', '#']);
    let owner = parts.next()?;
    let name = parts.next()?;
    let name = name.strip_suffix(".git").unwrap_or(name);
    let from_url = path != text;
    if !from_url && parts.next().is_some() {
        return None;
    }
    let owner_ok = !owner.is_empty()
        && owner.len() <= 39
        && owner
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-');
    let name_ok = !name.is_empty()
        && name.len() <= 100
        && name != "."
        && name != ".."
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'));
    (owner_ok && name_ok).then(|| format!("{owner}/{name}"))
}

fn check_repositories<'de, D: serde::Deserializer<'de>>(input: D) -> Result<Vec<String>, D::Error> {
    let names = Vec::<String>::deserialize(input)?;
    for name in &names {
        if repository_name(name).as_deref() != Some(name.as_str()) {
            return Err(serde::de::Error::custom(format!(
                "GitHub repository {name} must be written as owner/name"
            )));
        }
    }
    Ok(names)
}

fn check_interval<'de, D: serde::Deserializer<'de>>(input: D) -> Result<u8, D::Error> {
    let minutes = u8::deserialize(input)?;
    if INTERVALS.contains(&minutes) {
        Ok(minutes)
    } else {
        Err(serde::de::Error::custom(
            "GitHub interval must be 1, 2, 5, 10, 15 or 30 minutes",
        ))
    }
}

fn settings(app: &AppHandle) -> GithubSettings {
    app.try_state::<crate::runtime::RuntimeState>()
        .and_then(|state| state.setting("github"))
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default()
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GithubReading {
    revision: u64,
    #[serde(flatten)]
    snapshot: Option<Snapshot>,
}

#[derive(Default)]
struct Shared {
    schedule: Mutex<Schedule>,
    refresh: AtomicBool,
}

type Reading = Option<Snapshot>;

struct Checker {
    app: AppHandle,
    generation: u64,
}

impl Source for Checker {
    type Reading = Reading;

    const DETAIL_EVERY: Duration = Duration::from_secs(20);
    const IDLE_EVERY: Option<Duration> = Some(Duration::from_secs(20));

    fn read(&mut self, cause: Cause, detail: bool) -> Reading {
        let shared = self.app.state::<Shared>();
        let wanted = settings(&self.app);
        let refresh = shared.refresh.swap(false, Ordering::SeqCst);
        let plan = shared
            .schedule
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .plan(
                &wanted,
                refresh,
                cause == Cause::Change && detail,
                check::now(),
            );
        if let Some(plan) = plan {
            if plan.publish_first {
                let checking = shared
                    .schedule
                    .lock()
                    .unwrap_or_else(|poison| poison.into_inner())
                    .snapshot();
                if let Some(watch) = self.app.try_state::<Watch<Reading>>()
                    && watch.show(self.generation, Some(checking))
                {
                    publish(&self.app);
                }
            }
            let outcome = check::run(&plan.names, plan.login.as_deref());
            shared
                .schedule
                .lock()
                .unwrap_or_else(|poison| poison.into_inner())
                .finish(&plan, outcome, check::now());
        }
        let snapshot = shared
            .schedule
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .snapshot();
        Some(snapshot)
    }
}

pub(super) fn prepare<R: tauri::Runtime>(app: &AppHandle<R>) {
    app.manage(Watch::<Reading>::default());
    app.manage(Shared::default());
}

pub(super) fn follow(app: &AppHandle, wanted: Wanted) {
    let Some(watch) = app.try_state::<Watch<Reading>>() else {
        return;
    };
    let Some(worker) = watch.follow(wanted) else {
        return;
    };
    let handle = app.clone();
    let spawned = std::thread::Builder::new()
        .name("bar-github".into())
        .spawn(move || {
            let watch = handle.state::<Watch<Reading>>();
            watch.run(
                worker,
                |changed| Checker {
                    app: handle.clone(),
                    generation: changed.generation(),
                },
                |_| publish(&handle),
            );
        });
    if let Err(error) = spawned {
        eprintln!("Could not check GitHub for the Workspace bar: {error}");
    }
}

fn current(app: &AppHandle) -> GithubReading {
    let Some(watch) = app.try_state::<Watch<Reading>>() else {
        return GithubReading::default();
    };
    let (revision, reading) = watch.current();
    GithubReading {
        revision,
        snapshot: reading.flatten(),
    }
}

fn publish(app: &AppHandle) {
    send(app, &current(app));
}

fn send(app: &AppHandle, reading: &GithubReading) {
    for (label, _) in registry::widget_targets(app, WIDGET, PanelId::Github) {
        let event = format!("bar://github-reading/{label}");
        let _ = app.emit_to(&label, &event, reading.clone());
    }
}

#[tauri::command]
pub(crate) fn github_reading(window: WebviewWindow) -> Result<GithubReading, String> {
    if !window.label().starts_with("bar-") {
        return Err("This window has no Workspace bar.".into());
    }
    Ok(current(window.app_handle()))
}

#[tauri::command]
pub(crate) fn github_refresh(window: WebviewWindow) -> Result<(), String> {
    let app = window.app_handle();
    if !registry::has_detail(app, window.label(), PanelId::Github) {
        return Err("Open the GitHub panel to refresh it.".into());
    }
    let shared = app.state::<Shared>();
    if shared
        .schedule
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .waiting(check::now())
    {
        return Err("GitHub paused checks. Try again later.".into());
    }
    if shared
        .schedule
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .checking()
    {
        return Ok(());
    }
    shared.refresh.store(true, Ordering::SeqCst);
    if let Some(watch) = app.try_state::<Watch<Reading>>() {
        watch.poke();
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Added {
    name: String,
    problem: Option<Problem>,
}

#[tauri::command]
pub(crate) async fn github_check_repository(repository: String) -> Result<Added, String> {
    let Some(name) = repository_name(&repository) else {
        return Ok(Added {
            name: repository.trim().to_owned(),
            problem: Some(Problem::Format),
        });
    };
    tauri::async_runtime::spawn_blocking(move || {
        let problem = check::probe(&name);
        Added { name, problem }
    })
    .await
    .map_err(|error| error.to_string())
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Account {
    status: Status,
    login: Option<String>,
}

#[tauri::command]
pub(crate) async fn github_account() -> Result<Account, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let (status, login) = check::account();
        Account { status, login }
    })
    .await
    .map_err(|error| error.to_string())
}

pub(super) fn safe_link(url: &str) -> bool {
    let Ok(parsed) = url::Url::parse(url) else {
        return false;
    };
    parsed.scheme() == "https"
        && matches!(parsed.host_str(), Some("github.com" | "cli.github.com"))
        && parsed.username().is_empty()
        && parsed.port().is_none()
}

#[tauri::command]
pub(crate) async fn open_github(url: String) -> Result<(), String> {
    if !safe_link(&url) {
        return Err("Nimble opens only github.com links from the GitHub panel.".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let target = Target::Url { url };
        let (program, args) =
            opener(Platform::current(), &target).ok_or("Could not open your browser.")?;
        SystemLauncher.spawn_detached(&program, &args)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::settings;
    use serde_json::json;

    #[test]
    fn saves_an_ordered_repository_list_and_an_interval_starting_at_five() {
        let defaults: GithubSettings = serde_json::from_value(json!({})).unwrap();
        assert_eq!(defaults, GithubSettings::default());
        assert_eq!(defaults.interval_minutes, 5);
        let saved: GithubSettings = serde_json::from_value(json!({
            "repositories": ["northwind/relay", "kerwincarpede/nimble"], "intervalMinutes": 15
        }))
        .unwrap();
        assert_eq!(
            saved.repositories,
            ["northwind/relay", "kerwincarpede/nimble"]
        );
        for invalid in [
            json!({"intervalMinutes": 3}),
            json!({"repositories": ["nimble"]}),
            json!({"repositories": ["https://github.com/kerwincarpede/nimble"]}),
        ] {
            assert!(settings::check_settings(&json!({"github": invalid})).is_err());
        }
    }

    #[test]
    fn reads_a_name_or_the_first_two_parts_of_a_github_url() {
        for (text, name) in [
            ("kerwincarpede/nimble", Some("kerwincarpede/nimble")),
            (" northwind/lens ", Some("northwind/lens")),
            (
                "https://github.com/northwind/lens/pull/52",
                Some("northwind/lens"),
            ),
            ("github.com/northwind/lens.git", Some("northwind/lens")),
            (
                "https://www.github.com/northwind/lens?tab=readme",
                Some("northwind/lens"),
            ),
            ("nimble", None),
            ("https://gitlab.com/northwind/lens", None),
            ("northwind/lens/extra", None),
            ("north wind/lens", None),
            ("https://github.com/northwind", None),
        ] {
            assert_eq!(repository_name(text).as_deref(), name, "{text}");
        }
    }

    #[test]
    fn opens_only_github_links() {
        assert!(safe_link(
            "https://github.com/kerwincarpede/nimble/pulls?q=is%3Aopen"
        ));
        assert!(safe_link("https://cli.github.com/"));
        for bad in [
            "http://github.com/a/b",
            "https://github.com.evil.example/a",
            "https://user@github.com/a",
            "file:///etc/passwd",
            "https://example.com",
        ] {
            assert!(!safe_link(bad), "{bad}");
        }
    }
}
