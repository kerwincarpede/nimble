#![cfg(unix)]

use std::{fs, path::Path, process::Command};

fn cli(binary: &Path, home: &Path, command: &str) -> std::process::Output {
    Command::new(binary)
        .arg(command)
        .env("HOME", home)
        .env("SHELL", "/bin/zsh")
        .env_remove("APPIMAGE")
        .output()
        .unwrap()
}

#[test]
fn installed_command_can_reinstall_and_remove_its_own_link_and_path_line() {
    let home = tempfile::tempdir().unwrap();
    let binary = Path::new(env!("CARGO_BIN_EXE_nimble"));
    let installed = cli(binary, home.path(), "install-cli");
    assert!(installed.status.success(), "{installed:?}");
    let link = home.path().join(".local/bin/nimble");
    assert_eq!(link.canonicalize().unwrap(), binary.canonicalize().unwrap());
    let zshenv = home.path().join(".zshenv");
    let profile = fs::read_to_string(&zshenv).unwrap();
    assert!(profile.contains(r#"export PATH="$HOME/.local/bin:$PATH""#));
    let reinstalled = cli(&link, home.path(), "install-cli");
    assert!(reinstalled.status.success(), "{reinstalled:?}");
    let removed = cli(&link, home.path(), "uninstall-cli");
    assert!(removed.status.success(), "{removed:?}");
    assert!(fs::symlink_metadata(&link).is_err());
    assert!(!fs::read_to_string(&zshenv).unwrap().contains(".local/bin"));
    assert!(binary.is_file());
}

#[test]
fn cli_preserves_an_unrelated_path_entry() {
    let home = tempfile::tempdir().unwrap();
    let binary = Path::new(env!("CARGO_BIN_EXE_nimble"));
    let link = home.path().join(".local/bin/nimble");
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    fs::write(&link, "unrelated command").unwrap();
    for command in ["install-cli", "uninstall-cli"] {
        assert!(!cli(binary, home.path(), command).status.success());
        assert_eq!(fs::read_to_string(&link).unwrap(), "unrelated command");
    }
}

#[test]
fn desk_commands_check_their_desk_name_before_reaching_nimble() {
    let home = tempfile::tempdir().unwrap();
    let binary = Path::new(env!("CARGO_BIN_EXE_nimble"));
    let run = |args: &[&str]| {
        Command::new(binary)
            .args(args)
            .env("HOME", home.path())
            .env_remove("APPIMAGE")
            .output()
            .unwrap()
    };
    for args in [
        &["desk-switch"][..],
        &["desk-send-and-follow"],
        &["desk-next", "2"],
        &["desk-next", "--wrap"],
        &["desk-previous", "--wrap"],
        &["desk-next", "--no-wrap", "2"],
        &["desk-previous", "--no-wrap", "--no-wrap"],
        &["desk-back", "1"],
        &["desk-back", "--no-wrap"],
        &["desk-switch", "1", "--no-wrap"],
        &["workspace-switch"],
        &["workspace-next", "2"],
        &["workspace-next", "--wrap"],
        &["workspace-previous", "--wrap"],
        &["workspace-next", "--no-wrap", "2"],
        &["workspace-previous", "--no-wrap", "--no-wrap"],
        &["workspace-back", "--no-wrap"],
        &["workspace-switch", "1", "--no-wrap"],
    ] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("Invalid arguments"),
            "{args:?}"
        );
    }
    for args in [
        &["desk-switch", "1"][..],
        &["desk-previous"],
        &["desk-next"],
        &["desk-previous", "--no-wrap"],
        &["desk-next", "--no-wrap"],
        &["workspace-switch", "1"],
        &["workspace-previous"],
        &["workspace-next"],
        &["workspace-previous", "--no-wrap"],
        &["workspace-next", "--no-wrap"],
    ] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        assert!(String::from_utf8_lossy(&output.stderr).contains("Open the Nimble app first"));
    }
}

#[test]
fn cli_prints_command_refusals_and_exits_with_status_one() {
    use std::{
        io::{BufRead, BufReader, Write},
        os::unix::{fs::DirBuilderExt, net::UnixListener},
    };

    let home = tempfile::tempdir().unwrap();
    let private = home.path().join(".nimble-ipc");
    fs::DirBuilder::new().mode(0o700).create(&private).unwrap();
    let listener = UnixListener::bind(private.join("v1.sock")).unwrap();
    let host = std::thread::spawn(move || {
        for (command, error) in [
            ("desk-switch", "Unknown Workspace."),
            ("toggle-float", "Editor is excluded."),
        ] {
            let (mut stream, _) = listener.accept().unwrap();
            let mut line = String::new();
            BufReader::new(&stream).read_line(&mut line).unwrap();
            let request: serde_json::Value = serde_json::from_str(&line).unwrap();
            assert_eq!(request["command"], command);
            writeln!(
                stream,
                "{}",
                serde_json::json!({"version": 1, "error": error})
            )
            .unwrap();
        }
    });

    let binary = Path::new(env!("CARGO_BIN_EXE_nimble"));
    for (args, error) in [
        (&["workspace-switch", "Missing"][..], "Unknown Workspace."),
        (&["toggle-float"], "Editor is excluded."),
    ] {
        let output = Command::new(binary)
            .args(args)
            .env("HOME", home.path())
            .env_remove("APPIMAGE")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        assert!(String::from_utf8_lossy(&output.stderr).contains(error));
    }
    host.join().unwrap();
}

#[test]
fn cli_explains_why_nimble_refused_to_turn_management_on() {
    use std::{
        io::{BufRead, BufReader, Write},
        os::unix::{fs::DirBuilderExt, net::UnixListener},
    };

    let home = tempfile::tempdir().unwrap();
    let private = home.path().join(".nimble-ipc");
    fs::DirBuilder::new().mode(0o700).create(&private).unwrap();
    let listener = UnixListener::bind(private.join("v1.sock")).unwrap();
    let replies = [
        serde_json::json!({"version": 1, "access": "accessibility", "error": "permissionRequired"}),
        serde_json::json!({"version": 1, "conflict": "yabai", "error": "conflict"}),
        serde_json::json!({"version": 1, "error": "unsupported"}),
        serde_json::json!({"version": 1, "error": "unknownCommand"}),
    ];
    let host = std::thread::spawn(move || {
        for reply in replies {
            let (mut stream, _) = listener.accept().unwrap();
            let mut line = String::new();
            BufReader::new(&stream).read_line(&mut line).unwrap();
            writeln!(stream, "{reply}").unwrap();
        }
    });

    let binary = Path::new(env!("CARGO_BIN_EXE_nimble"));
    for (command, explanation) in [
        ("enable", "needs Accessibility permission"),
        ("enable", "yabai is running"),
        ("restore", "isn't available"),
        ("pause", "doesn't know this command"),
    ] {
        let output = cli(binary, home.path(), command);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(explanation), "{command}: {stderr}");
    }
    host.join().unwrap();
}

#[test]
fn an_unknown_command_is_refused_instead_of_opening_the_app() {
    let home = tempfile::tempdir().unwrap();
    let binary = Path::new(env!("CARGO_BIN_EXE_nimble"));
    for command in ["statuss", "toggle-floating", "workspace-swich"] {
        let output = Command::new(binary)
            .arg(command)
            .env("HOME", home.path())
            .env_remove("APPIMAGE")
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "{command}: {output:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains(&format!("Unknown command: {command}")),
            "{stderr}"
        );
    }
}

#[test]
fn subscribe_stops_quietly_when_its_reader_closes() {
    use std::{
        io::{BufRead, BufReader, Write},
        os::unix::{fs::DirBuilderExt, net::UnixListener},
        process::Stdio,
    };

    let home = tempfile::tempdir().unwrap();
    let private = home.path().join(".nimble-ipc");
    fs::DirBuilder::new().mode(0o700).create(&private).unwrap();
    let listener = UnixListener::bind(private.join("v1.sock")).unwrap();
    let (closed_tx, closed_rx) = std::sync::mpsc::channel::<()>();
    let host = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line).unwrap();
        writeln!(
            stream,
            "{}",
            serde_json::json!({"version": 1, "revision": 1})
        )
        .unwrap();
        closed_rx.recv().unwrap();
        for revision in 2..50 {
            if writeln!(
                stream,
                "{}",
                serde_json::json!({"version": 1, "revision": revision})
            )
            .is_err()
            {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    });

    let binary = Path::new(env!("CARGO_BIN_EXE_nimble"));
    let mut child = Command::new(binary)
        .arg("subscribe")
        .env("HOME", home.path())
        .env_remove("APPIMAGE")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut first = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut first)
        .unwrap();
    assert!(first.contains("\"revision\":1"), "{first}");
    closed_tx.send(()).unwrap();
    let output = child.wait_with_output().unwrap();
    host.join().unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
}

#[test]
fn help_and_version_print_and_exit_without_opening_the_app() {
    let home = tempfile::tempdir().unwrap();
    let binary = Path::new(env!("CARGO_BIN_EXE_nimble"));
    for (args, expected) in [
        (&["--help"][..], "Usage: nimble <command>"),
        (&["help", "snap"], "Usage: nimble snap <position>"),
        (&["workspace-next", "--help"], "[--no-wrap]"),
        (&["--version"], "Nimble "),
    ] {
        let output = Command::new(binary)
            .args(args)
            .env("HOME", home.path())
            .env_remove("APPIMAGE")
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{args:?}: {output:?}");
        assert!(
            String::from_utf8_lossy(&output.stdout).contains(expected),
            "{args:?}"
        );
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_message_that_cannot_be_written_does_not_end_nimble() {
    let home = tempfile::tempdir().unwrap();
    let run = |stderr: std::process::Stdio| {
        Command::new(env!("CARGO_BIN_EXE_nimble"))
            .arg("no-such-command")
            .env("HOME", home.path())
            .env_remove("APPIMAGE")
            .stderr(stderr)
            .status()
            .unwrap()
    };
    let full = fs::OpenOptions::new()
        .write(true)
        .open("/dev/full")
        .unwrap();
    assert_eq!(run(full.into()), run(std::process::Stdio::null()));
}
