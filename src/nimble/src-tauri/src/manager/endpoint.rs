use super::{
    Manager,
    command_log::{Code, Source, Verb},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

#[cfg(unix)]
#[path = "endpoint/unix.rs"]
mod transport;
#[cfg(windows)]
#[path = "endpoint/windows.rs"]
mod transport;

use crate::statistics::{Feature, count};
use transport::Stream;

/// Whether this process's control endpoint is listening, so a probe can wait
/// for it before saying the app is ready.
struct Listening {
    state: Mutex<Option<Result<(), String>>>,
    changed: Condvar,
}

impl Listening {
    const fn new() -> Self {
        Self {
            state: Mutex::new(None),
            changed: Condvar::new(),
        }
    }

    fn settle(&self, outcome: Result<(), String>) {
        *self.state.lock().unwrap_or_else(|e| e.into_inner()) = Some(outcome);
        self.changed.notify_all();
    }

    #[cfg_attr(not(any(test, feature = "desktop-tests")), allow(dead_code))]
    fn wait(&self, timeout: Duration) -> Result<(), String> {
        let deadline = Instant::now() + timeout;
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if let Some(outcome) = state.as_ref() {
                return outcome.clone();
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(format!(
                    "Nimble's CLI host did not start within {} seconds.",
                    timeout.as_secs()
                ));
            }
            state = self
                .changed
                .wait_timeout(state, left)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
    }
}

static LISTENING: Listening = Listening::new();

/// Waits until the control endpoint accepts connections, or reports why it
/// could not start. Connections made after this queue until the host serves
/// them, so a CLI command never finds the host stopped.
#[cfg(feature = "desktop-tests")]
pub(crate) fn wait_until_listening(timeout: Duration) -> Result<(), String> {
    LISTENING.wait(timeout)
}

fn in_use() -> io::Error {
    io::Error::new(
        io::ErrorKind::AddrInUse,
        "Another copy of Nimble is already running for this login.",
    )
}

pub(super) fn host(manager: Arc<Manager>, before_serving: impl FnOnce()) -> bool {
    host_on(
        transport::Listener::open(),
        &LISTENING,
        manager,
        before_serving,
    )
}

fn host_on(
    listener: io::Result<transport::Listener>,
    listening: &Listening,
    manager: Arc<Manager>,
    before_serving: impl FnOnce(),
) -> bool {
    let mut listener = match listener {
        Ok(listener) => listener,
        Err(error) => {
            let reason = format!("Nimble CLI unavailable: {error}");
            eprintln!("{reason}");
            listening.settle(Err(reason));
            manager.update(|state| {
                state.command_error = Some(error.to_string());
                true
            });
            let manages = error.kind() != io::ErrorKind::AddrInUse;
            if manages {
                before_serving();
            }
            return manages;
        }
    };
    // The socket is bound and listening, so connections from here on wait in
    // its queue until the loop below accepts them.
    listening.settle(Ok(()));
    before_serving();
    thread::spawn(move || {
        let clients = Arc::new(AtomicUsize::new(0));
        loop {
            let Ok(stream) = listener.accept() else {
                thread::sleep(Duration::from_millis(50));
                continue;
            };
            if clients.load(Ordering::Relaxed) >= 64 {
                continue;
            }
            let manager = manager.clone();
            let clients = clients.clone();
            clients.fetch_add(1, Ordering::Relaxed);
            thread::spawn(move || {
                let _ = serve(stream, &manager);
                clients.fetch_sub(1, Ordering::Relaxed);
            });
        }
    });
    true
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    version: u64,
    command: String,
    target: Option<String>,
    #[serde(default)]
    no_wrap: bool,
    #[serde(default)]
    toggle: bool,
}

fn write_json(output: &mut impl Write, value: &Value) -> io::Result<()> {
    // One write for the whole line: written straight to the stream, each word
    // and bracket would be its own system call.
    let mut line = serde_json::to_vec(value)?;
    line.push(b'\n');
    output.write_all(&line)?;
    output.flush()
}

fn write_error(output: &mut impl Write, code: &str) -> io::Result<()> {
    write_json(output, &json!({"version":1,"error":code}))
}

fn write_outcome(
    output: &mut impl Write,
    mut snapshot: Value,
    result: Result<(), String>,
) -> io::Result<()> {
    if let Err(error) = result {
        snapshot["error"] = json!(error);
    }
    write_json(output, &snapshot)
}

fn serve(mut stream: Stream, manager: &Manager) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    let mut line = String::new();
    BufReader::new(&stream).take(1024).read_line(&mut line)?;
    let request = serde_json::from_str::<Request>(&line)
        .ok()
        .filter(|_| line.ends_with('\n'));
    let Some(req) = request else {
        return write_error(&mut stream, "invalidRequest");
    };
    if req.version != 1 {
        return write_error(&mut stream, "incompatibleVersion");
    }
    let desk = crate::tiling::actions::DeskVerb::parse(&req.command);
    if req.no_wrap && !desk.is_some_and(|desk| desk.steps()) {
        return write_error(&mut stream, "invalidRequest");
    }
    if req.toggle && desk != Some(crate::tiling::actions::DeskVerb::Switch) {
        return write_error(&mut stream, "invalidRequest");
    }
    if req.target.is_some() && desk.is_some_and(|desk| !desk.needs_name()) {
        return write_error(&mut stream, "invalidRequest");
    }
    struct Subscription<'a>(&'a AtomicUsize);
    impl Drop for Subscription<'_> {
        fn drop(&mut self) {
            self.0.fetch_sub(1, Ordering::Relaxed);
        }
    }
    let _subscription = (req.command == "subscribe").then(|| {
        manager.subscribers.fetch_add(1, Ordering::Relaxed);
        if let Some(tx) = manager.events.get() {
            let _ = tx.send(super::Event::Wake);
        }
        Subscription(&manager.subscribers)
    });
    manager.refresh();
    if let Some(result) = execute(
        manager,
        Source::Cli,
        &req.command,
        req.target.as_deref(),
        req.no_wrap,
        req.toggle,
    ) {
        let reply = manager.state.lock().unwrap().snapshot();
        let reply = manager.with_steps(reply);
        if result.is_ok() {
            count(Feature::Cli);
        }
        return write_outcome(&mut stream, reply, result);
    }
    let mut state = manager.state.lock().unwrap();
    match req.command.as_str() {
        "status" | "snapshot" | "subscribe" => count(Feature::Cli),
        "quit" => {
            drop(state);
            let Some(quit) = manager.quit.get() else {
                return write_error(&mut stream, "unknownCommand");
            };
            // Answer first: quitting brings windows back and then ends this
            // process, which would cut the reply off.
            count(Feature::Cli);
            write_json(&mut stream, &json!({"version":1,"quitting":true}))?;
            quit();
            return Ok(());
        }
        _ => {
            drop(state);
            return write_error(&mut stream, "unknownCommand");
        }
    }
    loop {
        let revision = state.revision;
        let snapshot = state.snapshot();
        drop(state);
        let snapshot = manager.with_steps(snapshot);
        write_json(&mut stream, &snapshot)?;
        if req.command != "subscribe" {
            return Ok(());
        }
        let current = manager.state.lock().unwrap();
        state = manager
            .changed
            .wait_timeout_while(current, Duration::from_secs(30), |s| s.revision == revision)
            .unwrap()
            .0;
    }
}

/// Runs a command for the CLI or the menu bar icon, and logs it. Returns
/// `None` for a command that only reads the state, or one the host does not
/// run, such as `quit`.
pub(super) fn execute(
    manager: &Manager,
    source: Source,
    command: &str,
    target: Option<&str>,
    no_wrap: bool,
    toggle: bool,
) -> Option<Result<(), String>> {
    let desk = crate::tiling::actions::DeskVerb::parse(command);
    let done = match command {
        "restore" | "bring-all-back" => manager.recover(command == "bring-all-back"),
        "bench-switch" | "bench-back" | "bench-reapply" => manager.bench_command(command, target),
        "enable" => manager.management(true),
        "disable" => manager.management(false),
        "pause" | "resume" => {
            manager.pause(command == "pause");
            Ok(())
        }
        _ => {
            if let Some(verb) = desk {
                crate::bar::release_keyboard();
                let result = if manager.state.lock().unwrap().paused {
                    Err("Turn on and resume window management first.".into())
                } else {
                    manager.desk_command_toggled(verb, target, no_wrap, toggle)
                };
                manager.refresh_after_command();
                if result.is_ok() {
                    super::count_desk(verb);
                }
                result
            } else {
                let action = crate::tiling::actions::Action::parse(command)?;
                return Some(send_action(manager, source, action));
            }
        }
    };
    if let Some(verb) = Verb::from_cli(command) {
        manager.log_outcome(source, verb, &done);
    }
    Some(done)
}

fn send_action(
    manager: &Manager,
    source: Source,
    action: crate::tiling::actions::Action,
) -> Result<(), String> {
    let (response, rx) = std::sync::mpsc::channel();
    let result = manager
        .events
        .get()
        .ok_or("Nimble is still starting. Try again in a moment.")
        .and_then(|tx| {
            tx.send(super::Event::Command(action, response))
                .map_err(|_| "Nimble is quitting.")?;
            rx.recv().map_err(|_| "Nimble is quitting.")
        });
    match result {
        Ok(result) => {
            manager.log_outcome(source, action.into(), &result);
            result
        }
        Err(error) => {
            manager.log_command(source, action.into(), Code::Unavailable);
            Err(error.to_string())
        }
    }
}

fn stopped(error: io::Error) -> String {
    if matches!(
        error.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
    ) {
        "Nimble isn’t running. Open the Nimble app first.".into()
    } else {
        format!("Could not reach Nimble: {error}")
    }
}

/// Turns a refusal code from the host into a sentence for the terminal; other
/// refusals are already sentences.
pub(super) fn explain(error: &str, response: &Value) -> String {
    match error {
        "permissionRequired" => match response["access"].as_str() {
            Some("gnomeExtension") => "Window management needs Nimble's GNOME extension, which is off. Turn it on in Nimble's Settings or GNOME's Extensions app.".into(),
            Some("compositor") => "Window management needs your compositor, which is not answering Nimble. Nimble tries again every few seconds.".into(),
            _ => "Window management needs Accessibility permission. Allow Nimble in Settings → Permissions.".into(),
        },
        "conflict" => match response["conflict"]
            .as_str()
            .filter(|name| !name.starts_with("Cannot "))
        {
            Some(name) => format!("Window management stays off because {name} is running. Quit it, then try again."),
            None => "Window management stays off because another window manager may be running. Quit it, then try again.".into(),
        },
        "unsupported" => "Window management isn't available on this system.".into(),
        "disabled" => "Window management is off. Turn it on with nimble enable first.".into(),
        "workspaceRecipe" => "A Bench is arranging windows. Try again when it finishes.".into(),
        "quitting" => "Nimble is quitting.".into(),
        "unknownCommand" | "incompatibleVersion" => {
            "The running Nimble doesn't know this command. Restart Nimble after updating it.".into()
        }
        "invalidRequest" => "The running Nimble refused this command's arguments.".into(),
        _ => error.into(),
    }
}

#[cfg(target_os = "macos")]
pub(super) fn running() -> bool {
    transport::connect().is_ok()
}

pub(super) fn client(
    command: &str,
    target: Option<&str>,
    no_wrap: bool,
    toggle: bool,
) -> Result<(), String> {
    let mut stream = transport::connect().map_err(stopped)?;
    let io_error = |e: io::Error| e.to_string();
    stream
        .set_read_timeout(Some(Duration::from_secs(45)))
        .map_err(io_error)?;
    let mut request = json!({"version":1,"command":command,"target":target});
    if no_wrap {
        request["noWrap"] = json!(true);
    }
    if toggle {
        request["toggle"] = json!(true);
    }
    write_json(&mut stream, &request).map_err(io_error)?;
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line).map_err(io_error)? == 0 {
            return Err("Nimble stopped answering.".into());
        }
        let response: Value = serde_json::from_str(&line).map_err(|e| e.to_string())?;
        if response["version"] != 1 {
            return Err("Incompatible Nimble protocol version.".into());
        }
        let mut output = io::stdout().lock();
        match output
            .write_all(line.as_bytes())
            .and_then(|()| output.flush())
        {
            // The reader, such as `head`, has what it wanted.
            Err(error) if error.kind() == io::ErrorKind::BrokenPipe => return Ok(()),
            result => result.map_err(io_error)?,
        }
        if let Some(error) = response["error"].as_str() {
            return Err(explain(error, &response));
        }
        if command != "subscribe" {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manager::Observation;
    use std::fs;
    fn manager() -> Arc<Manager> {
        Arc::new(Manager::new(|| Observation {
            supported: true,
            permission: true,
            focused: None,
            displays: json!([]),
        }))
    }
    #[test]
    fn a_reply_is_written_in_one_go() {
        #[derive(Default)]
        struct Counted(Vec<Vec<u8>>);
        impl Write for Counted {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                self.0.push(bytes.to_vec());
                Ok(bytes.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let mut output = Counted::default();
        write_json(&mut output, &json!({"version":1,"desks":["1","2"]})).unwrap();
        assert_eq!(output.0, [b"{\"desks\":[\"1\",\"2\"],\"version\":1}\n"]);
    }

    #[test]
    fn a_cli_command_that_works_counts_once() {
        let manager = manager();
        let send = |command: &str| {
            let (mut client, server) = transport::pair();
            let request = json!({ "version": 1, "command": command });
            let reader = thread::spawn(move || {
                writeln!(client, "{request}").unwrap();
                response(&mut BufReader::new(client))
            });
            serve(server, &manager).unwrap();
            reader.join().unwrap();
        };
        let counted = crate::statistics::counted(|| {
            send("status");
            send("resume");
            send("workspace-next");
            send("no-such-command");
        });
        assert_eq!(counted["cli"], 2);
        assert_eq!(counted["workspaceSwitch"], 0);
    }

    fn request(manager: Arc<Manager>, version: u64, command: &str) -> BufReader<Stream> {
        target_request(manager, version, command, None)
    }
    fn target_request(
        manager: Arc<Manager>,
        version: u64,
        command: &str,
        target: Option<&str>,
    ) -> BufReader<Stream> {
        desk_request(manager, version, command, target, false)
    }
    fn desk_request(
        manager: Arc<Manager>,
        version: u64,
        command: &str,
        target: Option<&str>,
        no_wrap: bool,
    ) -> BufReader<Stream> {
        let (mut client, server) = transport::pair();
        client
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        thread::spawn(move || {
            let _ = serve(server, &manager);
        });
        let mut req = json!({"version":version,"command":command,"target":target});
        if no_wrap {
            req["noWrap"] = json!(true);
        }
        write_json(&mut client, &req).unwrap();
        BufReader::new(client)
    }
    #[test]
    fn error_and_outcome_replies_keep_their_json() {
        let written = |write: &dyn Fn(&mut Vec<u8>) -> io::Result<()>| {
            let mut output = Vec::new();
            write(&mut output).unwrap();
            String::from_utf8(output).unwrap()
        };
        assert_eq!(
            written(&|out| write_error(out, "unknownCommand")),
            "{\"error\":\"unknownCommand\",\"version\":1}\n"
        );
        let snapshot = json!({"version":1,"revision":3});
        assert_eq!(
            written(&|out| write_outcome(out, snapshot.clone(), Ok(()))),
            "{\"revision\":3,\"version\":1}\n"
        );
        assert_eq!(
            written(&|out| write_outcome(out, snapshot.clone(), Err("disabled".into()))),
            "{\"error\":\"disabled\",\"revision\":3,\"version\":1}\n"
        );
    }

    #[test]
    fn quit_answers_before_it_quits_nimble() {
        let manager = manager();
        let (quit, quitted) = std::sync::mpsc::channel();
        let _ = manager.quit.set(Box::new(move || {
            let _ = quit.send(());
        }));
        assert_eq!(
            response(&mut request(manager.clone(), 1, "quit")),
            json!({"version":1,"quitting":true})
        );
        assert!(quitted.recv_timeout(Duration::from_secs(2)).is_ok());
    }

    #[test]
    fn quit_is_refused_where_nimble_cannot_quit() {
        assert_eq!(
            response(&mut request(manager(), 1, "quit"))["error"],
            "unknownCommand"
        );
    }

    #[test]
    fn readiness_waits_until_the_host_listens() {
        let listening = Arc::new(Listening::new());
        let host = listening.clone();
        let started = thread::spawn(move || {
            thread::sleep(Duration::from_millis(50));
            host.settle(Ok(()));
        });
        assert_eq!(listening.wait(Duration::from_secs(10)), Ok(()));
        started.join().unwrap();
    }

    #[test]
    fn readiness_reports_a_host_that_could_not_listen_or_never_started() {
        let failed = Listening::new();
        failed.settle(Err("Nimble CLI unavailable: busy".into()));
        assert_eq!(
            failed.wait(Duration::from_secs(1)),
            Err("Nimble CLI unavailable: busy".into())
        );
        assert_eq!(
            Listening::new().wait(Duration::from_millis(20)),
            Err("Nimble's CLI host did not start within 0 seconds.".into())
        );
    }

    fn response(client: &mut BufReader<Stream>) -> Value {
        let mut line = String::new();
        client.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    }
    #[test]
    fn workspace_verbs_and_v1_subscription_fields_match_their_legacy_names() {
        let manager = manager();
        let status = response(&mut request(manager.clone(), 1, "snapshot"));
        let mut subscription = request(manager.clone(), 1, "subscribe");
        assert_eq!(response(&mut subscription), status);
        assert_eq!(status.get("focusedWindowAppName"), Some(&Value::Null));
        assert_eq!(status.get("focusedWindowBundleId"), Some(&Value::Null));
        for (canonical, legacy) in [
            ("workspaces", "desks"),
            ("workspaceMode", "deskMode"),
            ("workspaceFallbackReason", "deskFallbackReason"),
            ("workspaceError", "deskError"),
        ] {
            assert_eq!(status[canonical], status[legacy]);
            assert!(status.get(canonical).is_some());
        }
        assert_eq!(
            status["capabilities"]["workspaces"],
            status["capabilities"]["desks"]
        );
        for row in status["workspaces"].as_array().unwrap() {
            assert_eq!(
                (&row["undoSteps"], &row["redoSteps"]),
                (&json!([]), &json!([]))
            );
        }
        for command in ["workspace-next", "desk-next"] {
            assert_eq!(
                response(&mut request(manager.clone(), 1, command))["error"],
                "disabled"
            );
        }
    }

    #[test]
    fn a_refused_command_reads_as_a_sentence_in_the_terminal() {
        for ownership in super::super::Ownership::ALL {
            let code = ownership.code();
            let shown = explain(code, &json!({}));
            if code != "manager" {
                assert!(
                    shown.contains(' ') && shown.ends_with('.'),
                    "{code}: {shown}"
                );
            }
        }
    }

    #[test]
    fn a_command_refused_from_the_tray_menu_reads_as_a_sentence() {
        let manager = Arc::new(Manager::new(|| Observation {
            supported: true,
            permission: false,
            focused: None,
            displays: json!([]),
        }));
        assert_eq!(
            super::super::menu_command(&manager, "enable", None).unwrap_err(),
            "Window management needs Accessibility permission. Allow Nimble in Settings → Permissions."
        );
    }

    #[test]
    fn workspace_commands_wait_while_window_management_is_paused() {
        let manager = manager();
        let send = |command: &str| response(&mut request(manager.clone(), 1, command));
        send("enable");
        send("pause");
        let refused = send("workspace-next");
        assert_eq!(
            refused["error"],
            "Turn on and resume window management first."
        );
        send("resume");
        assert_ne!(send("workspace-next")["error"], refused["error"]);
    }

    #[test]
    fn cli_desk_and_queued_window_failures_only_reach_the_caller() {
        let manager = manager();
        manager.state.lock().unwrap().key_action_error = Some("Earlier key refusal.".into());
        manager.state.lock().unwrap().shortcut_error = Some("Cannot register Alt+1: held".into());
        let direct = response(&mut request(manager.clone(), 1, "workspace-next"));
        assert_eq!(direct["error"], "disabled");
        assert_eq!(direct["keyActionError"], "Earlier key refusal.");
        assert_eq!(direct["shortcutError"], "Cannot register Alt+1: held");

        let (tx, rx) = std::sync::mpsc::channel();
        assert!(manager.events.set(tx).is_ok());
        let mut client = request(manager.clone(), 1, "toggle-float");
        let super::super::Event::Command(action, reply) =
            rx.recv_timeout(Duration::from_secs(2)).unwrap()
        else {
            panic!("expected a window command");
        };
        let result = manager.window_action(action, &Default::default());
        manager.complete_command(result, Some(reply));
        let queued = response(&mut client);
        assert_eq!(
            queued["error"],
            "Turn on and resume window management first."
        );
        assert_eq!(queued["keyActionError"], direct["keyActionError"]);
        assert_eq!(queued["shortcutError"], direct["shortcutError"]);
        assert!(
            response(&mut request(manager, 1, "status"))
                .get("error")
                .is_none()
        );
    }

    #[test]
    fn diagnostics_log_direct_and_queued_outcomes_once_without_arguments_or_errors() {
        let folder = tempfile::tempdir().unwrap();
        let mut manager = manager();
        Arc::get_mut(&mut manager).unwrap().command_log = Some(
            super::super::command_log::Log::new(folder.path().into(), "0.4.0".into()),
        );

        let mut refused =
            target_request(manager.clone(), 1, "desk-switch", Some("private workspace"));
        assert_eq!(response(&mut refused)["error"], "disabled");
        let mut offline = request(manager.clone(), 1, "move left");
        assert_eq!(
            response(&mut offline)["error"],
            "Nimble is still starting. Try again in a moment."
        );
        let (tx, rx) = std::sync::mpsc::channel();
        manager.events.set(tx).unwrap();
        let mut action = request(manager.clone(), 1, "move right");
        let super::super::Event::Command(window_action, reply) =
            rx.recv_timeout(Duration::from_secs(2)).unwrap()
        else {
            panic!("expected a window command");
        };
        manager.complete_window_command(
            window_action,
            Err("private app and title".into()),
            Some(reply),
            false,
        );
        assert_eq!(response(&mut action)["error"], "private app and title");

        assert_eq!(
            response(&mut request(manager.clone(), 1, "enable"))["ownership"],
            "manager"
        );
        response(&mut request(manager.clone(), 1, "status"));

        let contents = fs::read_to_string(folder.path().join("commands.jsonl")).unwrap();
        let entries: Vec<_> = contents
            .lines()
            .map(|line| {
                let data: Value = serde_json::from_str(line).unwrap();
                json!([data["source"], data["verb"], data["result"]])
            })
            .collect();
        assert_eq!(
            entries,
            [
                json!(["cli", "workspace-switch", "refused"]),
                json!(["cli", "move", "unavailable"]),
                json!(["cli", "move", "refused"]),
                json!(["cli", "enable", "ok"]),
            ]
        );
        for private in ["private", "disabled", "right", "left", "still starting"] {
            assert!(!contents.contains(private), "{contents}");
        }
    }

    #[test]
    fn failed_diagnostic_writes_leave_cli_results_unchanged() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("not-a-folder");
        fs::write(&path, "keep this file").unwrap();
        let mut manager = manager();
        Arc::get_mut(&mut manager).unwrap().command_log = Some(
            super::super::command_log::Log::new(path.clone(), "0.4.0".into()),
        );
        assert_eq!(
            response(&mut request(manager.clone(), 1, "workspace-next"))["error"],
            "disabled"
        );
        assert_eq!(
            response(&mut request(manager, 1, "enable"))["ownership"],
            "manager"
        );
        assert_eq!(fs::read_to_string(path).unwrap(), "keep this file");
    }

    #[test]
    fn subscribers_start_with_a_snapshot_and_reconnect_at_the_current_revision() {
        let manager = manager();
        let mut first = request(manager.clone(), 1, "subscribe");
        let mut second = request(manager.clone(), 1, "subscribe");
        assert_eq!(response(&mut first)["revision"], 0);
        assert_eq!(response(&mut second)["revision"], 0);
        let enabled = response(&mut request(manager.clone(), 1, "enable"));
        assert_eq!(enabled["ownership"], "manager");
        assert_eq!(enabled, response(&mut first));
        assert_eq!(enabled, response(&mut second));
        drop(first);
        let latest = response(&mut request(manager.clone(), 1, "subscribe"));
        assert_eq!(latest["ownership"], "manager");
        assert_eq!(
            latest["revision"],
            enabled["revision"].as_u64().unwrap() + 1
        );
        assert_eq!(
            latest["workspaceFallbackReason"],
            "Hiding Workspaces is unavailable on this system."
        );
        assert_eq!(latest, response(&mut request(manager, 1, "status")));
    }
    #[test]
    fn disable_releases_ownership_and_notifies_subscribers_once() {
        let manager = manager();
        let mut subscriber = request(manager.clone(), 1, "subscribe");
        assert_eq!(response(&mut subscriber)["ownership"], "disabled");
        let enabled = response(&mut request(manager.clone(), 1, "enable"));
        assert_eq!(enabled["ownership"], "manager");
        assert_eq!(response(&mut subscriber), enabled);
        let settled = response(&mut request(manager.clone(), 1, "status"));
        assert_eq!(
            settled["workspaceFallbackReason"],
            "Hiding Workspaces is unavailable on this system."
        );
        assert_eq!(response(&mut subscriber), settled);
        let disabled = response(&mut request(manager.clone(), 1, "disable"));
        assert_eq!(disabled["ownership"], "disabled");
        assert_eq!(disabled["enabled"], false);
        assert_eq!(disabled["revision"], 3);
        assert_eq!(response(&mut subscriber), disabled);
        assert_eq!(response(&mut request(manager, 1, "disable")), disabled);
    }
    #[test]
    fn clients_receive_version_conflict_and_unsupported_errors() {
        let environment = Arc::new(std::sync::Mutex::new(
            manager().state.lock().unwrap().observation.clone(),
        ));
        let observed = environment.clone();
        let running = Arc::new(std::sync::Mutex::new(None::<String>));
        let check = running.clone();
        let manager = Arc::new(
            Manager::new(move || observed.lock().unwrap().clone())
                .with_conflict_check(move || check.lock().unwrap().clone()),
        );
        assert_eq!(
            response(&mut request(manager.clone(), 2, "enable"))["error"],
            "incompatibleVersion"
        );
        *running.lock().unwrap() = Some("yabai".into());
        let denied = response(&mut request(manager.clone(), 1, "enable"));
        assert_eq!(denied["error"], "conflict");
        assert_eq!(denied["enabled"], false);
        environment.lock().unwrap().supported = false;
        assert_eq!(
            response(&mut request(manager, 1, "enable"))["error"],
            "unsupported"
        );
    }
    #[test]
    fn pause_resume_and_restore_change_tiling_state_once() {
        let manager = manager();
        let enabled = response(&mut request(manager.clone(), 1, "enable"));
        assert_eq!(enabled["paused"], false);
        assert_eq!(enabled["capabilities"]["tiling"], true);
        let paused = response(&mut request(manager.clone(), 1, "pause"));
        assert_eq!(paused["paused"], true);
        assert_eq!(paused["ownership"], "manager");
        assert!(!manager.state.lock().unwrap().tiling());
        assert_eq!(response(&mut request(manager.clone(), 1, "pause")), paused);
        let resumed = response(&mut request(manager.clone(), 1, "resume"));
        assert_eq!(resumed["paused"], false);
        assert!(manager.state.lock().unwrap().tiling());
        let restored = response(&mut request(manager.clone(), 1, "restore"));
        assert_eq!(restored["enabled"], false);
        assert_eq!(restored["ownership"], "disabled");
        assert_eq!(restored["tiledWindows"], 0);
        response(&mut request(manager.clone(), 1, "pause"));
        let disabled = response(&mut request(manager, 1, "disable"));
        assert_eq!(disabled["paused"], false);
    }

    fn displays() -> Value {
        json!([
            {"id":"a","name":"HISENSE","primary":true,"appKitScreenIndex":0,
              "workArea":{"x":0,"y":0,"width":800,"height":500}},
            {"id":"b","name":"Laptop","builtIn":true,"primary":false,"appKitScreenIndex":1,
              "workArea":{"x":800,"y":0,"width":800,"height":500}}
        ])
    }

    #[test]
    fn subscriber_receives_new_appkit_indices_even_when_names_and_focus_are_unchanged() {
        let display_list = Arc::new(std::sync::Mutex::new(displays()));
        let observed = display_list.clone();
        let manager = Arc::new(Manager::new(move || Observation {
            supported: true,
            permission: true,
            focused: None,
            displays: observed.lock().unwrap().clone(),
        }));
        let mut reader = request(manager.clone(), 1, "subscribe");
        let before = response(&mut reader);
        assert_eq!(before["desks"][5]["appKitScreenIndex"], 1);
        {
            let mut list = display_list.lock().unwrap();
            list[0]["appKitScreenIndex"] = json!(1);
            list[1]["appKitScreenIndex"] = json!(0);
        }
        manager.refresh();
        let after = response(&mut reader);
        assert_eq!(after["revision"], 1);
        assert_eq!(after["desks"][5]["displayId"], "b");
        assert_eq!(after["desks"][5]["appKitScreenIndex"], 0);
    }

    #[test]
    fn a_subscriber_gets_live_window_apps_alongside_desk_selection() {
        use crate::tiling::{Desktop, FocusedWindowApp, Move, Observed, Rect, Tiler, WindowId};

        struct FocusDesktop(Arc<AtomicUsize>);
        impl Desktop for FocusDesktop {
            fn windows(&mut self) -> Result<Vec<Observed>, String> {
                Ok(vec![
                    Observed {
                        app_ids: Vec::new(),
                        id: 1,
                        bundle_id: Some("app.editor".into()),
                        app_name: "Editor".into(),
                        traits: Default::default(),
                        frame: Rect {
                            x: 0,
                            y: 0,
                            width: 500,
                            height: 400,
                        },
                    },
                    Observed {
                        app_ids: Vec::new(),
                        id: 2,
                        bundle_id: Some("app.mail".into()),
                        app_name: "Mail".into(),
                        traits: Default::default(),
                        frame: Rect {
                            x: 800,
                            y: 0,
                            width: 500,
                            height: 400,
                        },
                    },
                ])
            }

            fn focused(&self) -> Result<WindowId, String> {
                match self.0.load(Ordering::Relaxed) {
                    id @ (1 | 2) => Ok(id as WindowId),
                    _ => Err("No eligible focused window.".into()),
                }
            }

            fn focused_window_app(&self) -> Option<FocusedWindowApp> {
                let (window, name, bundle_id) = match self.0.load(Ordering::Relaxed) {
                    1 => (Some(1), "Editor", Some("app.editor".into())),
                    2 => (Some(2), "Mail", Some("app.mail".into())),
                    3 => (None, "Unmanaged App", None),
                    _ => return None,
                };
                Some(FocusedWindowApp {
                    app_ids: Vec::new(),
                    window,
                    name: Some(name.into()),
                    bundle_id,
                })
            }

            fn apply(&mut self, _: &[Move]) {}
        }

        let focus = Arc::new(AtomicUsize::new(1));
        let manager = Arc::new(Manager::new(|| Observation {
            supported: true,
            permission: true,
            focused: Some("app.frontmost".into()),
            displays: displays(),
        }));
        *manager.tiler.lock().unwrap() = Tiler::new(Box::new(FocusDesktop(focus.clone())));
        let mut config = crate::tiling::TilingConfig::default();
        let settings = crate::tiling::TilingConfig::from_namespace(Some(&json!({
            "float": [{"bundleId": "app.mail"}]
        })))
        .unwrap();
        let read_settings = || Ok(settings.clone());
        let disabled = response(&mut request(manager.clone(), 1, "status"));
        assert_eq!(disabled["ownership"], "disabled");
        assert_eq!(disabled["focusedWindowAppName"], "Editor");
        response(&mut request(manager.clone(), 1, "enable"));
        manager.tick(true, &mut config, read_settings);

        let mut reader = request(manager.clone(), 1, "subscribe");
        let first = response(&mut reader);
        let selected = |snapshot: &Value, flag: &str| {
            snapshot["desks"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|desk| desk[flag] == true)
                .map(|desk| desk["name"].clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(selected(&first, "active"), [json!("1"), json!("6")]);
        assert_eq!(selected(&first, "focused"), [json!("1")]);
        assert_eq!(first["focusedWindowAppName"], "Editor");
        assert_eq!(first["focusedWindowBundleId"], "app.editor");
        assert_eq!(first["focusedApp"], "app.frontmost");

        focus.store(2, Ordering::Relaxed);
        manager.tick(true, &mut config, read_settings);
        let floating = response(&mut reader);
        assert_eq!(selected(&floating, "active"), [json!("1"), json!("6")]);
        assert_eq!(selected(&floating, "focused"), [json!("6")]);
        assert_eq!(floating["focusedWindowAppName"], "Mail");
        assert_eq!(floating["focusedWindowBundleId"], "app.mail");
        assert_eq!(floating["tiledWindows"], 1);

        focus.store(3, Ordering::Relaxed);
        manager.tick(true, &mut config, read_settings);
        let unmanaged = response(&mut reader);
        assert_eq!(selected(&unmanaged, "focused"), [json!("6")]);
        assert_eq!(unmanaged["focusedWindowAppName"], "Unmanaged App");
        assert_eq!(unmanaged.get("focusedWindowBundleId"), Some(&Value::Null));
        assert_eq!(unmanaged["focusedApp"], "app.frontmost");

        focus.store(0, Ordering::Relaxed);
        manager.tick(true, &mut config, read_settings);
        let no_window = response(&mut reader);
        assert_eq!(no_window["desks"][5]["lastFocusedWindow"], 2);
        assert_eq!(no_window.get("focusedWindowAppName"), Some(&Value::Null));
        assert_eq!(no_window.get("focusedWindowBundleId"), Some(&Value::Null));
        assert_eq!(no_window["focusedApp"], "app.frontmost");

        focus.store(1, Ordering::Relaxed);
        manager.tick(true, &mut config, read_settings);
        let editor = response(&mut reader);
        assert_eq!(editor["focusedWindowAppName"], "Editor");
        assert_eq!(selected(&editor, "focused"), [json!("1")]);

        let empty = response(&mut target_request(
            manager.clone(),
            1,
            "desk-switch",
            Some("7"),
        ));
        assert_eq!(selected(&empty, "focused"), [json!("7")]);
        assert_eq!(focus.load(Ordering::Relaxed), 1);
        assert_eq!(empty["desks"][6]["lastFocusedWindow"], Value::Null);
        assert_eq!(empty.get("focusedWindowAppName"), Some(&Value::Null));
        assert_eq!(empty.get("focusedWindowBundleId"), Some(&Value::Null));
        assert_eq!(empty["focusedApp"], "app.frontmost");
        assert_eq!(response(&mut reader), empty);

        manager.tick(true, &mut config, read_settings);
        drop(reader);
        assert_eq!(response(&mut request(manager.clone(), 1, "status")), empty);
        assert_eq!(response(&mut request(manager, 1, "subscribe")), empty);
    }

    #[test]
    fn a_config_only_display_override_refreshes_the_subscriber() {
        let builtin_override = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let use_builtin = builtin_override.clone();
        let manager = Arc::new(Manager::with_config(
            || Observation {
                supported: true,
                permission: true,
                focused: None,
                displays: displays(),
            },
            move || {
                let config = super::super::desks::Config::legacy();
                Ok(if use_builtin.load(Ordering::Relaxed) {
                    config.with_displays(Some(&json!({"2": "built-in"})))
                } else {
                    config
                })
            },
            Box::new(super::super::TestDesktop),
        ));
        let mut reader = request(manager.clone(), 1, "subscribe");
        let initial = response(&mut reader);
        assert_eq!(initial["desks"][1]["displayId"], "a");
        builtin_override.store(true, Ordering::Relaxed);
        manager.tick(true, &mut Default::default(), || Ok(Default::default()));
        let updated = response(&mut reader);
        assert_eq!(updated["desks"][1]["displayId"], "b");
        assert_eq!(updated["displays"], initial["displays"]);
        assert_eq!(
            updated["focusedWindowAppName"],
            initial["focusedWindowAppName"]
        );
        assert_eq!(
            updated["revision"],
            initial["revision"].as_u64().unwrap() + 1
        );
    }

    #[test]
    fn a_cli_switch_reads_settings_once_and_reports_the_app_focused_after_it() {
        use crate::tiling::{Desktop, Move, Observed, Rect, Tiler, WindowId};
        struct TwoApps(Arc<AtomicUsize>);
        impl Desktop for TwoApps {
            fn windows(&mut self) -> Result<Vec<Observed>, String> {
                Ok((1..=2)
                    .map(|id| Observed {
                        app_ids: Vec::new(),
                        id,
                        app_name: format!("App {id}").into(),
                        traits: Default::default(),
                        bundle_id: Some(format!("app.{id}").into()),
                        frame: Rect {
                            x: 20,
                            y: 20,
                            width: 100,
                            height: 50,
                        },
                    })
                    .collect())
            }
            fn apply(&mut self, _: &[Move]) {}
            fn focused(&self) -> Result<WindowId, String> {
                Ok(self.0.load(Ordering::SeqCst) as WindowId)
            }
            fn focus(&self, id: WindowId) -> Result<(), String> {
                self.0.store(id as usize, Ordering::SeqCst);
                Ok(())
            }
        }
        let focused = Arc::new(AtomicUsize::new(1));
        let reads = Arc::new(AtomicUsize::new(0));
        let observed_focus = focused.clone();
        let counted = reads.clone();
        let manager = Arc::new(Manager::with_config(
            move || Observation {
                supported: true,
                permission: true,
                focused: Some(format!("app.{}", observed_focus.load(Ordering::SeqCst))),
                displays: displays(),
            },
            move || {
                counted.fetch_add(1, Ordering::SeqCst);
                Ok(super::super::desks::Config::legacy())
            },
            Box::new(TwoApps(focused.clone())),
        ));
        *manager.tiler.lock().unwrap() = Tiler::new(Box::new(TwoApps(focused.clone())));
        let command =
            |name, target| response(&mut target_request(manager.clone(), 1, name, target));
        command("enable", None);
        command("desk-send", Some("2"));
        assert_eq!(focused.load(Ordering::SeqCst), 2);
        reads.store(0, Ordering::SeqCst);
        let switched = command("desk-switch", Some("2"));
        assert!(switched.get("error").is_none());
        assert_eq!(focused.load(Ordering::SeqCst), 1);
        assert_eq!(switched["focusedApp"], "app.1");
        assert_eq!(reads.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn ten_cli_switches_focus_distinct_same_app_windows_with_zero_recipe_starts() {
        use crate::tiling::{Desktop, Move, Observed, Rect, Tiler, WindowId};
        struct SameApp(Arc<AtomicUsize>);
        impl Desktop for SameApp {
            fn windows(&mut self) -> Result<Vec<Observed>, String> {
                Ok((1..=3)
                    .map(|id| Observed {
                        app_ids: Vec::new(),
                        id,
                        app_name: "Editor".into(),
                        traits: Default::default(),
                        bundle_id: Some("app.editor".into()),
                        frame: Rect {
                            x: if id == 3 { 820 } else { 20 },
                            y: 20,
                            width: 100,
                            height: 50,
                        },
                    })
                    .collect())
            }
            fn apply(&mut self, moves: &[Move]) {
                assert!(moves.is_empty());
            }
            fn focused(&self) -> Result<WindowId, String> {
                Ok(self.0.load(Ordering::SeqCst) as WindowId)
            }
            fn focus(&self, id: WindowId) -> Result<(), String> {
                self.0.store(id as usize, Ordering::SeqCst);
                Ok(())
            }
        }
        let focused = Arc::new(AtomicUsize::new(1));
        let manager = Arc::new(Manager::new(|| Observation {
            supported: true,
            permission: true,
            focused: Some("app.editor".into()),
            displays: displays(),
        }));
        *manager.tiler.lock().unwrap() = Tiler::new(Box::new(SameApp(focused.clone())));
        let command =
            |name, target| response(&mut target_request(manager.clone(), 1, name, target));
        assert_eq!(command("desk-next", None)["error"], "disabled");
        command("enable", None);
        let sent = command("desk-send-and-follow", Some("2"));
        assert_eq!(sent["desks"][1]["lastFocusedWindow"], 1);
        for i in 0..10 {
            let (desk, id) = if i % 2 == 0 { ("1", 2) } else { ("2", 1) };
            let snap = command("desk-switch", Some(desk));
            assert!(snap.get("error").is_none());
            assert_eq!(focused.load(Ordering::SeqCst), id);
            assert_eq!(snap["desks"][5]["active"], true);
            assert_eq!(snap["desks"][5]["displayId"], "b");
        }
        assert_eq!(manager.state.lock().unwrap().recipe_starts, 0);
    }

    #[test]
    fn bench_cli_commands_run_without_locking_state_or_needing_tiler_support() {
        let calls = Arc::new(std::sync::Mutex::new(Vec::new()));
        let recorded = calls.clone();
        let mgr_ref: Arc<std::sync::OnceLock<std::sync::Weak<Manager>>> =
            Arc::new(std::sync::OnceLock::new());
        let weak = mgr_ref.clone();
        let manager = Arc::new(
            Manager::new(|| Observation {
                supported: false,
                permission: false,
                focused: None,
                displays: json!([]),
            })
            .with_bench(move |command, target| {
                if let Some(m) = weak.get().and_then(|w| w.upgrade()) {
                    m.recipe(true);
                    m.recipe(false);
                }
                recorded
                    .lock()
                    .unwrap()
                    .push((command.to_string(), target.map(str::to_string)));
                if command == "bench-switch" && target.is_none() {
                    return Err("Name the Bench to switch to.".into());
                }
                if target == Some("Missing") {
                    return Err("No Bench named Missing exists.".into());
                }
                Ok(())
            }),
        );
        let _ = mgr_ref.set(Arc::downgrade(&manager));

        let switched = response(&mut target_request(
            manager.clone(),
            1,
            "bench-switch",
            Some("Work"),
        ));
        assert_eq!(switched["ownership"], "unsupported");
        assert!(switched.get("error").is_none());
        assert!(
            response(&mut target_request(manager.clone(), 1, "bench-back", None))
                .get("error")
                .is_none()
        );
        assert!(
            response(&mut target_request(
                manager.clone(),
                1,
                "bench-reapply",
                None
            ))
            .get("error")
            .is_none()
        );
        assert_eq!(
            response(&mut target_request(
                manager.clone(),
                1,
                "bench-switch",
                Some("Missing")
            ))["error"],
            "No Bench named Missing exists."
        );
        assert_eq!(
            response(&mut target_request(
                manager.clone(),
                1,
                "bench-switch",
                None
            ))["error"],
            "Name the Bench to switch to."
        );

        assert_eq!(
            *calls.lock().unwrap(),
            [
                ("bench-switch".into(), Some("Work".into())),
                ("bench-back".into(), None),
                ("bench-reapply".into(), None),
                ("bench-switch".into(), Some("Missing".into())),
                ("bench-switch".into(), None),
            ]
        );
    }

    #[test]
    fn desk_step_requests_respect_no_wrap_and_reject_unsupported_arguments() {
        use crate::tiling::{Desktop, Move, Observed, Tiler};
        struct EmptyDesktop;
        impl Desktop for EmptyDesktop {
            fn windows(&mut self) -> Result<Vec<Observed>, String> {
                Ok(Vec::new())
            }
            fn apply(&mut self, _moves: &[Move]) {}
        }
        let manager = Arc::new(Manager::new(|| Observation {
            supported: true,
            permission: true,
            focused: None,
            displays: displays(),
        }));
        *manager.tiler.lock().unwrap() = Tiler::new(Box::new(EmptyDesktop));
        let focused_desk = |snap: &Value| {
            snap["desks"]
                .as_array()
                .unwrap()
                .iter()
                .find(|desk| desk["focused"] == true)
                .map(|desk| desk["name"].as_str().unwrap().to_owned())
        };
        response(&mut request(manager.clone(), 1, "enable"));
        assert_eq!(
            focused_desk(&response(&mut request(manager.clone(), 1, "status"))).as_deref(),
            Some("1")
        );

        for verb in ["workspace-previous", "desk-previous"] {
            let at_start = response(&mut desk_request(manager.clone(), 1, verb, None, true));
            assert!(at_start.get("error").is_none(), "{verb}");
            assert_eq!(focused_desk(&at_start).as_deref(), Some("1"), "{verb}");
        }

        let stepped = response(&mut desk_request(
            manager.clone(),
            1,
            "workspace-next",
            None,
            true,
        ));
        assert!(stepped.get("error").is_none());
        assert_eq!(focused_desk(&stepped).as_deref(), Some("2"));

        response(&mut target_request(
            manager.clone(),
            1,
            "workspace-switch",
            Some("7"),
        ));
        for verb in ["workspace-next", "desk-next"] {
            let stopped = response(&mut desk_request(manager.clone(), 1, verb, None, true));
            assert!(stopped.get("error").is_none(), "{verb}");
            assert_eq!(focused_desk(&stopped).as_deref(), Some("7"), "{verb}");
        }
        let wrapped = response(&mut request(manager.clone(), 1, "workspace-next"));
        assert!(wrapped.get("error").is_none());
        assert_eq!(focused_desk(&wrapped).as_deref(), Some("1"));
        let wrapped_back = response(&mut request(manager.clone(), 1, "desk-previous"));
        assert!(wrapped_back.get("error").is_none());
        assert_eq!(focused_desk(&wrapped_back).as_deref(), Some("7"));

        for verb in ["workspace-back", "desk-back", "status"] {
            assert_eq!(
                response(&mut desk_request(manager.clone(), 1, verb, None, true))["error"],
                "invalidRequest",
                "{verb}"
            );
        }
        for verb in ["workspace-next", "desk-next"] {
            assert_eq!(
                response(&mut target_request(manager.clone(), 1, verb, Some("2")))["error"],
                "invalidRequest",
                "{verb}"
            );
        }
        for bad in ["workspace-next --no-wrap", "desk-next --wrap"] {
            assert_eq!(
                response(&mut request(manager.clone(), 1, bad))["error"],
                "unknownCommand",
                "{bad}"
            );
        }
    }

    #[test]
    fn windows_are_managed_without_the_command_unless_another_copy_has_it() {
        for (error, manages) in [
            (
                io::Error::other("Unrelated file at Nimble socket path"),
                true,
            ),
            (in_use(), false),
        ] {
            let manager = manager();
            let reason = error.to_string();
            let mut started = false;
            let listening = Listening::new();
            let hosted = host_on(Err(error), &listening, manager.clone(), || started = true);
            assert_eq!((hosted, started), (manages, manages));
            assert_eq!(
                manager.state.lock().unwrap().snapshot()["commandError"],
                reason
            );
            assert!(listening.wait(Duration::ZERO).is_err());
        }
    }
}
