use std::fs;
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::process::Command;
use std::time::Duration;

use serde_json::{Value, json};

use super::transport::{Machine, http_status};
use super::{Error, Platform, ProviderId, check, check_on, codex};
use ProviderId::{Antigravity, Claude, Codex, Copilot};

const FAKE_CLI: &str = r#"
const { spawn } = require("node:child_process");
const { appendFileSync, writeFileSync } = require("node:fs");
const { join } = require("node:path");
const [tool, mode, ...args] = process.argv.slice(2);
const beats = join(__dirname, "beats");

if (tool === "helper") {
  setInterval(() => appendFileSync(beats, "x"), 50);
} else if (mode === "hang") {
  spawn(process.execPath, [__filename, "helper"], { stdio: "inherit" });
  setInterval(() => {}, 1000);
} else if (mode === "orphan") {
  const detached = process.platform === "win32";
  spawn(process.execPath, [__filename, "helper"], { stdio: "inherit", detached }).unref();
} else {
  writeFileSync(join(__dirname, "args.json"), JSON.stringify(args));
  const print = (value) => process.stdout.write(`${JSON.stringify(value)}\n`);
  if (tool === "codex") {
    require("node:readline").createInterface({ input: process.stdin }).on("line", (line) => {
      const { id, method } = JSON.parse(line);
      if (method === "initialize") print({ id, result: {} });
      if (method === "account/login/start") {
        const authUrl = "https://auth.openai.com/oauth/authorize?fixture";
        print({ id, result: { type: "chatgpt", loginId: "login-1", authUrl } });
        if (mode !== "login") return;
        const tokens = { account_id: "ws-team", access_token: "secret" };
        writeFileSync(join(process.env.CODEX_HOME, "auth.json"), JSON.stringify({ tokens }));
        print({ method: "account/login/completed", params: { loginId: "login-1", success: true } });
      }
      if (method !== "account/rateLimits/read") return;
      const primary = { usedPercent: 25, windowDurationMins: 300 };
      print(mode === "expired"
        ? { id, error: { code: -32603, message: "HTTP 401 Unauthorized" } }
        : { id, result: { rateLimits: { primary } } });
    });
  } else if (mode === "expired") {
    process.stderr.write("Sign in again");
    process.exitCode = 1;
  } else if (tool === "gh") {
    process.stdout.write("fixture-token\n");
  } else {
    const buckets = [{ window: "5h", remaining_fraction: 0.75 }];
    print({ command: { name: "usage", data: { groups: [{ name: "Gemini", buckets }] } } });
  }
}
"#;

struct Fake {
    folder: tempfile::TempDir,
    machine: Machine,
}

impl Fake {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let machine = Machine {
            home: Some(folder.path().to_owned()),
            path: folder.path().into(),
            fetch: answer,
            claude_keychain: |_| Err(Error::SignIn),
            longest_wait: Duration::MAX,
            codex_home: None,
        };
        Self { folder, machine }
    }

    fn with_tool(tool: &str, mode: &str) -> Self {
        let fake = Self::new();
        let script = fake.folder.path().join("fake.cjs");
        fs::write(&script, FAKE_CLI).unwrap();
        install(fake.folder.path(), &script, tool, mode);
        fake
    }

    fn waiting(mut self, longest: Duration) -> Self {
        self.machine.longest_wait = longest;
        self
    }

    fn with_claude_login(self, token: &str) -> Self {
        self.with_claude_credentials(json!({"accessToken": token, "subscriptionType": "max"}))
    }

    fn with_claude_credentials(self, login: Value) -> Self {
        let claude = self.folder.path().join(".claude");
        fs::create_dir(&claude).unwrap();
        let credentials = json!({"claudeAiOauth": login});
        fs::write(claude.join(".credentials.json"), credentials.to_string()).unwrap();
        self
    }

    fn error(&self, provider: ProviderId) -> Option<Error> {
        check_on(&self.machine, provider).err()
    }

    fn remaining(&self, provider: ProviderId) -> f64 {
        check_on(&self.machine, provider).unwrap().limits[0].remaining
    }

    fn args(&self) -> Vec<String> {
        serde_json::from_slice(&fs::read(self.folder.path().join("args.json")).unwrap()).unwrap()
    }

    fn beats(&self) -> u64 {
        fs::metadata(self.folder.path().join("beats")).map_or(0, |file| file.len())
    }
}

fn answer(url: &str, token: &str, _: &[(&str, &str)]) -> Result<Value, Error> {
    if token != "fixture-token" {
        return Err(http_status(401));
    }
    match url {
        "https://api.anthropic.com/api/oauth/usage" => {
            Ok(json!({"five_hour": {"utilization": 25}}))
        }
        "https://api.github.com/copilot_internal/user" => {
            Ok(json!({"quota_snapshots": {"chat": {"percent_remaining": 75}}}))
        }
        _ => panic!("unexpected request to {url}"),
    }
}

fn node() -> PathBuf {
    let name = format!("node{}", std::env::consts::EXE_SUFFIX);
    std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|folder| folder.join(&name))
        .find(|file| file.is_file())
        .expect("the fake CLIs need Node on PATH")
}

#[cfg(windows)]
fn install(folder: &Path, script: &Path, tool: &str, mode: &str) {
    let shim = format!(
        "@echo off\r\n\"{}\" \"{}\" {tool} {mode} %*\r\n",
        node().display(),
        script.display()
    );
    fs::write(folder.join(format!("{tool}.cmd")), shim).unwrap();
}

#[cfg(unix)]
fn install(folder: &Path, script: &Path, tool: &str, mode: &str) {
    let source = folder.join("shim");
    let shim = format!(
        "#!/bin/sh\nexec '{}' '{}' {tool} {mode} \"$@\"\n",
        node().display(),
        script.display()
    );
    fs::write(&source, shim).unwrap();
    let copied = Command::new("install")
        .args(["-m", "755"])
        .args([source, folder.join(tool)])
        .status();
    assert!(copied.unwrap().success());
}

#[test]
fn every_provider_returns_its_limits() {
    let claude = Fake::new().with_claude_login("fixture-token");
    assert_eq!(claude.remaining(Claude), 75.0);
    for (tool, provider) in [("codex", Codex), ("gh", Copilot), ("agy", Antigravity)] {
        assert_eq!(Fake::with_tool(tool, "usage").remaining(provider), 75.0);
    }
}

#[test]
fn quoted_arguments_reach_the_tool_unchanged() {
    let fake = Fake::with_tool("agy", "usage");
    fake.remaining(Antigravity);
    assert_eq!(
        fake.args(),
        [
            "-p",
            "/usage",
            "--output-format",
            "json",
            "--print-timeout",
            "12s",
            "--settings",
            r#"{"disableSlashCommands":false}"#,
        ]
    );
}

#[test]
fn a_missing_tool_is_reported() {
    let fake = Fake::new();
    for provider in [Codex, Copilot, Antigravity] {
        assert_eq!(fake.error(provider), Some(Error::Missing));
    }
}

#[test]
fn claude_asks_for_sign_in_without_a_saved_login() {
    assert_eq!(Fake::new().error(Claude), Some(Error::SignIn));
    let blank = Fake::new().with_claude_login(" ");
    assert_eq!(blank.error(Claude), Some(Error::SignIn));
}

#[test]
fn the_keychain_login_comes_before_an_old_file() {
    let mut fake = Fake::new().with_claude_login("expired-token");
    fake.machine.claude_keychain =
        |_| Ok(json!({"claudeAiOauth": {"accessToken": "fixture-token"}}));
    assert_eq!(fake.remaining(Claude), 75.0);

    let mut file_only = Fake::new().with_claude_login("fixture-token");
    file_only.machine.claude_keychain = |_| Err(Error::TimedOut);
    assert_eq!(file_only.remaining(Claude), 75.0);

    let mut neither = Fake::new();
    neither.machine.claude_keychain = |_| Err(Error::TimedOut);
    assert_eq!(neither.error(Claude), Some(Error::TimedOut));
}

#[test]
fn an_expired_login_asks_for_sign_in() {
    let claude = Fake::new().with_claude_login("expired-token");
    assert_eq!(claude.error(Claude), Some(Error::SignIn));
    for (tool, provider) in [("codex", Codex), ("gh", Copilot), ("agy", Antigravity)] {
        let fake = Fake::with_tool(tool, "expired");
        assert_eq!(fake.error(provider), Some(Error::SignIn));
    }
}

#[test]
fn a_claude_login_that_claude_code_renews_is_not_a_lost_sign_in() {
    let login = |expires_at: i64, refresh: &str| {
        Fake::new().with_claude_credentials(json!({
            "accessToken": "expired-token", "refreshToken": refresh, "expiresAt": expires_at
        }))
    };
    assert_eq!(login(1_000, "refresh").error(Claude), Some(Error::Renew));
    assert_eq!(login(1_000, "").error(Claude), Some(Error::SignIn));
    assert_eq!(
        login(i64::MAX, "refresh").error(Claude),
        Some(Error::SignIn)
    );
}

#[test]
fn a_silent_tool_times_out() {
    for (tool, provider) in [("codex", Codex), ("gh", Copilot), ("agy", Antigravity)] {
        let fake = Fake::with_tool(tool, "hang").waiting(Duration::from_millis(300));
        assert_eq!(fake.error(provider), Some(Error::TimedOut));
    }
}

fn assert_a_timeout_stops_the_helper(mode: &str) {
    let fake = Fake::with_tool("agy", mode).waiting(Duration::from_secs(6));
    assert_eq!(fake.error(Antigravity), Some(Error::TimedOut));
    std::thread::sleep(Duration::from_millis(200));
    let beats = fake.beats();
    assert!(beats > 0, "the helper never started");
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(fake.beats(), beats, "the helper is still running");
}

#[test]
fn a_timeout_stops_the_tool_and_its_helpers() {
    assert_a_timeout_stops_the_helper("hang");
}

#[test]
fn a_timeout_stops_helpers_whose_tool_already_exited() {
    assert_a_timeout_stops_the_helper("orphan");
}

#[test]
fn setup_and_sign_in_messages_name_each_system() {
    let message = |error: Error, platform| error.message(Codex, platform);
    assert_eq!(
        message(Error::Missing, Platform::Macos),
        "Install the Codex CLI to check limits."
    );
    assert_eq!(
        message(Error::SignIn, Platform::Macos),
        "Sign in with the Codex CLI to check limits."
    );
    assert_eq!(
        Error::Renew.message(Claude, Platform::Linux),
        "Open Claude Code on this computer to renew its sign-in."
    );
    assert_eq!(
        message(Error::Missing, Platform::Windows),
        "Install the Codex CLI on Windows to check limits."
    );
    assert_eq!(
        message(Error::SignIn, Platform::Linux),
        "Sign in with the Codex CLI on this computer to check limits."
    );
}

#[test]
#[ignore = "makes one real usage check; set NIMBLE_AI_USAGE_PROVIDER"]
fn live_check() {
    let name = std::env::var("NIMBLE_AI_USAGE_PROVIDER").unwrap_or_default();
    let provider = [Claude, Codex, Copilot, Antigravity]
        .into_iter()
        .find(|provider| provider.id() == name)
        .expect("set NIMBLE_AI_USAGE_PROVIDER to claude, codex, copilot or antigravity");
    match check(provider, None) {
        Ok(reading) => {
            for limit in reading.limits {
                let group = limit
                    .group
                    .map(|group| format!("{group}, "))
                    .unwrap_or_default();
                println!(
                    "{name}: {group}{}: {:.0}% left",
                    limit.name, limit.remaining
                );
            }
        }
        Err(error) => panic!("{}", error.message(provider, Platform::current())),
    }
}

#[test]
fn browser_sign_in_keeps_the_login_in_its_own_profile_and_can_be_cancelled() {
    let mut fake = Fake::with_tool("codex", "login");
    let profile = fake.folder.path().join("profile");
    fs::create_dir(&profile).unwrap();
    fake.machine.codex_home = Some(profile.clone());
    let opened = std::cell::RefCell::new(Vec::new());
    let (_keep, cancel) = std::sync::mpsc::channel();
    let open = |url: &str| {
        opened.borrow_mut().push(url.to_owned());
        Ok(())
    };
    codex::sign_in(&fake.machine, &open, &cancel, Duration::from_secs(20)).unwrap();
    assert_eq!(
        opened.into_inner(),
        ["https://auth.openai.com/oauth/authorize?fixture"]
    );
    assert!(
        fake.args()
            .contains(&"cli_auth_credentials_store=\"file\"".to_owned())
    );
    let identity = codex::identity(&profile).unwrap();
    assert_eq!(identity.account.as_deref(), Some("ws-team"));
    assert!(
        !fake.folder.path().join("auth.json").exists(),
        "the Codex CLI's own login is untouched"
    );

    let waiting = Fake::with_tool("codex", "pending");
    let (stop, cancel) = std::sync::mpsc::channel();
    stop.send(()).unwrap();
    assert_eq!(
        codex::sign_in(
            &waiting.machine,
            &|_| Ok(()),
            &cancel,
            Duration::from_secs(20)
        ),
        Err(Error::Cancelled)
    );
}

#[test]
fn a_shared_account_with_no_sign_in_on_this_computer_asks_for_one() {
    let mut fake = Fake::with_tool("codex", "login");
    fake.machine.codex_home = Some(fake.folder.path().join("codex-1"));
    assert!(matches!(codex::check(&fake.machine), Err(Error::SignIn)));
    assert!(!fake.folder.path().join("codex-1").exists());
}

#[test]
fn a_refused_sign_in_leaves_the_account_signed_in_as_before() {
    let mut fake = Fake::with_tool("codex", "login");
    let profiles = fake.folder.path().join("profiles");
    let profile = profiles.join("codex-1");
    fs::create_dir_all(&profile).unwrap();
    let before = json!({"tokens": {"account_id": "ws-personal"}}).to_string();
    fs::write(profile.join("auth.json"), &before).unwrap();
    fs::write(profile.join("config.toml"), "# Mine\n").unwrap();
    let (_keep, cancel) = std::sync::mpsc::channel();
    let mut sign_in = |tracked: Option<&str>| {
        super::super::accounts::sign_in_at(
            &mut fake.machine,
            &profile,
            &|_| Ok(()),
            &cancel,
            Duration::from_secs(20),
            &|identity| {
                assert_eq!(identity, "codex:ws-team");
                tracked.map(str::to_owned)
            },
        )
    };
    assert_eq!(
        sign_in(Some("Work")).unwrap_err(),
        "This subscription is already tracked as Work."
    );
    assert_eq!(
        fs::read_to_string(profile.join("auth.json")).unwrap(),
        before
    );
    let connected = serde_json::to_value(sign_in(None).unwrap()).unwrap();
    assert_eq!(connected["profile"], "codex-1");
    let login = fs::read_to_string(profile.join("auth.json")).unwrap();
    assert!(login.contains("secret"));
    assert!(!connected.to_string().contains("secret"), "{connected}");
    assert_eq!(
        codex::identity(&profile).unwrap().account.as_deref(),
        Some("ws-team")
    );
    assert!(profile.join("config.toml").exists());
    assert_eq!(fs::read_dir(&profiles).unwrap().count(), 1);
}

#[cfg(target_os = "macos")]
#[test]
fn a_provider_command_never_forks_nimble() {
    let machine = Machine::current();
    let forks = crate::runtime::executor::tests::forks_during(|| {
        let status = machine.command("true").unwrap().status().unwrap();
        assert!(status.success());
    });
    assert_eq!(forks, 0);
    assert!(matches!(
        machine.command("nimble-no-such-program"),
        Err(Error::Missing)
    ));
}
