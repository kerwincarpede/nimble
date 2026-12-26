use std::{path::Path, process::Command};

use objc2_foundation::{NSString, NSURL};
use objc2_service_management::{SMAppService, SMAppServiceStatus};

use super::LOGIN_ARG as ARG;

pub(super) fn is_job_process(label: &str) -> bool {
    Command::new("/bin/launchctl")
        .arg("list")
        .output()
        .ok()
        .filter(|output| output.status.success())
        .is_some_and(|output| job_has_pid(&output.stdout, label, std::process::id()))
}

fn job_has_pid(list: &[u8], label: &str, pid: u32) -> bool {
    let pid = pid.to_string();
    String::from_utf8_lossy(list).lines().any(|line| {
        let mut fields = line.splitn(3, '\t');
        fields.next() == Some(pid.as_str()) && fields.nth(1) == Some(label)
    })
}

fn available() -> bool {
    objc2::runtime::AnyClass::get(c"SMAppService").is_some()
}

fn status_of(path: &str) -> Option<SMAppServiceStatus> {
    objc2::rc::autoreleasepool(|_| {
        let url = NSURL::fileURLWithPath(&NSString::from_str(path));
        available().then(|| unsafe { SMAppService::statusForLegacyURL(&url) })
    })
}

pub(super) fn is_blocked(path: &Path) -> bool {
    blocked_by(path, status_of)
}

fn blocked_by(path: &Path, status_of: impl FnOnce(&str) -> Option<SMAppServiceStatus>) -> bool {
    path.exists() && path.to_str().and_then(status_of) == Some(SMAppServiceStatus::RequiresApproval)
}

pub(super) fn open_settings() -> Result<(), String> {
    if !available() {
        return Err("Open Login Items in System Settings.".into());
    }
    unsafe { SMAppService::openSystemSettingsLoginItems() };
    Ok(())
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "PascalCase")]
struct LaunchAgent {
    label: String,
    program_arguments: Vec<String>,
}

fn plutil(path: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let output = Command::new("/usr/bin/plutil")
        .args(args)
        .arg(path)
        .output()
        .map_err(|e| e.to_string())?;
    if output.status.success() {
        return Ok(output.stdout);
    }
    Err(format!(
        "Could not read or update the login item ({})",
        output.status
    ))
}

fn moved_from<'a>(stored: &Path, running: &'a Path) -> Option<&'a str> {
    let temporary = running
        .components()
        .any(|part| part.as_os_str() == "AppTranslocation");
    (stored != running && !stored.exists() && !temporary)
        .then(|| running.to_str())
        .flatten()
}

pub(super) fn update_existing(
    path: &Path,
    label: &str,
    running: Option<&Path>,
) -> Result<(), String> {
    let before = std::fs::read(path).map_err(|e| e.to_string())?;
    let contents = plutil(path, &["-convert", "json", "-o", "-"])?;
    let agent: LaunchAgent = serde_json::from_slice(&contents).map_err(|e| e.to_string())?;
    let Some(executable) = agent.program_arguments.first() else {
        return Err("The login item does not specify a program.".into());
    };
    if agent.label != label || !Path::new(executable).is_absolute() {
        return Err("The login item has an unexpected label or program.".into());
    }
    let mut arguments = agent.program_arguments.clone();
    if let Some(program) = running.and_then(|running| moved_from(Path::new(executable), running)) {
        program.clone_into(&mut arguments[0]);
    }
    if !arguments[1..].iter().any(|arg| arg == ARG) {
        arguments.insert(1, ARG.into());
    }
    if arguments == agent.program_arguments {
        return Ok(());
    }
    let arguments = serde_json::to_string(&arguments).map_err(|e| e.to_string())?;
    let updated = plutil(
        path,
        &[
            "-replace",
            "ProgramArguments",
            "-json",
            &arguments,
            "-o",
            "-",
        ],
    )?;
    if std::fs::read(path).map_err(|e| e.to_string())? != before {
        return Err("The login item changed while Nimble was updating it.".into());
    }
    crate::runtime::config::write_atomic(path, &updated).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_relaunch_cannot_inherit_the_login_jobs_identity() {
        let jobs = b"PID\tStatus\tLabel\n41\t0\tNimble\n42\t0\tapplication.nimble.42\n";
        assert!(job_has_pid(jobs, "Nimble", 41));
        assert!(!job_has_pid(jobs, "Nimble", 42));
        assert!(!job_has_pid(b"-\t0\tNimble\n", "Nimble", 42));
        assert!(!job_has_pid(b"42\t0\tOther Nimble\n", "Nimble", 42));
    }

    fn agent_for(program: &Path) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>Label</key><string>Nimble</string>
<key>ProgramArguments</key><array><string>{}</string><string>--quiet</string></array>
<key>RunAtLoad</key><true/>
</dict></plist>"#,
            program.display()
        )
    }

    fn program_in(path: &Path) -> String {
        let data = plutil(path, &["-convert", "json", "-o", "-"]).unwrap();
        let mut agent: LaunchAgent = serde_json::from_slice(&data).unwrap();
        assert_eq!(agent.program_arguments[1..], [ARG, "--quiet"]);
        agent.program_arguments.remove(0)
    }

    #[test]
    fn a_moved_app_starts_at_login_from_its_new_place() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("Nimble.plist");
        let app = |name: &str| folder.path().join(name).join("Nimble.app/nimble");
        let (old, new) = (app("Downloads"), app("Applications"));
        std::fs::write(&path, agent_for(&old)).unwrap();

        update_existing(&path, "Nimble", None).unwrap();
        assert_eq!(Path::new(&program_in(&path)), old, "an unknown place");

        let temporary = app("AppTranslocation");
        update_existing(&path, "Nimble", Some(&temporary)).unwrap();
        assert_eq!(Path::new(&program_in(&path)), old);

        update_existing(&path, "Nimble", Some(&new)).unwrap();
        assert_eq!(Path::new(&program_in(&path)), new);

        std::fs::create_dir_all(new.parent().unwrap()).unwrap();
        std::fs::write(&new, b"").unwrap();
        update_existing(&path, "Nimble", Some(&app("Another copy"))).unwrap();
        assert_eq!(Path::new(&program_in(&path)), new);
    }

    #[test]
    fn migrates_the_existing_agent_once_without_changing_its_program_or_other_options() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("Nimble.plist");
        let running = folder.path().join("My Nimble.app/Contents/MacOS/nimble");
        std::fs::create_dir_all(running.parent().unwrap()).unwrap();
        std::fs::write(&running, b"").unwrap();
        let original = agent_for(&running);
        std::fs::write(&path, &original).unwrap();

        assert!(update_existing(&path, "Wrong label", Some(&running)).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), original.as_bytes());
        update_existing(&path, "Nimble", Some(&running)).unwrap();
        let updated = std::fs::read(&path).unwrap();
        let data = plutil(&path, &["-convert", "json", "-o", "-"]).unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&data).unwrap(),
            serde_json::json!({
                "Label": "Nimble",
                "ProgramArguments": [running.to_str().unwrap(), ARG, "--quiet"],
                "RunAtLoad": true
            })
        );

        update_existing(&path, "Nimble", Some(&running)).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), updated);
    }

    #[test]
    fn an_item_turned_off_under_login_items_is_blocked() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("Nimble.plist");
        let with = |status| {
            blocked_by(&path, |asked| {
                assert_eq!(Path::new(asked), path);
                status
            })
        };
        assert!(!with(Some(SMAppServiceStatus::RequiresApproval)));
        std::fs::write(&path, b"").unwrap();
        assert!(with(Some(SMAppServiceStatus::RequiresApproval)));
        assert!(!with(Some(SMAppServiceStatus::Enabled)));
        assert!(!with(None));
    }

    #[test]
    fn an_item_macos_has_never_seen_is_not_blocked() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("Nimble.plist");
        assert!(!is_blocked(&path));
        std::fs::write(&path, agent_for(&folder.path().join("nimble"))).unwrap();
        assert!(!is_blocked(&path));
    }

    #[test]
    fn missing_agent_is_never_created_by_migration() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("Nimble.plist");
        assert!(update_existing(&path, "Nimble", Some(folder.path())).is_err());
        assert!(!path.exists());
    }
}
