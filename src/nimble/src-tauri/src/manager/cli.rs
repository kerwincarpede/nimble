//! The `nimble` command line: reads the arguments, prints help and the
//! version, and sends every other command to the running app.
//!
//! [`COMMANDS`] lists every command once. Dispatch, `nimble help` and the
//! usage shown with an error all read it.

use std::ffi::OsString;

use crate::tiling::actions::{Action, DeskCommand};

use super::{endpoint, install};

const DOCS: &str = "https://kerwincarpede.github.io/nimble/commands/";
const HELP_FLAGS: [&str; 2] = ["-h", "--help"];

/// How the command line runs a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// Sent to the app as it is, with no arguments.
    App,
    /// Sent to the app with one name, such as a Bench's.
    AppNamed,
    /// A window command, sent as its words joined by spaces.
    Window,
    /// A Workspace command, read by [`DeskCommand`].
    Workspace,
    InstallCli,
    UninstallCli,
    Help,
    Version,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Group {
    Status,
    Benches,
    Management,
    Workspaces,
    Windows,
    Displays,
    Snap,
    Setup,
}

impl Group {
    const ALL: [Self; 8] = [
        Self::Status,
        Self::Benches,
        Self::Management,
        Self::Workspaces,
        Self::Windows,
        Self::Displays,
        Self::Snap,
        Self::Setup,
    ];

    fn title(self) -> &'static str {
        match self {
            Self::Status => "Status",
            Self::Benches => "Benches",
            Self::Management => "Window management",
            Self::Workspaces => "Workspaces",
            Self::Windows => "Windows",
            Self::Displays => "Displays, layouts and columns",
            Self::Snap => "Snap",
            Self::Setup => "Setup",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Command {
    name: &'static str,
    /// What follows the name in its usage, such as `<workspace>`.
    args: &'static str,
    summary: &'static str,
    /// More about the command, shown by `nimble help <command>`.
    detail: &'static str,
    /// Older names that still work, left out of `nimble help`.
    aliases: &'static [&'static str],
    group: Group,
    kind: Kind,
    /// Works, but is left out of `nimble help`: meant for keys.
    hidden: bool,
    /// A shorter stand-in for long `args` in the list of every command.
    short_args: &'static str,
}

const fn command(
    name: &'static str,
    args: &'static str,
    summary: &'static str,
    group: Group,
    kind: Kind,
) -> Command {
    Command {
        name,
        args,
        summary,
        detail: "",
        aliases: &[],
        group,
        kind,
        hidden: false,
        short_args: "",
    }
}

impl Command {
    const fn detail(mut self, detail: &'static str) -> Self {
        self.detail = detail;
        self
    }

    const fn aliases(mut self, aliases: &'static [&'static str]) -> Self {
        self.aliases = aliases;
        self
    }

    const fn hidden(mut self) -> Self {
        self.hidden = true;
        self
    }

    const fn short(mut self, args: &'static str) -> Self {
        self.short_args = args;
        self
    }

    fn usage(&self) -> String {
        format!("nimble {}", self.synopsis(self.args))
    }

    fn synopsis(&self, args: &str) -> String {
        match args {
            "" => self.name.to_owned(),
            args => format!("{} {args}", self.name),
        }
    }

    /// The command and its arguments in the list of every command.
    fn listed(&self) -> String {
        match self.short_args {
            "" => self.synopsis(self.args),
            short => self.synopsis(short),
        }
    }

    fn answers_to(&self, word: &str) -> bool {
        self.name == word || self.aliases.contains(&word)
    }
}

const DIRECTIONS: &str = "<left|right|up|down>";
const TOWARD: &str = "<next|previous|left|right|up|down>";
const NO_WRAP: &str = "Add --no-wrap to stop at the ends instead of going round.";

use Group::*;
use Kind::*;

pub(super) const COMMANDS: &[Command] = &[
    command(
        "status",
        "",
        "Print Nimble's state as one line of JSON.",
        Status,
        App,
    )
    .aliases(&["snapshot"]),
    command(
        "subscribe",
        "",
        "Print the state as JSON, then a line each time it changes.",
        Status,
        App,
    )
    .detail("It prints a line at least every 30 seconds. Stop it with Ctrl+C."),
    command(
        "bench-switch",
        "<bench>",
        "Switch to the Bench with this name.",
        Benches,
        AppNamed,
    ),
    command(
        "bench-back",
        "",
        "Switch to the previous Bench.",
        Benches,
        App,
    ),
    command(
        "bench-reapply",
        "",
        "Arrange the current Bench's windows again.",
        Benches,
        App,
    ),
    command("enable", "", "Turn window management on.", Management, App),
    command(
        "disable",
        "",
        "Turn window management off.",
        Management,
        App,
    ),
    command("pause", "", "Pause window management.", Management, App),
    command("resume", "", "Resume window management.", Management, App),
    command(
        "restore",
        "",
        "Put windows back as they were and turn management off.",
        Management,
        App,
    ),
    command(
        "bring-all-back",
        "",
        "Turn management off and bring every hidden window back.",
        Management,
        App,
    ),
    command(
        "workspace-move-to-display",
        "<next|previous|left|right|up|down|here <workspace>>",
        "Move the focused Workspace to another display, or bring one here.",
        Workspaces,
        Workspace,
    )
    .short("<direction|here <workspace>>")
    .aliases(&["desk-move-to-display"]),
    command(
        "workspace-swap-displays",
        TOWARD,
        "Swap the Workspaces on the focused display and another.",
        Workspaces,
        Workspace,
    )
    .short("<direction>")
    .aliases(&["desk-swap-displays"]),
    command(
        "workspace-switch",
        "[--toggle] <workspace>",
        "Switch to a Workspace by its name or ID.",
        Workspaces,
        Workspace,
    )
    .detail("Add --toggle to go back to the last Workspace when this one already has focus.")
    .aliases(&["desk-switch"]),
    command(
        "workspace-next",
        "[--no-wrap]",
        "Switch to the next Workspace.",
        Workspaces,
        Workspace,
    )
    .detail(NO_WRAP)
    .aliases(&["desk-next"]),
    command(
        "workspace-previous",
        "[--no-wrap]",
        "Switch to the previous Workspace.",
        Workspaces,
        Workspace,
    )
    .detail(NO_WRAP)
    .aliases(&["desk-previous"]),
    command(
        "workspace-back",
        "",
        "Return to the Workspace you were on before.",
        Workspaces,
        Workspace,
    )
    .aliases(&["desk-back"]),
    command(
        "workspace-send",
        "<workspace>",
        "Send the window to a Workspace.",
        Workspaces,
        Workspace,
    )
    .aliases(&["desk-send"]),
    command(
        "workspace-send-and-follow",
        "<workspace>",
        "Send the window to a Workspace and switch there.",
        Workspaces,
        Workspace,
    )
    .aliases(&["desk-send-and-follow"]),
    command(
        "workspace-send-next",
        "[--no-wrap]",
        "Send the window to the next Workspace and follow it.",
        Workspaces,
        Workspace,
    )
    .detail(NO_WRAP)
    .aliases(&["desk-send-next"]),
    command(
        "workspace-send-previous",
        "[--no-wrap]",
        "Send the window to the previous Workspace and follow it.",
        Workspaces,
        Workspace,
    )
    .detail(NO_WRAP)
    .aliases(&["desk-send-previous"]),
    command(
        "workspace-move-all-then-switch",
        "<workspace>",
        "Move this Workspace's windows to another, then switch there.",
        Workspaces,
        Workspace,
    )
    .aliases(&["desk-move-all-then-switch"]),
    command(
        "focus",
        DIRECTIONS,
        "Focus the window in that direction.",
        Windows,
        Window,
    ),
    command(
        "move",
        DIRECTIONS,
        "Move the focused window in that direction.",
        Windows,
        Window,
    ),
    command(
        "join",
        DIRECTIONS,
        "Join the window in that direction.",
        Windows,
        Window,
    ),
    command("next", "", "Focus the next window.", Windows, Window),
    command(
        "previous",
        "",
        "Focus the previous window.",
        Windows,
        Window,
    ),
    command(
        "resize",
        "<grow|shrink>",
        "Make the focused window bigger or smaller.",
        Windows,
        Window,
    ),
    command(
        "balance",
        "",
        "Even out the sizes of the windows.",
        Windows,
        Window,
    ),
    command("flatten", "", "Flatten the layout.", Windows, Window),
    command(
        "rotate-split",
        "",
        "Turn the focused window's split between side by side and top and bottom.",
        Windows,
        Window,
    ),
    command(
        "make-main",
        "",
        "Swap the focused window with the first main window, or a main window with the top of the stack.",
        Windows,
        Window,
    ),
    command(
        "more-in-main",
        "",
        "Put one more window in the main area.",
        Windows,
        Window,
    ),
    command(
        "fewer-in-main",
        "",
        "Put one fewer window in the main area.",
        Windows,
        Window,
    ),
    command(
        "toggle-layout",
        "",
        "Switch between Tiles and Accordion.",
        Windows,
        Window,
    ),
    command(
        "cycle-layout",
        "",
        "Use the Workspace's next layout.",
        Windows,
        Window,
    ),
    command(
        "choose-layout",
        "",
        "Choose the Workspace's layout from a menu.",
        Windows,
        Window,
    ),
    command(
        "toggle-float",
        "",
        "Float or tile the focused window.",
        Windows,
        Window,
    ),
    command(
        "toggle-fullscreen",
        "",
        "Fill the display with the window, or put it back.",
        Windows,
        Window,
    ),
    command(
        "close-window",
        "",
        "Close the focused window.",
        Windows,
        Window,
    ),
    command(
        "close-others",
        "",
        "Close the other windows on the Workspace.",
        Windows,
        Window,
    ),
    command(
        "undo",
        "[steps]",
        "Undo layout change: step the Workspace back through its last 50 layout changes.",
        Windows,
        Window,
    )
    .detail("Add a number from 1 to 50 to undo that many steps at once: nimble undo 3."),
    command(
        "redo",
        "[steps]",
        "Redo layout change: step forward again after an undo.",
        Windows,
        Window,
    )
    .detail("Add a number from 1 to 50 to redo that many steps at once: nimble redo 3."),
    command(
        "bar-panel",
        "<ai|cpu|memory|network|bluetooth|teams|github|battery|volume|clock|overview>",
        "Open a Workspace bar panel.",
        Windows,
        Window,
    ),
    command("bar-focus", "", "Focus the Workspace bar.", Windows, Window),
    command(
        "toggle-display-awake",
        "",
        "Keep the display awake, or let it sleep again.",
        Windows,
        Window,
    )
    .detail("It works while window management is off."),
    command(
        "toggle-nimble",
        "",
        "Show or hide the Nimble window.",
        Windows,
        Window,
    )
    .detail("It works while window management is off."),
    command(
        "toggle-pointer-focus",
        "[on|off]",
        "Turn focus following the pointer on or off, and save the change.",
        Windows,
        Window,
    )
    .detail("Without on or off, it switches it. On Wayland, your desktop decides."),
    command(
        "show-keys",
        "",
        "Show every key Nimble uses.",
        Windows,
        Window,
    )
    .detail("It works while window management is off."),
    command(
        "rule-from-window",
        "",
        "Open Add rule for the focused window, and list what placed it.",
        Windows,
        Window,
    ),
    command(
        "reload",
        "",
        "Read the configuration again.",
        Windows,
        Window,
    )
    .hidden(),
    command("service", "", "Start a service key.", Windows, Window).hidden(),
    command(
        "focus-display",
        TOWARD,
        "Focus another display.",
        Displays,
        Window,
    )
    .short("<direction>"),
    command(
        "send-to-display",
        TOWARD,
        "Send the window to another display and follow it.",
        Displays,
        Window,
    )
    .short("<direction>"),
    command(
        "layout",
        "<tiles|split|main-and-stack|accordion|scrolling|zones|float>",
        "Use a layout on this Workspace.",
        Displays,
        Window,
    )
    .short("<layout>"),
    command(
        "column",
        "<take-in|take-out|cycle-width|maximise|centre>",
        "Change the column in the Scrolling layout.",
        Displays,
        Window,
    )
    .short("<action>"),
    command(
        "snap",
        "<position>",
        "Place the focused window on part of the display.",
        Snap,
        Window,
    )
    .detail("It works while window management is off, and on floating windows while it's on."),
    command(
        "install-cli",
        "",
        "Put the nimble command on your PATH.",
        Setup,
        InstallCli,
    ),
    command(
        "uninstall-cli",
        "",
        "Take the nimble command off your PATH.",
        Setup,
        UninstallCli,
    ),
    command(
        "quit",
        "",
        "Bring your windows back and quit Nimble.",
        Setup,
        App,
    ),
    command(
        "help",
        "[command]",
        "Show every command, or how to use one.",
        Setup,
        Help,
    )
    .aliases(&["-h", "--help"]),
    command("version", "", "Print Nimble's version.", Setup, Version).aliases(&[
        "-v",
        "-V",
        "--version",
    ]),
];

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Request {
    Help(Option<&'static Command>),
    Version,
    /// A command the app runs, with its name or Bench, its `--no-wrap` and its `--toggle`.
    App {
        command: String,
        target: Option<String>,
        no_wrap: bool,
        toggle: bool,
    },
    InstallCli(bool),
    Unknown(String),
    Usage(&'static Command),
}

fn find(word: &str) -> Option<&'static Command> {
    COMMANDS.iter().find(|command| command.answers_to(word))
}

/// Whether a word that names no command looks like one. Launch flags, paths
/// and links still open the app.
fn looks_like_command(word: &str) -> bool {
    word.starts_with(|c: char| c.is_ascii_alphabetic())
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

/// Reads the arguments after `nimble`. `None` means they are for the app,
/// which opens: no arguments, a launch flag, a path or a link.
pub(super) fn parse(args: &[Option<&str>]) -> Option<Request> {
    let word = (*args.first()?)?;
    let Some(command) = find(word) else {
        return looks_like_command(word).then(|| Request::Unknown(word.to_owned()));
    };
    let Some(rest) = args[1..].iter().copied().collect::<Option<Vec<&str>>>() else {
        return Some(Request::Usage(command));
    };
    if command.kind != Help && matches!(rest.as_slice(), [flag] if HELP_FLAGS.contains(flag)) {
        return Some(Request::Help(Some(command)));
    }
    let app = |command: &str, target: Option<&str>, no_wrap| Request::App {
        command: command.to_owned(),
        target: target.map(str::to_owned),
        no_wrap,
        toggle: false,
    };
    let request = match (command.kind, rest.as_slice()) {
        (App, []) => app(word, None, false),
        (AppNamed, [name]) => app(word, Some(name), false),
        (Window, _) => {
            let text = [word]
                .iter()
                .chain(&rest)
                .copied()
                .collect::<Vec<_>>()
                .join(" ");
            return Some(match Action::parse(&text) {
                Some(_) => app(&text, None, false),
                None => Request::Usage(command),
            });
        }
        (Workspace, _) => {
            return Some(match DeskCommand::from_args(word, &rest) {
                Some(desk) => Request::App {
                    command: desk.command.code().to_owned(),
                    target: desk.desk,
                    no_wrap: desk.no_wrap,
                    toggle: desk.toggle,
                },
                None => Request::Usage(command),
            });
        }
        (InstallCli, []) => Request::InstallCli(true),
        (UninstallCli, []) => Request::InstallCli(false),
        (Help, []) => Request::Help(None),
        (Help, [name]) => match find(name) {
            Some(command) => Request::Help(Some(command)),
            None => Request::Unknown((*name).to_owned()),
        },
        (Version, []) => Request::Version,
        _ => Request::Usage(command),
    };
    Some(request)
}

fn version() -> String {
    crate::app_version(crate::context().package_info())
}

/// Every command `nimble help` lists, by group.
pub(super) fn help() -> String {
    /// A longer command puts its summary on the next line.
    const WIDTH: usize = 30;
    let shown: Vec<&Command> = COMMANDS.iter().filter(|command| !command.hidden).collect();
    let mut text = format!(
        "Nimble {}\nControl Nimble from a terminal or a script while the app runs.\n\nUsage: nimble <command> [arguments]\n",
        version()
    );
    for group in Group::ALL {
        text.push_str(&format!("\n{}:\n", group.title()));
        for command in shown.iter().filter(|command| command.group == group) {
            let listed = command.listed();
            if listed.len() > WIDTH {
                text.push_str(&format!(
                    "  {listed}\n  {:WIDTH$}  {}\n",
                    "", command.summary
                ));
            } else {
                text.push_str(&format!("  {listed:WIDTH$}  {}\n", command.summary));
            }
        }
    }
    text.push_str(&format!(
        "\nRun `nimble help <command>` for more about one command.\nExit codes: 0 when it works, 1 when Nimble refuses it or isn't running,\n2 for a mistyped command.\nMore: {DOCS}\n"
    ));
    text
}

/// How to use one command, for `nimble help <command>`.
pub(super) fn command_help(command: &Command) -> String {
    let mut text = format!("Usage: {}\n\n{}\n", command.usage(), command.summary);
    if command.name == "snap" {
        let names: Vec<_> = crate::tiling::snap::NAMES
            .iter()
            .map(|(name, _)| *name)
            .collect();
        text.push_str(&format!("\nPositions: {}.\n", names.join(", ")));
    }
    if !command.detail.is_empty() {
        text.push_str(&format!("{}\n", command.detail));
    }
    let names: Vec<_> = command
        .aliases
        .iter()
        .filter(|alias| looks_like_command(alias))
        .collect();
    if !names.is_empty() {
        let names: Vec<_> = names.iter().map(|name| name.to_string()).collect();
        text.push_str(&format!("Also works as: {}.\n", names.join(", ")));
    }
    text
}

/// The visible command nearest to a mistyped word, if any is near enough.
fn suggestion(word: &str) -> Option<&'static str> {
    fn distance(a: &str, b: &str) -> usize {
        let b: Vec<char> = b.chars().collect();
        let mut row: Vec<usize> = (0..=b.len()).collect();
        for (i, ca) in a.chars().enumerate() {
            let mut previous = row[0];
            row[0] = i + 1;
            for (j, cb) in b.iter().enumerate() {
                let current = row[j + 1];
                row[j + 1] = (previous + usize::from(ca != *cb))
                    .min(row[j] + 1)
                    .min(row[j + 1] + 1);
                previous = current;
            }
        }
        row[b.len()]
    }
    COMMANDS
        .iter()
        .filter(|command| !command.hidden)
        .map(|command| (distance(word, command.name), command.name))
        .filter(|(distance, _)| *distance <= (word.len() / 3).max(2))
        .min()
        .map(|(_, name)| name)
}

fn run(request: Request) -> i32 {
    let result = match request {
        Request::Help(None) => {
            print!("{}", help());
            return 0;
        }
        Request::Help(Some(command)) => {
            print!("{}", command_help(command));
            return 0;
        }
        Request::Version => {
            println!("Nimble {}", version());
            return 0;
        }
        Request::Unknown(word) => {
            let hint = suggestion(&word.to_ascii_lowercase().replace('_', "-"))
                .map(|name| format!(" Did you mean `nimble {name}`?"))
                .unwrap_or_default();
            eprintln!("Unknown command: {word}.{hint}\nRun `nimble help` to see every command.");
            return 2;
        }
        Request::Usage(command) => {
            eprintln!(
                "Invalid arguments for nimble {}.\nUsage: {}\nRun `nimble help {}` for more.",
                command.name,
                command.usage(),
                command.name
            );
            return 2;
        }
        Request::InstallCli(install) => install::change(install),
        Request::App {
            command,
            target,
            no_wrap,
            toggle,
        } => endpoint::client(&command, target.as_deref(), no_wrap, toggle),
    };
    match result {
        Ok(()) => 0,
        Err(message) => {
            eprintln!("{message}");
            1
        }
    }
}

#[cfg(windows)]
const REMOVED_ARG: &str = "--nimble-removed";

/// Runs a command given on the command line, and returns its exit code, or
/// `None` when the arguments are for the app.
pub fn dispatch() -> Option<i32> {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let words: Vec<Option<&str>> = args.iter().map(|arg| arg.to_str()).collect();
    #[cfg(windows)]
    if words == [Some(REMOVED_ARG)] {
        install::clean_up();
        return Some(0);
    }
    let request = parse(&words);
    #[cfg(target_os = "macos")]
    if request.is_none() && super::hand_over::to_launch_services(&args) {
        return Some(0);
    }
    let request = request?;
    #[cfg(windows)]
    super::console::attach();
    Some(run(request))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(args: &[&str]) -> Option<Request> {
        let words: Vec<Option<&str>> = args.iter().map(|arg| Some(*arg)).collect();
        parse(&words)
    }

    fn sent(args: &[&str]) -> String {
        match read(args) {
            Some(Request::App { command, .. }) => command,
            other => panic!("{args:?} read as {other:?}"),
        }
    }

    #[test]
    fn undo_and_redo_take_a_count_of_steps_from_1_to_50() {
        assert_eq!(sent(&["undo"]), "undo");
        assert_eq!(sent(&["undo", "3"]), "undo 3");
        assert_eq!(sent(&["redo", "50"]), "redo 50");
        assert_eq!(Action::parse("undo"), Some(Action::Undo(1)));
        assert_eq!(Action::parse("undo 3"), Some(Action::Undo(3)));
        assert_eq!(Action::parse("redo 50"), Some(Action::Redo(50)));
        let undo = find("undo").unwrap();
        for wrong in ["0", "51", "-1", "two"] {
            assert_eq!(
                read(&["undo", wrong]),
                Some(Request::Usage(undo)),
                "{wrong}"
            );
        }
        assert!(command_help(undo).contains("Usage: nimble undo [steps]"));
    }

    #[test]
    fn launch_arguments_open_the_app() {
        for args in [
            &[][..],
            &["--leader"],
            &["/tmp/file"],
            &["nimble://open"],
            &["-psn_0_1"],
        ] {
            assert_eq!(read(args), None, "{args:?}");
        }
        assert_eq!(parse(&[None]), None);
    }

    #[test]
    fn help_and_version_never_open_the_app() {
        for flag in ["help", "-h", "--help"] {
            assert_eq!(read(&[flag]), Some(Request::Help(None)));
        }
        for flag in ["version", "-v", "-V", "--version"] {
            assert_eq!(read(&[flag]), Some(Request::Version));
        }
        let switch = find("workspace-switch");
        for args in [
            &["help", "workspace-switch"][..],
            &["--help", "desk-switch"],
            &["workspace-switch", "--help"],
            &["desk-switch", "-h"],
        ] {
            assert_eq!(read(args), Some(Request::Help(switch)), "{args:?}");
        }
        assert_eq!(
            read(&["help", "statuss"]),
            Some(Request::Unknown("statuss".into()))
        );
        assert!(matches!(read(&["version", "now"]), Some(Request::Usage(_))));
    }

    #[test]
    fn commands_are_sent_as_the_app_expects() {
        assert_eq!(sent(&["status"]), "status");
        assert_eq!(sent(&["snapshot"]), "snapshot");
        assert_eq!(sent(&["focus", "left"]), "focus left");
        assert_eq!(sent(&["snap", "top-left"]), "snap top-left");
        assert_eq!(sent(&["workspace-next"]), "desk-next");
        assert_eq!(
            read(&["bench-switch", "Writing"]),
            Some(Request::App {
                command: "bench-switch".into(),
                target: Some("Writing".into()),
                no_wrap: false,
                toggle: false
            })
        );
        assert_eq!(
            read(&["workspace-send-previous", "--no-wrap"]),
            Some(Request::App {
                command: "desk-send-previous".into(),
                target: None,
                no_wrap: true,
                toggle: false
            })
        );
        assert_eq!(
            read(&["workspace-switch", "--toggle", "Code"]),
            Some(Request::App {
                command: "desk-switch".into(),
                target: Some("Code".into()),
                no_wrap: false,
                toggle: true
            })
        );
        assert_eq!(read(&["install-cli"]), Some(Request::InstallCli(true)));
        assert_eq!(read(&["uninstall-cli"]), Some(Request::InstallCli(false)));
    }

    #[test]
    fn wrong_arguments_show_the_command_usage() {
        for args in [
            &["status", "extra"][..],
            &["bench-switch"],
            &["focus"],
            &["focus", "sideways"],
            &["snap", "left", "now"],
            &["workspace-switch"],
            &["workspace-next", "2"],
            &["install-cli", "--force"],
        ] {
            let command = find(args[0]).unwrap();
            assert_eq!(read(args), Some(Request::Usage(command)), "{args:?}");
        }
        assert_eq!(
            parse(&[Some("bench-switch"), None]),
            Some(Request::Usage(find("bench-switch").unwrap()))
        );
    }

    #[test]
    fn mistyped_commands_are_refused_with_a_suggestion() {
        assert_eq!(read(&["statuss"]), Some(Request::Unknown("statuss".into())));
        assert_eq!(suggestion("statuss"), Some("status"));
        assert_eq!(suggestion("workspace-swich"), Some("workspace-switch"));
        assert_eq!(suggestion("toggle-floating"), Some("toggle-float"));
        assert_eq!(suggestion("xyzzy"), None);
        for word in ["Status", "WORKSPACE-NEXT", "workspace_next"] {
            assert_eq!(read(&[word]), Some(Request::Unknown(word.into())));
        }
    }

    #[test]
    fn every_command_the_app_runs_is_listed_once() {
        let mut names: Vec<&str> = COMMANDS
            .iter()
            .flat_map(|command| {
                std::iter::once(command.name).chain(command.aliases.iter().copied())
            })
            .collect();
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), count, "a name is listed twice");
        for desk in crate::tiling::actions::DESK_COMMANDS {
            assert_eq!(find(desk).map(|c| c.kind), Some(Workspace), "{desk}");
        }
        for verb in crate::tiling::actions::WINDOW_VERBS {
            assert_eq!(find(verb).map(|c| c.kind), Some(Window), "{verb}");
        }
        for (name, _) in crate::tiling::snap::NAMES {
            assert_eq!(sent(&["snap", name]), format!("snap {name}"));
        }
        for command in COMMANDS {
            if command.kind == Workspace {
                assert!(
                    crate::tiling::actions::desk_verb(command.name).is_some(),
                    "{}",
                    command.name
                );
            }
        }
    }

    #[test]
    fn every_argument_listed_in_a_usage_works() {
        for command in COMMANDS.iter().filter(|command| command.kind == Window) {
            let Some(choices) = command
                .args
                .strip_prefix('<')
                .and_then(|a| a.strip_suffix('>'))
            else {
                assert_eq!(sent(&[command.name]), command.name);
                continue;
            };
            if command.name == "snap" {
                continue;
            }
            for choice in choices.split('|') {
                assert!(
                    Action::parse(&format!("{} {choice}", command.name)).is_some(),
                    "{} {choice}",
                    command.name
                );
            }
        }
    }

    #[test]
    fn help_lists_every_visible_command_and_hides_old_names() {
        let text = help();
        for command in COMMANDS {
            assert_eq!(
                text.contains(&format!("  {} ", command.listed()))
                    || text.contains(&format!("  {}\n", command.listed())),
                !command.hidden,
                "{}",
                command.name
            );
        }
        assert!(!text.contains("desk-"));
        let snap = command_help(find("snap").unwrap());
        assert!(snap.contains("top-left") && snap.contains("next-display"));
        let next = command_help(find("workspace-next").unwrap());
        assert!(next.contains("Usage: nimble workspace-next [--no-wrap]"));
        assert!(next.contains("Also works as: desk-next."));
        assert!(!command_help(find("version").unwrap()).contains("--version."));
    }
}
