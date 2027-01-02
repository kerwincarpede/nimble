use std::path::Path;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::transport::{Machine, Process, receive};
use super::{Error, Reading, label, limit};

const REPLY_TIMEOUT: Duration = Duration::from_secs(8);
const POLL: Duration = Duration::from_millis(200);
/// Nimble's sign-in must open ChatGPT's own sign-in page and nothing else.
const SIGN_IN_PAGE: &str = "https://auth.openai.com/";

pub(super) fn check(machine: &Machine) -> Result<Reading, Error> {
    if let Some(home) = &machine.codex_home
        && !home.join(LOGIN_FILE).exists()
    {
        return Err(Error::SignIn);
    }
    let (mut server, output) = match initialise(machine, true) {
        Err(Error::Unavailable | Error::TimedOut) => initialise(machine, false)?,
        result => result?,
    };
    server.send(&json!({"method": "initialized", "params": {}}))?;
    let usage = request(
        &mut server,
        &output,
        machine.wait(REPLY_TIMEOUT),
        (2, "account/rateLimits/read"),
        None,
    )?;
    parse(&usage)
}

fn initialise(machine: &Machine, read_only: bool) -> Result<(Process, Receiver<Vec<u8>>), Error> {
    let mut command = machine.command("codex")?;
    command.args(["-c", "analytics.enabled=false"]);
    if let Some(home) = &machine.codex_home {
        // Keep the login in this folder, apart from the Codex CLI's own.
        command
            .env("CODEX_HOME", home)
            .args(["-c", "cli_auth_credentials_store=\"file\""]);
    }
    if read_only {
        command.args(["-s", "read-only", "-a", "never"]);
    }
    let (mut server, output) = Process::rpc(command.args(["app-server", "--stdio"]))?;
    let client =
        json!({"clientInfo": {"name": "nimble-ai-usage", "version": env!("CARGO_PKG_VERSION")}});
    request(
        &mut server,
        &output,
        machine.wait(REPLY_TIMEOUT),
        (1, "initialize"),
        Some(client),
    )?;
    Ok((server, output))
}

fn request(
    server: &mut Process,
    output: &Receiver<Vec<u8>>,
    timeout: Duration,
    (id, method): (u8, &str),
    params: Option<Value>,
) -> Result<Value, Error> {
    let deadline = Instant::now() + timeout;
    let mut message = json!({"id": id, "method": method});
    if let Some(params) = params {
        message["params"] = params;
    }
    server.send(&message)?;
    loop {
        let line = receive(output, deadline)?;
        if let Ok(mut message) = serde_json::from_slice::<Value>(&line)
            && message["id"].as_u64() == Some(u64::from(id))
            && message.get("method").is_none()
        {
            if let Some(result) = message.get_mut("result") {
                return Ok(result.take());
            }
            return Err(rpc_error(&message["error"]));
        }
    }
}

/// Signs a Codex profile in through the browser. The app-server opens a
/// local callback and exchanges the code with OpenAI; Nimble hands the
/// sign-in page to the system browser and waits for the result.
pub(in super::super) fn sign_in(
    machine: &Machine,
    open: &dyn Fn(&str) -> Result<(), Error>,
    cancel: &Receiver<()>,
    limit: Duration,
) -> Result<(), Error> {
    let (mut server, output) = initialise(machine, false)?;
    server.send(&json!({"method": "initialized", "params": {}}))?;
    let started = request(
        &mut server,
        &output,
        machine.wait(REPLY_TIMEOUT),
        (2, "account/login/start"),
        Some(json!({"type": "chatgpt"})),
    )?;
    let login = started["loginId"].as_str().unwrap_or_default().to_owned();
    let page = started["authUrl"]
        .as_str()
        .filter(|url| url.starts_with(SIGN_IN_PAGE))
        .ok_or(Error::InvalidResponse)?;
    open(page)?;
    let deadline = Instant::now() + limit;
    loop {
        if !matches!(cancel.try_recv(), Err(TryRecvError::Empty)) {
            let _ = server.send(&json!({
                "id": 3, "method": "account/login/cancel", "params": {"loginId": login}
            }));
            return Err(Error::Cancelled);
        }
        let line = match receive(&output, deadline.min(Instant::now() + POLL)) {
            Err(Error::TimedOut) if Instant::now() < deadline => continue,
            other => other?,
        };
        if let Ok(message) = serde_json::from_slice::<Value>(&line)
            && message["method"].as_str() == Some("account/login/completed")
            && message["params"]["loginId"]
                .as_str()
                .is_none_or(|id| id == login)
        {
            return if message["params"]["success"].as_bool() == Some(true) {
                Ok(())
            } else {
                Err(Error::SignIn)
            };
        }
    }
}

/// Who a Codex profile is signed in as, read from its saved login without
/// any network request.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in super::super) struct Identity {
    pub email: Option<String>,
    pub account: Option<String>,
    pub plan: Option<String>,
}

pub(in super::super) const LOGIN_FILE: &str = "auth.json";

pub(in super::super) fn identity(home: &Path) -> Result<Identity, Error> {
    let bytes = std::fs::read(home.join(LOGIN_FILE)).map_err(|_| Error::SignIn)?;
    let login: Value = serde_json::from_slice(&bytes).map_err(|_| Error::InvalidResponse)?;
    let tokens = &login["tokens"];
    if !tokens.is_object() {
        return Err(Error::SignIn);
    }
    let claims = tokens["id_token"]
        .as_str()
        .and_then(|token| token.split('.').nth(1))
        .and_then(base64_url)
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .unwrap_or_default();
    let auth = &claims["https://api.openai.com/auth"];
    let text = |value: &Value| {
        value
            .as_str()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_owned)
    };
    Ok(Identity {
        email: text(&claims["email"]),
        account: text(&tokens["account_id"]).or_else(|| text(&auth["chatgpt_account_id"])),
        plan: text(&auth["chatgpt_plan_type"]).map(|plan| label(&plan)),
    })
}

fn base64_url(text: &str) -> Option<Vec<u8>> {
    let mut bits = 0u32;
    let mut count = 0;
    let mut bytes = Vec::with_capacity(text.len() * 3 / 4);
    for letter in text.bytes().take_while(|&letter| letter != b'=') {
        let value = match letter {
            b'A'..=b'Z' => letter - b'A',
            b'a'..=b'z' => letter - b'a' + 26,
            b'0'..=b'9' => letter - b'0' + 52,
            b'-' | b'+' => 62,
            b'_' | b'/' => 63,
            _ => return None,
        };
        bits = (bits << 6) | u32::from(value);
        count += 6;
        if count >= 8 {
            count -= 8;
            bytes.push((bits >> count) as u8);
            bits &= (1 << count) - 1;
        }
    }
    Some(bytes)
}

fn rpc_error(error: &Value) -> Error {
    let status = error["data"]["status"]
        .as_u64()
        .or_else(|| error["code"].as_u64());
    let message = error["message"]
        .as_str()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let words = message.split(|letter: char| !letter.is_ascii_alphanumeric());
    if status == Some(429) || words.clone().any(|word| word == "429") {
        Error::RateLimited
    } else if matches!(status, Some(401 | 403))
        || words.clone().any(|word| matches!(word, "401" | "403"))
        || message.contains("not logged in")
        || message.contains("chatgpt account")
    {
        Error::SignIn
    } else {
        Error::Unavailable
    }
}

fn window_name(minutes: Option<i64>, fallback: &str) -> String {
    match minutes {
        Some(10080) => "Weekly".into(),
        Some(n) if n > 0 && n % 1440 == 0 => format!("{}-day", n / 1440),
        Some(n) if n > 0 && n % 60 == 0 => format!("{}-hour", n / 60),
        Some(n) if n > 0 => format!("{n}-minute"),
        _ => fallback.into(),
    }
}

fn parse(usage: &Value) -> Result<Reading, Error> {
    let codex = &usage["rateLimitsByLimitId"]["codex"];
    let windows = if codex.is_object() {
        codex
    } else {
        &usage["rateLimits"]
    };
    let limits = [("primary", "Session"), ("secondary", "Weekly")]
        .into_iter()
        .filter_map(|(key, name)| {
            let window = &windows[key];
            let minutes = window["windowDurationMins"].as_i64();
            limit(
                window_name(minutes, name),
                100.0 - window["usedPercent"].as_f64()?,
                &window["resetsAt"],
                minutes.and_then(|minutes| minutes.checked_mul(60)),
            )
        })
        .collect();
    let mut reading = Reading::new(limits, windows["planType"].as_str().map(label))?;
    reading.resets = resets(&usage["rateLimitResetCredits"]);
    Ok(reading)
}

fn resets(credits: &Value) -> Option<u32> {
    if let Some(count) = credits["availableCount"].as_u64() {
        return u32::try_from(count).ok();
    }
    let list = credits["credits"].as_array()?;
    let available = list
        .iter()
        .filter(|credit| credit["status"].as_str() == Some("available"))
        .count();
    u32::try_from(available).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_codex_windows_and_falls_back_to_the_legacy_shape() {
        let mut usage = json!({
            "rateLimitsByLimitId": {"codex": {
                "planType": "pro",
                "primary": {"usedPercent": 12, "windowDurationMins": 300, "resetsAt": 123},
                "secondary": {"usedPercent": 42, "windowDurationMins": 10080}
            }},
            "rateLimits": {"primary": {"usedPercent": 6, "windowDurationMins": null}},
        });
        let result = parse(&usage).unwrap();
        assert_eq!(result.detail.as_deref(), Some("Pro"));
        let [session, weekly] = result.limits.as_slice() else {
            panic!("expected two windows")
        };
        assert_eq!(
            (session.name.as_str(), session.remaining, session.resets_at),
            ("5-hour", 88.0, Some(123))
        );
        assert_eq!(
            (
                weekly.name.as_str(),
                weekly.remaining,
                weekly.window_seconds
            ),
            ("Weekly", 58.0, Some(604_800))
        );
        usage["rateLimitsByLimitId"]["codex"] = Value::Null;
        let legacy = parse(&usage).unwrap();
        assert_eq!(
            (legacy.limits[0].name.as_str(), legacy.limits[0].remaining),
            ("Session", 94.0)
        );
    }

    #[test]
    fn reads_the_free_limit_resets_codex_reports() {
        let window = json!({"usedPercent": 10, "windowDurationMins": 300});
        let mut usage = json!({
            "rateLimits": {"primary": window},
            "rateLimitResetCredits": {"availableCount": 1, "credits": [{"status": "available"}]},
        });
        assert_eq!(parse(&usage).unwrap().resets, Some(1));
        usage["rateLimitResetCredits"] = json!({"credits": [
            {"status": "available"}, {"status": "used"}, {"status": "available"}
        ]});
        assert_eq!(parse(&usage).unwrap().resets, Some(2));
        usage["rateLimitResetCredits"] = Value::Null;
        assert_eq!(parse(&usage).unwrap().resets, None);
    }

    #[test]
    fn reads_who_a_profile_is_signed_in_as_without_the_network() {
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(identity(folder.path()), Err(Error::SignIn));
        // {"email":"me@example.com","https://api.openai.com/auth":{"chatgpt_plan_type":"team"}}
        let claims = "eyJlbWFpbCI6Im1lQGV4YW1wbGUuY29tIiwiaHR0cHM6Ly9hcGkub3BlbmFpLmNvbS9hdXRoIjp7ImNoYXRncHRfcGxhbl90eXBlIjoidGVhbSJ9fQ";
        let login =
            json!({"tokens": {"id_token": format!("e30.{claims}.sig"), "account_id": "ws-team"}});
        std::fs::write(folder.path().join("auth.json"), login.to_string()).unwrap();
        assert_eq!(
            identity(folder.path()).unwrap(),
            Identity {
                email: Some("me@example.com".into()),
                account: Some("ws-team".into()),
                plan: Some("Team".into()),
            }
        );
        assert_eq!(base64_url("aGk"), Some(b"hi".to_vec()));
        assert_eq!(base64_url("a*"), None);
    }

    #[test]
    fn classifies_rpc_errors_without_using_their_text_as_copy() {
        assert_eq!(rpc_error(&json!({"code": 403})), Error::SignIn);
        assert_eq!(
            rpc_error(&json!({"message": "HTTP 429: Too Many Requests"})),
            Error::RateLimited
        );
        assert_eq!(
            rpc_error(&json!({"message": "something else"})),
            Error::Unavailable
        );
    }
}
