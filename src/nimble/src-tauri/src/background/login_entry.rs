use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager, Runtime};

use super::LOGIN_ARG;

const GROUP: &str = "[Desktop Entry]";

fn value<'a>(line: &'a str, wanted: &str) -> Option<&'a str> {
    let (key, value) = line.split_once('=')?;
    (key.trim_end() == wanted).then(|| value.trim())
}

fn find<'a>(entry: &'a str, wanted: &str) -> Option<(usize, &'a str)> {
    entry
        .lines()
        .enumerate()
        .skip_while(|(_, line)| line.trim() != GROUP)
        .skip(1)
        .take_while(|(_, line)| !line.starts_with('['))
        .find_map(|(at, line)| Some((at, value(line, wanted)?)))
}

fn marks_off(entry: &str) -> bool {
    let says = |key, value| find(entry, key).is_some_and(|(_, found)| found == value);
    says("Hidden", "true") || says("X-GNOME-Autostart-enabled", "false")
}

fn command(program: &str) -> String {
    let mut quoted = String::new();
    for letter in program.chars() {
        match letter {
            '"' | '`' | '$' => quoted.extend(["\\\\", letter.encode_utf8(&mut [0; 4])]),
            '\\' => quoted.push_str("\\\\\\\\"),
            '%' => quoted.push_str("%%"),
            _ => quoted.push(letter),
        }
    }
    format!("\"{quoted}\" {LOGIN_ARG}")
}

fn written_by_nimble(command: &str) -> bool {
    let Some(program) = command.strip_suffix(LOGIN_ARG).map(str::trim_end) else {
        return false;
    };
    if let Some(quoted) = program.strip_prefix('"') {
        return quoted
            .strip_suffix('"')
            .is_some_and(|one| !one.contains("\" "));
    }
    let runs_another_program = program
        .split_once(' ')
        .is_some_and(|(first, _)| Path::new(first).is_file());
    program.starts_with('/') && !runs_another_program
}

fn starting(entry: &str, program: &str) -> Option<String> {
    let (at, before) = find(entry, "Exec")?;
    let now = command(program);
    if before == now || !written_by_nimble(before) {
        return None;
    }
    let mut lines: Vec<&str> = entry.lines().collect();
    let line = format!("Exec={now}");
    lines[at] = &line;
    Some(lines.join("\n") + "\n")
}

fn unescaped(text: &str) -> String {
    let mut letters = text.chars();
    let mut plain = String::new();
    while let Some(letter) = letters.next() {
        plain.push(match letter {
            '\\' => letters.next().unwrap_or(letter),
            _ => letter,
        });
    }
    plain
}

fn program_in(command: &str) -> Option<String> {
    let program = command.strip_suffix(LOGIN_ARG)?.trim_end();
    let quoted = program
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'));
    Some(quoted.map_or_else(
        || program.to_owned(),
        |quoted| unescaped(&unescaped(quoted)).replace("%%", "%"),
    ))
}

fn following(entry: &str, program: &str) -> Option<String> {
    let started = program_in(find(entry, "Exec")?.1)?;
    if started != program && Path::new(&started).exists() {
        return None;
    }
    starting(entry, program)
}

fn app_file(exe: PathBuf, appimage: Option<PathBuf>, appdir: Option<PathBuf>) -> PathBuf {
    let mounted = appdir
        .and_then(|folder| folder.canonicalize().ok())
        .is_some_and(|folder| exe.starts_with(folder));
    appimage
        .filter(|image| mounted && image.is_absolute())
        .unwrap_or(exe)
}

fn running<R: Runtime>(app: &AppHandle<R>) -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    let env = app.env();
    Some(app_file(
        exe,
        env.appimage.map(PathBuf::from),
        env.appdir.map(PathBuf::from),
    ))
}

fn path<R: Runtime>(app: &AppHandle<R>) -> Option<PathBuf> {
    let file = format!("{}.desktop", app.package_info().name);
    Some(
        app.path()
            .home_dir()
            .ok()?
            .join(".config/autostart")
            .join(file),
    )
}

pub(super) fn turned_off<R: Runtime>(app: &AppHandle<R>) -> bool {
    path(app)
        .and_then(|path| std::fs::read_to_string(path).ok())
        .is_some_and(|entry| marks_off(&entry))
}

pub(super) fn follow_the_app<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    rewrite(app, following)
}

pub(super) fn start_this_app<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    rewrite(app, starting)
}

fn rewrite<R: Runtime>(
    app: &AppHandle<R>,
    change: impl FnOnce(&str, &str) -> Option<String>,
) -> Result<(), String> {
    let (Some(path), Some(program)) = (path(app), running(app)) else {
        return Ok(());
    };
    let Some(program) = program.to_str() else {
        return Ok(());
    };
    let entry = match std::fs::read_to_string(&path) {
        Ok(entry) => entry,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error.to_string()),
    };
    match change(&entry, program) {
        Some(entry) => crate::runtime::config::write_atomic(&path, entry.as_bytes())
            .map_err(|error| error.to_string()),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WRITTEN: &str = "[Desktop Entry]\nType=Application\nVersion=1.0\nName=Nimble\n\
        Comment=Nimble startup script\nExec=/home/me/Downloads/Nimble.AppImage --nimble-login-item\n\
        StartupNotify=false\nTerminal=false";

    fn exec(entry: &str) -> &str {
        find(entry, "Exec").unwrap().1
    }

    #[test]
    fn a_moved_app_starts_at_login_from_its_new_place() {
        let moved = starting(WRITTEN, "/home/me/Applications/Nimble.AppImage").unwrap();
        assert_eq!(
            exec(&moved),
            "\"/home/me/Applications/Nimble.AppImage\" --nimble-login-item"
        );
        assert_eq!(moved.lines().count(), WRITTEN.lines().count());
        assert_eq!(
            starting(&moved, "/home/me/Applications/Nimble.AppImage"),
            None
        );
        let installed = starting(&moved, "/usr/bin/nimble").unwrap();
        assert_eq!(exec(&installed), "\"/usr/bin/nimble\" --nimble-login-item");
    }

    #[test]
    fn running_another_copy_leaves_the_entry_while_its_app_is_there() {
        let folder = tempfile::tempdir().unwrap();
        for name in ["Nimble.AppImage", "My $5 `new` 100% \\ app.AppImage"] {
            let kept = folder.path().join(name);
            let kept_path = kept.to_str().unwrap();
            let entry = format!("[Desktop Entry]\nExec={}\n", command(kept_path));
            std::fs::write(&kept, "").unwrap();
            assert_eq!(following(&entry, "/downloads/Nimble.AppImage"), None);
            assert_eq!(following(&entry, kept_path), None);

            let unquoted = format!("[Desktop Entry]\nExec={kept_path} {LOGIN_ARG}\n");
            assert_eq!(following(&unquoted, "/downloads/Nimble.AppImage"), None);
            assert_eq!(following(&unquoted, kept_path), Some(entry.clone()));

            std::fs::remove_file(&kept).unwrap();
            let moved = following(&entry, "/new/Nimble.AppImage").unwrap();
            assert_eq!(exec(&moved), command("/new/Nimble.AppImage"));
        }
    }

    #[test]
    fn a_folder_with_a_space_or_a_special_character_is_quoted() {
        let spaced = WRITTEN.replace("Downloads", "My Apps");
        let fixed = starting(&spaced, "/home/me/My Apps/Nimble.AppImage").unwrap();
        assert_eq!(
            exec(&fixed),
            "\"/home/me/My Apps/Nimble.AppImage\" --nimble-login-item"
        );
        assert_eq!(
            command(r#"/a$b`c"d\e/100%"#),
            r#""/a\\$b\\`c\\"d\\\\e/100%%" --nimble-login-item"#
        );
    }

    #[test]
    fn an_entry_turned_off_elsewhere_stays_off_when_the_app_moves() {
        assert!(!marks_off(WRITTEN));
        for off in ["Hidden=true", "X-GNOME-Autostart-enabled=false"] {
            let entry = format!("{WRITTEN}\n{off}\n");
            assert!(marks_off(&entry));
            assert!(marks_off(
                &starting(&entry, "/new/Nimble.AppImage").unwrap()
            ));
        }
        assert!(!marks_off(&format!(
            "{WRITTEN}\n[Desktop Action x]\nHidden=true\n"
        )));
    }

    #[test]
    fn a_command_you_wrote_yourself_is_left_alone() {
        for command in [
            "env GDK_BACKEND=x11 /usr/bin/nimble --nimble-login-item",
            "/bin/sh -c nimble --nimble-login-item",
            "\"/opt/start\" \"/usr/bin/nimble\" --nimble-login-item",
            "/opt/nimble-wrapper",
        ] {
            let entry = format!("[Desktop Entry]\nExec={command}\n");
            assert_eq!(starting(&entry, "/usr/bin/nimble"), None, "{command}");
        }
    }

    #[test]
    fn another_apps_appimage_is_not_taken_for_nimble() {
        let folder = tempfile::tempdir().unwrap();
        let mount = folder.path().canonicalize().unwrap();
        let image = Some(PathBuf::from("/home/me/Some.AppImage"));
        let inside = mount.join("usr/bin/nimble");
        let installed = PathBuf::from("/usr/bin/nimble");
        let file = |exe: &PathBuf| app_file(exe.clone(), image.clone(), Some(mount.clone()));
        assert_eq!(Some(file(&inside)), image);
        assert_eq!(file(&installed), installed);
        assert_eq!(app_file(installed.clone(), None, None), installed);
    }
}
