//! Puts the `nimble` command on the user's PATH: a link at
//! `~/.local/bin/nimble` and, in the login shell's startup file, a line that
//! adds `~/.local/bin` to PATH when it is missing.
//!
//! `install-cli` and `uninstall-cli` do this by hand. An installed Nimble does
//! it by itself the first time it starts, unless `uninstall-cli` was run.

use std::{
    env, fs, io,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
};

use super::cli_choice;

const MARKER: &str = "# Added by Nimble: puts ~/.local/bin, where the nimble command is, on PATH.";
const POSIX_LINE: &str = r#"case ":$PATH:" in *":$HOME/.local/bin:"*) ;; *) export PATH="$HOME/.local/bin:$PATH" ;; esac"#;
const FISH_LINE: &str =
    "contains -- $HOME/.local/bin $PATH; or set -gx PATH $HOME/.local/bin $PATH";
const FISH_FILE: &str = ".config/fish/conf.d/nimble.fish";
/// Folders a package manager links commands into, which are on PATH already.
const PACKAGE_BIN: [&str; 3] = ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"];

fn set_link(link: &Path, target: &Path, install: bool) -> io::Result<()> {
    if install {
        fs::create_dir_all(link.parent().unwrap())?;
        match symlink(target, link) {
            Ok(()) => return Ok(()),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {}
            Err(err) => return Err(err),
        }
    }
    match fs::read_link(link) {
        Ok(existing) if existing == target => {
            if !install {
                fs::remove_file(link)?
            }
            Ok(())
        }
        Err(err) if !install && err.kind() == io::ErrorKind::NotFound => Ok(()),
        _ => Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!(
                "Unrelated executable at {}; leaving it in place.",
                link.display()
            ),
        )),
    }
}

/// The startup files to change for a login shell, relative to the home
/// folder.
fn profiles(home: &Path, shell: &str) -> Vec<&'static str> {
    let name = shell.rsplit('/').next().unwrap_or_default();
    match name {
        "zsh" => vec![".zshenv"],
        // macOS opens login shells, which read only the first of these that
        // exists, and not .bashrc.
        "bash" if cfg!(target_os = "macos") => {
            let login = [".bash_profile", ".bash_login", ".profile"]
                .into_iter()
                .find(|file| home.join(file).exists())
                .unwrap_or(".bash_profile");
            vec![login, ".bashrc"]
        }
        "bash" => vec![".bashrc"],
        "fish" => vec![FISH_FILE],
        _ => vec![".profile"],
    }
}

fn login_shell() -> String {
    env::var("SHELL")
        .ok()
        .filter(|shell| !shell.is_empty())
        .unwrap_or_else(|| {
            if cfg!(target_os = "macos") {
                "/bin/zsh".into()
            } else {
                "/bin/sh".into()
            }
        })
}

/// The startup file's text with Nimble's PATH line added, or `None` when it
/// already has it.
fn with_path_line(text: &str) -> Option<String> {
    if text.lines().any(|line| line == MARKER) {
        return None;
    }
    let separator = match text {
        "" => "",
        _ if text.ends_with("\n\n") => "",
        _ if text.ends_with('\n') => "\n",
        _ => "\n\n",
    };
    Some(format!("{text}{separator}{MARKER}\n{POSIX_LINE}\n"))
}

/// The startup file's text without Nimble's PATH line, or `None` when it has
/// none.
fn without_path_line(text: &str) -> Option<String> {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let at = lines
        .iter()
        .position(|line| line.trim_end_matches('\n') == MARKER)?;
    let mut kept = lines[..at].concat();
    let rest = lines[at + 1..]
        .iter()
        .skip_while(|line| line.trim_end_matches('\n') == POSIX_LINE)
        .copied()
        .collect::<String>();
    if rest.is_empty() && kept.ends_with("\n\n") {
        kept.pop();
    }
    Some(kept + &rest)
}

fn change_profile(home: &Path, relative: &str, install: bool) -> io::Result<bool> {
    let path = home.join(relative);
    if relative == FISH_FILE {
        if !install {
            return match fs::remove_file(&path) {
                Ok(()) => Ok(true),
                Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(false),
                Err(err) => Err(err),
            };
        }
        if path.exists() {
            return Ok(false);
        }
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(&path, format!("{MARKER}\n{FISH_LINE}\n"))?;
        return Ok(true);
    }
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) if err.kind() == io::ErrorKind::NotFound && install => String::new(),
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(err) => return Err(err),
    };
    let changed = if install {
        with_path_line(&text)
    } else {
        without_path_line(&text)
    };
    match changed {
        Some(text) => fs::write(&path, text).map(|()| true),
        None => Ok(false),
    }
}

/// Adds or removes Nimble's PATH line in each startup file of `shell`, and
/// returns the files it changed.
fn change_profiles(home: &Path, shell: &str, install: bool) -> io::Result<Vec<PathBuf>> {
    let mut changed = Vec::new();
    // Remove from every shell's files, in case the login shell has changed.
    let files = if install {
        profiles(home, shell)
    } else {
        vec![
            ".zshenv",
            ".bash_profile",
            ".bash_login",
            ".bashrc",
            ".profile",
            FISH_FILE,
        ]
    };
    for relative in files {
        if change_profile(home, relative, install)? {
            changed.push(home.join(relative));
        }
    }
    Ok(changed)
}

fn home() -> Result<PathBuf, String> {
    env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .ok_or_else(|| "HOME must be absolute".into())
}

fn running_binary() -> Result<PathBuf, String> {
    #[cfg(target_os = "linux")]
    if let Some(image) = env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
    {
        return Ok(image);
    }
    env::current_exe()
        .and_then(fs::canonicalize)
        .map_err(|err| err.to_string())
}

pub(super) fn change(install: bool) -> Result<(), String> {
    let home = home()?;
    let link = home.join(".local/bin/nimble");
    let target = running_binary()?;
    if link == target {
        return if install {
            Ok(())
        } else {
            Err("Remove the app with its package manager.".into())
        };
    }
    set_link(&link, &target, install).map_err(|err| err.to_string())?;
    let shell = login_shell();
    let changed = change_profiles(&home, &shell, install).map_err(|err| err.to_string())?;
    cli_choice::remember(&home, install);
    if install {
        println!("Installed {}.", link.display());
        if changed.is_empty() {
            println!("Open a new terminal if nimble isn't found.");
        } else {
            let files: Vec<_> = changed
                .iter()
                .map(|path| path.display().to_string())
                .collect();
            println!(
                "Added {} to PATH in {}. Open a new terminal to use nimble.",
                link.parent().unwrap().display(),
                files.join(" and ")
            );
        }
    }
    Ok(())
}

/// Whether Nimble may set up the command for an app at `target` by itself:
/// an app in an Applications folder on macOS, or an AppImage on Linux, whose
/// command no package manager put on PATH.
fn sets_up_by_itself(target: &Path, appimage: bool) -> bool {
    let placed = if cfg!(target_os = "macos") {
        // A copy opened from the download folder or the disk image runs from
        // elsewhere until it is moved.
        target.to_string_lossy().contains("/Applications/")
    } else {
        appimage
    };
    placed
        && !PACKAGE_BIN.iter().any(|folder| {
            Path::new(folder)
                .join("nimble")
                .canonicalize()
                .is_ok_and(|found| found == target)
        })
}

/// Sets up the command once, the first time an installed Nimble starts:
/// links it unless something already sits at `~/.local/bin/nimble`, and adds
/// that folder to the login shell's PATH.
fn set_up_once(home: &Path, target: &Path, shell: &str) -> io::Result<bool> {
    if cli_choice::removed(home) {
        return Ok(false);
    }
    let link = home.join(".local/bin/nimble");
    match fs::symlink_metadata(&link) {
        // A link to an app that has since moved or been deleted.
        Ok(meta) if meta.file_type().is_symlink() && !link.exists() => fs::remove_file(&link)?,
        Ok(_) => return Ok(false),
        Err(err) if err.kind() == io::ErrorKind::NotFound => {}
        Err(err) => return Err(err),
    }
    // The PATH line goes first: once the link exists, Nimble won't try again.
    change_profiles(home, shell, true)?;
    set_link(&link, target, true)?;
    Ok(true)
}

pub(super) fn set_up_at_startup() {
    if cfg!(any(debug_assertions, feature = "desktop-tests")) {
        return;
    }
    let (Ok(home), Ok(target)) = (home(), running_binary()) else {
        return;
    };
    let appimage = cfg!(target_os = "linux") && env::var_os("APPIMAGE").is_some();
    if !sets_up_by_itself(&target, appimage) {
        return;
    }
    if let Err(err) = set_up_once(&home, &target, &login_shell()) {
        eprintln!("Couldn't set up the nimble command: {err}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn install_follows_in_place_upgrade_and_removes_only_our_link() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("bundle/nimble");
        let link = dir.path().join("bin/nimble");
        fs::create_dir(target.parent().unwrap()).unwrap();
        fs::write(&target, "old").unwrap();
        set_link(&link, &target, true).unwrap();
        fs::write(&target, "new").unwrap();
        set_link(&link, &target, true).unwrap();
        assert_eq!(fs::read_to_string(&link).unwrap(), "new");
        set_link(&link, &target, false).unwrap();
        fs::write(&link, "another command").unwrap();
        assert!(set_link(&link, &target, true).is_err());
        assert!(set_link(&link, &target, false).is_err());
        assert_eq!(fs::read_to_string(&link).unwrap(), "another command");
    }

    #[test]
    fn path_line_is_added_once_and_removed_without_touching_the_rest() {
        for text in [
            "",
            "alias ll='ls -l'",
            "alias ll='ls -l'\n",
            "export A=1\n\n",
        ] {
            let added = with_path_line(text).unwrap();
            assert!(added.starts_with(text));
            assert!(added.ends_with(&format!("{MARKER}\n{POSIX_LINE}\n")));
            assert_eq!(with_path_line(&added), None);
            let removed = without_path_line(&added).unwrap();
            assert_eq!(removed.trim_end(), text.trim_end());
            assert_eq!(without_path_line(&removed), None);
        }
        let middle = format!("before\n{MARKER}\n{POSIX_LINE}\nafter\n");
        assert_eq!(without_path_line(&middle).unwrap(), "before\nafter\n");
    }

    #[test]
    fn path_line_works_in_sh_whether_or_not_the_folder_is_on_path() {
        for path in ["/usr/bin:/bin", "/home/me/.local/bin:/usr/bin"] {
            let output = std::process::Command::new("/bin/sh")
                .arg("-c")
                .arg(format!("{POSIX_LINE}\nprintf %s \"$PATH\""))
                .env("HOME", "/home/me")
                .env("PATH", path)
                .output()
                .unwrap();
            let path = String::from_utf8(output.stdout).unwrap();
            assert_eq!(path.matches("/home/me/.local/bin").count(), 1, "{path}");
        }
    }

    #[test]
    fn each_login_shell_gets_its_own_startup_file() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        assert_eq!(profiles(home, "/bin/zsh"), [".zshenv"]);
        assert_eq!(profiles(home, "/usr/bin/fish"), [FISH_FILE]);
        assert_eq!(profiles(home, "/bin/dash"), [".profile"]);
        if cfg!(target_os = "macos") {
            assert_eq!(profiles(home, "/bin/bash"), [".bash_profile", ".bashrc"]);
            // bash would skip ~/.profile once a .bash_profile exists.
            fs::write(home.join(".profile"), "").unwrap();
            assert_eq!(profiles(home, "/bin/bash"), [".profile", ".bashrc"]);
        } else {
            assert_eq!(profiles(home, "/bin/bash"), [".bashrc"]);
        }
    }

    #[test]
    fn first_start_sets_up_the_command_and_uninstall_is_remembered() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let target = home.join("Applications/Nimble.app/Contents/MacOS/nimble");
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, "app").unwrap();
        fs::write(home.join(".zshenv"), "export A=1\n").unwrap();

        assert!(set_up_once(home, &target, "/bin/zsh").unwrap());
        let link = home.join(".local/bin/nimble");
        assert_eq!(fs::read_link(&link).unwrap(), target);
        let zshenv = fs::read_to_string(home.join(".zshenv")).unwrap();
        assert!(zshenv.starts_with("export A=1\n") && zshenv.contains(POSIX_LINE));
        assert!(!set_up_once(home, &target, "/bin/zsh").unwrap());
        assert_eq!(fs::read_to_string(home.join(".zshenv")).unwrap(), zshenv);

        set_link(&link, &target, false).unwrap();
        change_profiles(home, "/bin/zsh", false).unwrap();
        cli_choice::remember(home, false);
        assert_eq!(
            fs::read_to_string(home.join(".zshenv")).unwrap(),
            "export A=1\n"
        );
        assert!(!set_up_once(home, &target, "/bin/zsh").unwrap());
        assert!(fs::symlink_metadata(&link).is_err());
    }

    #[test]
    fn first_start_replaces_a_broken_link_but_not_another_command() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let target = home.join("Nimble.AppImage");
        fs::write(&target, "app").unwrap();
        let link = home.join(".local/bin/nimble");
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        symlink(home.join("moved/Nimble.AppImage"), &link).unwrap();
        assert!(set_up_once(home, &target, "/bin/bash").unwrap());
        assert_eq!(fs::read_link(&link).unwrap(), target);

        fs::remove_file(&link).unwrap();
        fs::write(&link, "another command").unwrap();
        fs::remove_file(home.join(".bashrc")).unwrap();
        assert!(!set_up_once(home, &target, "/bin/bash").unwrap());
        assert_eq!(fs::read_to_string(&link).unwrap(), "another command");
        assert!(!home.join(".bashrc").exists());
    }

    #[test]
    fn only_an_installed_app_sets_up_the_command_by_itself() {
        let installed = if cfg!(target_os = "macos") {
            "/Applications/Nimble.app/Contents/MacOS/nimble"
        } else {
            "/home/me/.local/bin/Nimble.AppImage"
        };
        assert!(sets_up_by_itself(Path::new(installed), true));
        assert!(!sets_up_by_itself(
            Path::new(
                "/private/var/folders/x/AppTranslocation/1/d/Nimble.app/Contents/MacOS/nimble"
            ),
            false
        ));
        assert!(!sets_up_by_itself(
            Path::new("/home/me/dev/target/release/nimble"),
            false
        ));
    }
}
