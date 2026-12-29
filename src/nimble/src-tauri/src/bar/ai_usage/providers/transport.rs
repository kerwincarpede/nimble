use std::ffi::{OsStr, OsString};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, sync_channel};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::Error;
use super::process_tree::ProcessTree;

pub(in crate::bar) const MAX_RESPONSE: u64 = 1024 * 1024;
const HTTP_TIMEOUT: Duration = Duration::from_secs(10);

type ClaudeKeychain = fn(&Machine) -> Result<Value, Error>;

type Fetch = fn(&str, &str, &[(&str, &str)]) -> Result<Value, Error>;

pub(in crate::bar) struct Machine {
    pub home: Option<PathBuf>,
    pub path: OsString,
    pub fetch: Fetch,
    pub claude_keychain: ClaudeKeychain,
    pub longest_wait: Duration,
    /// A Nimble-managed or chosen Codex profile folder, passed as `CODEX_HOME`.
    pub codex_home: Option<PathBuf>,
}

impl Machine {
    pub(in crate::bar) fn current() -> Self {
        let home = crate::runtime::config::home_folder();
        Self {
            path: tool_path(
                std::env::var_os("PATH").as_deref(),
                home.as_deref().map(|home| home.as_os_str()),
            ),
            home,
            fetch: get,
            claude_keychain: super::claude::system_login,
            longest_wait: Duration::MAX,
            codex_home: None,
        }
    }

    pub(in crate::bar) fn command(&self, program: &str) -> Result<Command, Error> {
        #[cfg(windows)]
        let program = find_program(&self.path, program).ok_or(Error::Missing)?;
        #[cfg(target_os = "macos")]
        let mut command = crate::runtime::executor::command_without_fork(
            program,
            &self.path,
            Some(&work_folder()),
        )
        .map_err(|_| Error::Missing)?;
        #[cfg(not(target_os = "macos"))]
        let mut command = Command::new(program);
        command.env("PATH", &self.path).current_dir(work_folder());
        #[cfg(windows)]
        command.env("NoDefaultCurrentDirectoryInExePath", "1");
        Ok(command)
    }

    pub(super) fn wait(&self, usual: Duration) -> Duration {
        usual.min(self.longest_wait)
    }
}

fn work_folder() -> PathBuf {
    if cfg!(target_os = "macos") {
        "/private/tmp".into()
    } else {
        std::env::temp_dir()
    }
}

#[cfg(any(windows, test))]
fn find_program(path: &OsStr, name: &str) -> Option<PathBuf> {
    std::env::split_paths(path)
        .flat_map(|folder| ["exe", "cmd"].map(|kind| folder.join(format!("{name}.{kind}"))))
        .find(|file| std::fs::symlink_metadata(file).is_ok_and(|found| !found.is_dir()))
}

#[cfg(unix)]
const NPM_FOLDERS: [&str; 5] = [
    ".npm-global/bin",
    ".volta/bin",
    ".bun/bin",
    ".local/share/pnpm",
    "Library/pnpm",
];

fn tool_path(inherited: Option<&OsStr>, home: Option<&OsStr>) -> OsString {
    #[cfg(unix)]
    let search = crate::runtime::executor::command_search_path(inherited, home);
    #[cfg(windows)]
    let search = {
        let _ = home;
        inherited.unwrap_or_default().to_owned()
    };
    #[cfg(unix)]
    let search = {
        let extra = home
            .into_iter()
            .flat_map(|home| NPM_FOLDERS.map(|folder| PathBuf::from(home).join(folder)));
        std::env::join_paths(std::env::split_paths(&search).chain(extra)).unwrap_or(search)
    };
    std::env::join_paths(std::env::split_paths(&search).filter(|path| path.is_absolute()))
        .expect("joining a subset of PATH entries")
}

pub(super) fn http_status(code: u16) -> Error {
    match code {
        401 | 403 => Error::SignIn,
        429 => Error::RateLimited,
        _ => Error::Http(code),
    }
}

pub(in crate::bar) fn connection_error(error: reqwest::Error) -> Error {
    if error.is_timeout() {
        Error::TimedOut
    } else {
        Error::Unavailable
    }
}

pub(super) fn get(url: &str, token: &str, headers: &[(&str, &str)]) -> Result<Value, Error> {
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
        let mut request = client.get(url).bearer_auth(token);
        for &(name, value) in headers {
            request = request.header(name, value);
        }
        let mut response = request.send().await.map_err(connection_error)?;
        if !response.status().is_success() {
            return Err(http_status(response.status().as_u16()));
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(connection_error)? {
            if bytes.len() + chunk.len() > MAX_RESPONSE as usize {
                return Err(Error::InvalidResponse);
            }
            bytes.extend_from_slice(&chunk);
        }
        serde_json::from_slice(&bytes).map_err(|_| Error::InvalidResponse)
    })
}

pub(super) struct Process {
    child: Child,
    tree: ProcessTree,
    finished: bool,
}

impl Process {
    fn start(command: &mut Command, stdin: Stdio, stderr: Stdio) -> Result<Self, Error> {
        command.stdin(stdin).stdout(Stdio::piped()).stderr(stderr);
        ProcessTree::spawn(command)
            .map(|(child, tree)| Self {
                child,
                tree,
                finished: false,
            })
            .map_err(|error| {
                if error.kind() == std::io::ErrorKind::NotFound {
                    Error::Missing
                } else {
                    Error::Unavailable
                }
            })
    }

    pub(super) fn rpc(command: &mut Command) -> Result<(Self, Receiver<Vec<u8>>), Error> {
        let mut process = Self::start(command, Stdio::piped(), Stdio::null())?;
        let output = process.child.stdout.take().ok_or(Error::Unavailable)?;
        let (send, receive) = sync_channel(16);
        std::thread::spawn(move || {
            let mut output = BufReader::new(output);
            loop {
                let mut line = Vec::new();
                match (&mut output)
                    .take(MAX_RESPONSE + 1)
                    .read_until(b'\n', &mut line)
                {
                    Ok(n) if n > 0 && n as u64 <= MAX_RESPONSE => {
                        if send.send(line).is_err() {
                            break;
                        }
                    }
                    _ => break,
                }
            }
        });
        Ok((process, receive))
    }

    pub(super) fn send(&mut self, message: &Value) -> Result<(), Error> {
        let input = self.child.stdin.as_mut().ok_or(Error::Unavailable)?;
        let mut line = serde_json::to_vec(message).map_err(|_| Error::Unavailable)?;
        line.push(b'\n');
        input.write_all(&line).map_err(|_| Error::Unavailable)
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        if !self.finished {
            self.tree.kill(&self.child);
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

pub(super) fn receive<T>(output: &Receiver<T>, deadline: Instant) -> Result<T, Error> {
    let remaining = deadline
        .checked_duration_since(Instant::now())
        .ok_or(Error::TimedOut)?;
    output.recv_timeout(remaining).map_err(|error| match error {
        RecvTimeoutError::Timeout => Error::TimedOut,
        RecvTimeoutError::Disconnected => Error::Unavailable,
    })
}

fn capture_pipe(pipe: impl Read + Send + 'static) -> Receiver<Result<Vec<u8>, Error>> {
    let (send, output) = sync_channel(1);
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let result = pipe
            .take(MAX_RESPONSE + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| Error::Unavailable)
            .and_then(|n| {
                if n as u64 > MAX_RESPONSE {
                    Err(Error::InvalidResponse)
                } else {
                    Ok(bytes)
                }
            });
        let _ = send.send(result);
    });
    output
}

fn cli_error(stdout: &[u8], stderr: &[u8]) -> Error {
    for output in [stderr, stdout] {
        let lower = String::from_utf8_lossy(output).to_ascii_lowercase();
        if lower
            .split(|ch: char| !ch.is_ascii_alphanumeric())
            .any(|word| word == "429")
            || lower.contains("resource_exhausted")
            || lower.contains("too many requests")
            || lower.contains("rate limit")
        {
            return Error::RateLimited;
        }
    }
    Error::SignIn
}

pub(in crate::bar) fn capture(command: &mut Command, timeout: Duration) -> Result<Vec<u8>, Error> {
    let deadline = Instant::now() + timeout;
    let mut process = Process::start(command, Stdio::null(), Stdio::piped())?;
    let output = capture_pipe(process.child.stdout.take().ok_or(Error::Unavailable)?);
    let error = capture_pipe(process.child.stderr.take().ok_or(Error::Unavailable)?);
    let bytes = receive(&output, deadline)??;
    let diagnostics = receive(&error, deadline)??;
    loop {
        match process.child.try_wait().map_err(|_| Error::Unavailable)? {
            Some(status) => {
                process.finished = true;
                return if status.success() {
                    Ok(bytes)
                } else {
                    Err(cli_error(&bytes, &diagnostics))
                };
            }
            None if Instant::now() >= deadline => return Err(Error::TimedOut),
            None => std::thread::sleep(Duration::from_millis(10)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    fn command(program: &str) -> Command {
        Machine::current().command(program).unwrap()
    }

    #[test]
    fn windows_tools_are_exe_or_cmd_files_in_path_order() {
        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();
        let path = std::env::join_paths([first.path(), second.path()]).unwrap();
        std::fs::write(first.path().join("codex"), "").unwrap();
        std::fs::write(first.path().join("codex.ps1"), "").unwrap();
        std::fs::create_dir(first.path().join("codex.exe")).unwrap();
        assert_eq!(find_program(&path, "codex"), None);
        let exe = second.path().join("codex.exe");
        std::fs::write(&exe, "").unwrap();
        std::fs::write(second.path().join("codex.cmd"), "").unwrap();
        assert_eq!(find_program(&path, "codex"), Some(exe));
        let cmd = first.path().join("codex.cmd");
        std::fs::write(&cmd, "").unwrap();
        assert_eq!(find_program(&path, "codex"), Some(cmd));
    }

    #[cfg(windows)]
    #[test]
    fn only_absolute_windows_folders_are_searched() {
        let path = tool_path(Some(OsStr::new(r"C:\Tools;.;relative;D:\npm")), None);
        assert_eq!(path, OsStr::new(r"C:\Tools;D:\npm"));
    }

    #[test]
    fn maps_statuses_without_echoing_requests_or_body() {
        assert_eq!(http_status(401), Error::SignIn);
        assert_eq!(http_status(403), Error::SignIn);
        assert_eq!(http_status(429), Error::RateLimited);
        assert_eq!(http_status(307), Error::Http(307));
    }

    #[cfg(unix)]
    #[test]
    fn uses_absolute_search_paths_from_finder_and_the_terminal() {
        let home = Some(OsStr::new("/Users/test"));
        let inherited = Some(OsStr::new("/custom/bin::.:relative/bin:/usr/bin"));
        let path = tool_path(inherited, home);
        let directories: Vec<_> = std::env::split_paths(&path).collect();
        assert!(directories.iter().all(|directory| directory.is_absolute()));
        assert_eq!(directories[0], std::path::Path::new("/custom/bin"));
        assert_eq!(directories[1], std::path::Path::new("/usr/bin"));
        assert!(directories.contains(&"/opt/homebrew/bin".into()));
        assert!(directories.contains(&"/Users/test/.local/bin".into()));
    }

    #[cfg(unix)]
    #[test]
    fn classifies_cli_failures_without_showing_diagnostics() {
        assert_eq!(
            capture(
                command("/bin/sh").args(["-c", "printf 'HTTP 429: too many requests' >&2; exit 1"]),
                Duration::from_secs(2)
            ),
            Err(Error::RateLimited)
        );
        assert_eq!(
            cli_error(br#"{"error":{"status":"RESOURCE_EXHAUSTED"}}"#, b""),
            Error::RateLimited
        );
        assert_eq!(
            cli_error(b"", b"sign-in required (HTTP 403)"),
            Error::SignIn
        );
    }

    #[cfg(unix)]
    #[test]
    fn captures_a_command_and_times_out_if_stdout_never_closes() {
        assert_eq!(
            capture(command("/bin/echo").arg("ready"), Duration::from_secs(2)),
            Ok(b"ready\n".to_vec())
        );
        assert_eq!(
            capture(command("/bin/sleep").arg("10"), Duration::from_millis(100)),
            Err(Error::TimedOut)
        );
    }

    #[cfg(unix)]
    #[test]
    fn searches_the_home_folders_node_package_managers_install_into() {
        let path = tool_path(
            Some(OsStr::new("/usr/bin:/bin:/usr/sbin:/sbin")),
            Some(OsStr::new("/Users/test")),
        );
        let directories: Vec<_> = std::env::split_paths(&path).collect();
        for folder in [
            ".npm-global/bin",
            ".volta/bin",
            ".bun/bin",
            ".local/share/pnpm",
            "Library/pnpm",
        ] {
            let folder = std::path::Path::new("/Users/test").join(folder);
            assert!(directories.contains(&folder), "{}", folder.display());
        }
    }
}
