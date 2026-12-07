use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::transport::{Machine, Process, receive};
use super::{Error, Reading, label, limit};

const REPLY_TIMEOUT: Duration = Duration::from_secs(8);

pub(super) fn check(machine: &Machine) -> Result<Reading, Error> {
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
