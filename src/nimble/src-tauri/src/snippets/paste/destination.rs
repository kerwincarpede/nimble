use std::collections::HashMap;
#[cfg(unix)]
use std::process::Command;

const SPREADSHEETS: [&str; 10] = [
    "libreoffice-calc",
    "libreoffice calc",
    "gnumeric",
    "org.gnumeric.gnumeric",
    "excel",
    "microsoft excel",
    "com.microsoft.excel",
    "numbers",
    "com.apple.numbers",
    "com.apple.iwork.numbers",
];
const SPREADSHEET_TITLES: [&str; 3] = ["LibreOffice Calc", "OpenOffice Calc", "Google Sheets"];
const LIBREOFFICE: [&str; 2] = ["libreoffice", "org.libreoffice.script"];
const SPREADSHEET_FILES: [&str; 5] = [".ods", ".xlsx", ".xls", ".xlsm", ".csv"];
const CELL_ROLES: [&str; 2] = ["AXCell", "AXTable"];
const VIM_WINDOWS: [&str; 6] = [
    "gvim",
    "macvim",
    "org.vim.macvim",
    "neovide",
    "com.neovide.neovide",
    "vimr",
];
const TERMINALS: [&str; 46] = [
    "alacritty",
    "org.alacritty",
    "cmd",
    "com.apple.terminal",
    "com.googlecode.iterm2",
    "com.mitchellh.ghostty",
    "com.raggesilver.blackbox",
    "foot",
    "footclient",
    "ghostty",
    "gnome-terminal",
    "gnome-terminal-server",
    "guake",
    "hyper",
    "iterm2",
    "kgx",
    "kitty",
    "net.kovidgoyal.kitty",
    "konsole",
    "org.kde.konsole",
    "lxterminal",
    "mate-terminal",
    "mintty",
    "org.gnome.console",
    "org.gnome.ptyxis",
    "ptyxis",
    "org.gnome.terminal",
    "org.wezfurlong.wezterm",
    "com.github.wez.wezterm",
    "wezterm",
    "wezterm-gui",
    "powershell",
    "pwsh",
    "qterminal",
    "rio",
    "st",
    "st-256color",
    "terminal",
    "terminator",
    "tilix",
    "urxvt",
    "uxterm",
    "windowsterminal",
    "xfce4-terminal",
    "xterm",
    "yakuake",
];
const KEEPS_TERMINALS_OPEN: [&str; 4] = ["tmux", "screen", "zellij", "iTermServer"];

#[derive(Clone, Debug, Default)]
pub(super) struct Destination {
    pub names: Vec<String>,
    pub title: String,
    pub role: Option<String>,
    pub process: i32,
}

impl Destination {
    fn is_one_of(&self, apps: &[&str]) -> bool {
        self.names
            .iter()
            .any(|name| apps.contains(&name.trim().to_lowercase().as_str()))
    }

    fn is_a_spreadsheet(&self) -> bool {
        let title = self.title.replace(['–', '—'], "-");
        let named = title.split(" - ").skip(1).any(|part| {
            SPREADSHEET_TITLES
                .iter()
                .any(|name| part.trim().starts_with(name))
        });
        let file = title.trim().to_lowercase();
        named
            || self.is_one_of(&SPREADSHEETS)
            || self
                .role
                .as_deref()
                .is_some_and(|role| CELL_ROLES.contains(&role))
            || self.is_one_of(&LIBREOFFICE)
                && SPREADSHEET_FILES.iter().any(|kind| file.ends_with(kind))
    }

    fn is_vim(&self, runs_vim: impl FnOnce(i32) -> bool) -> bool {
        let titled = || {
            self.title
                .split(|letter: char| !letter.is_alphanumeric())
                .any(is_vim)
        };
        self.is_one_of(&VIM_WINDOWS)
            || self.is_one_of(&TERMINALS) && (titled() || runs_vim(self.process))
    }

    pub(super) fn left_leaves_the_text(
        &self,
        over_lines: bool,
        runs_vim: impl FnOnce(i32) -> bool,
    ) -> bool {
        self.is_a_spreadsheet() || over_lines && self.is_vim(runs_vim)
    }
}

fn is_vim(program: &str) -> bool {
    let program = program.to_lowercase();
    ["vi", "view"].contains(&program.as_str())
        || program.starts_with("vim")
        || program.starts_with("nvim")
}

struct Process<'a> {
    parent: i32,
    in_front: bool,
    program: &'a str,
}

fn vim_is_in_front(processes: &str, terminal: i32) -> bool {
    let processes: HashMap<i32, Process> = processes
        .lines()
        .filter_map(|line| {
            let mut rest = line;
            let mut number = || -> Option<i32> {
                let field = rest.trim_start();
                let end = field.find(char::is_whitespace)?;
                rest = &field[end..];
                field[..end].parse().ok()
            };
            let (id, parent, group, shown) = (number()?, number()?, number()?, number()?);
            let program = rest.trim();
            Some((
                id,
                Process {
                    parent,
                    in_front: group == shown,
                    program: program.rsplit('/').next().unwrap_or(program),
                },
            ))
        })
        .collect();
    processes
        .values()
        .filter(|process| process.in_front && is_vim(process.program))
        .any(|process| {
            let mut parent = process.parent;
            for _ in 0..processes.len() {
                if parent == terminal {
                    return true;
                }
                let Some(above) = processes.get(&parent) else {
                    return false;
                };
                if KEEPS_TERMINALS_OPEN
                    .iter()
                    .any(|name| above.program.starts_with(name))
                {
                    return true;
                }
                parent = above.parent;
            }
            false
        })
}

#[cfg(unix)]
pub(super) fn runs_vim(terminal: i32) -> bool {
    Command::new("ps")
        .args(["-A", "-o", "pid=,ppid=,pgid=,tpgid=,comm="])
        .output()
        .is_ok_and(|found| vim_is_in_front(&String::from_utf8_lossy(&found.stdout), terminal))
}

#[cfg(not(unix))]
pub(super) fn runs_vim(_: i32) -> bool {
    let _ = vim_is_in_front;
    false
}

#[cfg(target_os = "linux")]
pub(super) fn here() -> Destination {
    crate::bar::window_in_front().map_or_else(Destination::default, |window| Destination {
        names: vec![window.app_name(), window.app_id],
        title: window.title,
        role: None,
        process: window.pid,
    })
}

#[cfg(target_os = "windows")]
pub(super) fn here() -> Destination {
    let window = unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
    Destination {
        names: crate::bar::front_app_names(),
        title: crate::win32_window::title(window, &mut [0; 512]),
        ..Destination::default()
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
pub(super) fn here() -> Destination {
    Destination::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(name: &str, title: &str) -> Destination {
        Destination {
            names: vec![name.into()],
            title: title.into(),
            process: 10,
            ..Destination::default()
        }
    }

    fn leaves(window: &Destination, over_lines: bool, vim: bool) -> bool {
        window.left_leaves_the_text(over_lines, |_| vim)
    }

    #[test]
    fn left_moves_to_another_cell_in_a_spreadsheet() {
        for sheet in [
            window("libreoffice-calc", ""),
            window("soffice", "Untitled 1 — LibreOffice Calc"),
            window("LibreOffice", "budget.ods"),
            window("Microsoft Excel", "Book1"),
            window("firefox", "Budget - Google Sheets — Mozilla Firefox"),
            Destination {
                role: Some("AXCell".into()),
                ..window("LibreOffice", "Untitled 1")
            },
        ] {
            assert!(leaves(&sheet, false, false), "{sheet:?}");
        }
        for text in [
            window("libreoffice-writer", "Letter — LibreOffice Writer"),
            window("LibreOffice", "letter.odt"),
            window("Google Chrome", "Google Sheets - Google Search"),
            window("Slack", "numbers"),
            Destination::default(),
        ] {
            assert!(!leaves(&text, true, true), "{text:?}");
        }
    }

    #[test]
    fn left_stops_at_the_start_of_a_line_in_vim() {
        for vim in [window("Gvim", ""), window("XTerm", "notes.md (~) - VIM")] {
            assert!(leaves(&vim, true, false), "{vim:?}");
            assert!(!leaves(&vim, false, false), "{vim:?}");
        }
        let terminal = window("kitty", "~/notes");
        assert!(leaves(&terminal, true, true));
        assert!(!leaves(&terminal, true, false));
        assert!(!leaves(&window("Code", "vim.md"), true, true));
    }

    #[test]
    fn vim_is_found_in_the_terminal_it_runs_in() {
        let list = "\
   1     0     1    -1 /sbin/init
  10     1    10    -1 /Applications/My Term.app/Contents/MacOS/My Term
  11    10    11    12 -zsh
  12    11    12    12 /usr/bin/vim.basic
  20     1    20    -1 tmux: server
  21    20    21    22 bash
";
        assert!(vim_is_in_front(list, 10));
        assert!(!vim_is_in_front(list, 30));
        let in_tmux = format!("{list}  22    21    22    22 nvim\n");
        assert!(vim_is_in_front(&in_tmux, 30));
        let behind = list.replace("12    11    12    12", "12    11    12    11");
        assert!(!vim_is_in_front(&behind, 10));
        let other = list.replace("vim.basic", "less");
        assert!(!vim_is_in_front(&other, 10));
    }
}
