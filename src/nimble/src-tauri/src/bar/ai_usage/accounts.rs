//! Connecting Codex accounts: browser sign-in into a profile folder Nimble
//! owns, or an existing profile folder the user chooses.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde::Serialize;
use tauri::Manager;

use super::ProviderId;
use super::providers::codex::{self, Identity};
use super::providers::{Error, Machine};
use crate::runtime::action::{Platform, Target};

/// How long Nimble waits for the user to finish signing in.
const SIGN_IN_LIMIT: Duration = Duration::from_secs(10 * 60);

/// A connected profile, as the settings page stores it on the account.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Connected {
    profile: String,
    /// The subscription, used to spot the same one added twice.
    identity: Option<String>,
    /// A default name from the email and plan, when the login has them.
    name: Option<String>,
}

fn connected(profile: &str, identity: &Identity) -> Connected {
    let subscription = match (&identity.account, &identity.email) {
        (Some(account), _) => Some(format!("codex:{account}")),
        (None, Some(email)) => Some(format!("codex:{}", email.to_lowercase())),
        (None, None) => None,
    };
    let name = identity.email.as_ref().map(|email| match &identity.plan {
        Some(plan) => format!("Codex · {email} · {plan}"),
        None => format!("Codex · {email}"),
    });
    Connected {
        profile: profile.to_owned(),
        identity: subscription,
        name,
    }
}

fn usable_id(account: &str) -> Result<&str, String> {
    if !account.is_empty()
        && account.len() <= 64
        && account
            .bytes()
            .all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, b'-' | b'_'))
    {
        Ok(account)
    } else {
        Err("This account has an unusable id.".into())
    }
}

/// The folder Nimble keeps an account's own Codex sign-in in.
pub(super) fn profile_folder(data: &Path, account: &str) -> Result<PathBuf, String> {
    Ok(data
        .join("ai-usage")
        .join("codex")
        .join(usable_id(account)?))
}

const OWN_FOLDERS: [&str; 2] = ["ai-usage", "codex"];

fn own_account(profile: &str) -> Option<&str> {
    let parts: Vec<&str> = profile.split(['/', '\\']).collect();
    let account = match parts.as_slice() {
        [account] => account,
        [.., parent, kind, account] if [*parent, *kind] == OWN_FOLDERS => account,
        _ => return None,
    };
    usable_id(account).ok()
}

pub(super) fn folder_of(data: &Path, profile: &Path) -> PathBuf {
    let own = profile
        .to_str()
        .and_then(own_account)
        .and_then(|account| profile_folder(data, account).ok());
    match own {
        Some(own) if own.join(codex::LOGIN_FILE).exists() => own,
        Some(own) if !profile.join(codex::LOGIN_FILE).exists() => own,
        _ => profile.to_path_buf(),
    }
}

const PENDING: &str = ".sign-in-";

/// Removes the folders of sign-ins that a crash cut short.
pub(crate) fn sweep_sign_ins(data: &Path) {
    let Ok(entries) = std::fs::read_dir(data.join("ai-usage").join("codex")) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        if entry.file_name().to_string_lossy().starts_with(PENDING)
            && entry.file_type().is_ok_and(|kind| kind.is_dir())
        {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// Sign-ins waiting in the browser, by account, with a generation so a
/// finished sign-in never forgets a newer one for the same account.
#[derive(Default)]
struct SigningIn {
    waiting: BTreeMap<String, (u64, Sender<()>)>,
    generation: u64,
}

impl SigningIn {
    fn start(&mut self, account: &str, stop: Sender<()>) -> u64 {
        self.generation += 1;
        if let Some((_, previous)) = self
            .waiting
            .insert(account.to_owned(), (self.generation, stop))
        {
            let _ = previous.send(());
        }
        self.generation
    }

    fn finish(&mut self, account: &str, generation: u64) {
        if self
            .waiting
            .get(account)
            .is_some_and(|(current, _)| *current == generation)
        {
            self.waiting.remove(account);
        }
    }

    fn cancel(&mut self, account: &str) {
        if let Some((_, stop)) = self.waiting.remove(account) {
            let _ = stop.send(());
        }
    }
}

fn signing_in() -> &'static Mutex<SigningIn> {
    static SIGNING_IN: OnceLock<Mutex<SigningIn>> = OnceLock::new();
    SIGNING_IN.get_or_init(Mutex::default)
}

fn open_in_browser(url: &str) -> Result<(), Error> {
    use crate::runtime::executor::{Launcher, SystemLauncher, opener};
    let (program, args) =
        opener(Platform::current(), &Target::Url { url: url.into() }).ok_or(Error::Unavailable)?;
    SystemLauncher
        .spawn_detached(&program, &args)
        .map_err(|_| Error::Unavailable)
}

fn sign_in_message(error: &Error) -> String {
    match error {
        Error::Cancelled => "Sign-in was cancelled.".into(),
        Error::Missing => "Install the Codex CLI to sign in.".into(),
        Error::TimedOut => "Sign-in took too long. Try again.".into(),
        error => error.message(ProviderId::Codex, Platform::current()),
    }
}

/// Signs an account in through the browser and returns its profile.
pub(super) fn sign_in_at(
    machine: &mut Machine,
    folder: &Path,
    open: &dyn Fn(&str) -> Result<(), Error>,
    cancel: &std::sync::mpsc::Receiver<()>,
    limit: Duration,
    tracked_as: &dyn Fn(&str) -> Option<String>,
) -> Result<Connected, String> {
    let profiles = folder.parent().unwrap_or(folder);
    std::fs::create_dir_all(profiles).map_err(|error| error.to_string())?;
    let pending = tempfile::Builder::new()
        .prefix(PENDING)
        .tempdir_in(profiles)
        .map_err(|error| error.to_string())?;
    machine.codex_home = Some(pending.path().to_path_buf());
    codex::sign_in(machine, open, cancel, limit).map_err(|error| sign_in_message(&error))?;
    let identity = codex::identity(pending.path()).unwrap_or_default();
    let account = folder.file_name().unwrap_or_default().to_string_lossy();
    let connected = connected(&account, &identity);
    if let Some(name) = connected.identity.as_deref().and_then(tracked_as) {
        return Err(format!("This subscription is already tracked as {name}."));
    }
    std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    std::fs::rename(
        pending.path().join(codex::LOGIN_FILE),
        folder.join(codex::LOGIN_FILE),
    )
    .map_err(|error| error.to_string())?;
    Ok(connected)
}

#[tauri::command]
pub(crate) async fn ai_usage_sign_in(
    app: tauri::AppHandle,
    account: String,
) -> Result<Connected, String> {
    let data = app
        .state::<crate::runtime::RuntimeState>()
        .data_folder()
        .to_path_buf();
    let folder = profile_folder(&data, &account)?;
    let (stop, cancel) = channel();
    let generation = signing_in().lock().unwrap().start(&account, stop);
    let waiting = account.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        sign_in_at(
            &mut Machine::current(),
            &folder,
            &open_in_browser,
            &cancel,
            SIGN_IN_LIMIT,
            &|identity| super::worker::settings(&app).tracked_as(identity, &waiting),
        )
    })
    .await
    .map_err(|error| error.to_string())?;
    signing_in().lock().unwrap().finish(&account, generation);
    result
}

/// Called by the settings page once it has saved a reconnected account, so
/// the one check that follows uses the new sign-in.
#[tauri::command]
pub(crate) fn ai_usage_reconnected(app: tauri::AppHandle, account: String) {
    super::worker::reconnected(&app, &account);
}

#[tauri::command]
pub(crate) fn ai_usage_sign_in_cancel(account: String) {
    signing_in().lock().unwrap().cancel(&account);
}

/// Reads who an existing Codex profile folder is signed in as.
#[tauri::command]
pub(crate) fn ai_usage_profile(
    app: tauri::AppHandle,
    profile: String,
) -> Result<Connected, String> {
    profile_at(
        app.state::<crate::runtime::RuntimeState>().data_folder(),
        &profile,
    )
}

fn profile_at(data: &Path, profile: &str) -> Result<Connected, String> {
    let folder = PathBuf::from(profile);
    let saved = own_account(profile)
        .filter(|account| profile_folder(data, account).is_ok_and(|own| own == folder))
        .unwrap_or(profile);
    match codex::identity(&folder) {
        Ok(identity) => Ok(connected(saved, &identity)),
        Err(_) => Err("This folder has no Codex sign-in. Choose a Codex profile folder.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_email_in_two_workspaces_is_two_subscriptions() {
        let folder = "/profiles/a";
        let personal = connected(
            folder,
            &Identity {
                email: Some("Me@example.com".into()),
                account: Some("ws-personal".into()),
                plan: Some("Plus".into()),
            },
        );
        let team = connected(
            folder,
            &Identity {
                email: Some("Me@example.com".into()),
                account: Some("ws-team".into()),
                plan: Some("Team".into()),
            },
        );
        assert_ne!(personal.identity, team.identity);
        assert_eq!(
            personal.name.as_deref(),
            Some("Codex · Me@example.com · Plus")
        );
        assert_eq!(team.name.as_deref(), Some("Codex · Me@example.com · Team"));
        let unknown = connected(folder, &Identity::default());
        assert_eq!((unknown.identity, unknown.name), (None, None));
    }

    #[test]
    fn profile_folders_belong_to_one_account() {
        let data = Path::new("/data");
        assert_eq!(
            profile_folder(data, "codex-2").unwrap(),
            Path::new("/data/ai-usage/codex/codex-2")
        );
        for unusable in ["", "../codex", "a/b", &"x".repeat(65)] {
            assert!(profile_folder(data, unusable).is_err(), "{unusable}");
        }
    }

    fn signed_in(folder: &Path) {
        std::fs::create_dir_all(folder).unwrap();
        std::fs::write(
            folder.join(codex::LOGIN_FILE),
            r#"{"tokens": {"account_id": "ws-team", "access_token": "secret"}}"#,
        )
        .unwrap();
    }

    #[test]
    fn a_shared_account_uses_the_sign_in_kept_on_each_computer() {
        let [first, second] = [(); 2].map(|()| tempfile::tempdir().unwrap());
        for computer in [&first, &second] {
            let own = profile_folder(computer.path(), "codex-2").unwrap();
            assert_eq!(folder_of(computer.path(), Path::new("codex-2")), own);
            for saved in [
                "/Users/other/Library/Application Support/nimble/ai-usage/codex/codex-2",
                r"C:\Users\other\AppData\nimble\ai-usage\codex\codex-2",
            ] {
                assert_eq!(folder_of(computer.path(), Path::new(saved)), own);
            }
        }
        for chosen in ["/Users/me/.codex-work", "/Users/me/codex/work", ".codex"] {
            assert_eq!(
                folder_of(first.path(), Path::new(chosen)),
                Path::new(chosen)
            );
        }
        let moved = profile_folder(first.path(), "codex-2").unwrap();
        signed_in(&moved);
        assert_eq!(folder_of(second.path(), &moved), moved);
        signed_in(&profile_folder(second.path(), "codex-2").unwrap());
        assert_eq!(
            folder_of(second.path(), &moved),
            profile_folder(second.path(), "codex-2").unwrap()
        );
    }

    #[test]
    fn choosing_a_folder_nimble_made_saves_its_account_and_no_path_or_token() {
        let data = tempfile::tempdir().unwrap();
        let own = profile_folder(data.path(), "codex-2").unwrap();
        signed_in(&own);
        let chosen = data.path().join("work");
        signed_in(&chosen);
        let connect = |folder: &Path| profile_at(data.path(), &folder.to_string_lossy()).unwrap();
        assert_eq!(connect(&own).profile, "codex-2");
        assert_eq!(connect(&chosen).profile, chosen.to_string_lossy());
        for folder in [&own, &chosen] {
            let saved = serde_json::to_string(&connect(folder)).unwrap();
            assert!(!saved.contains("secret"), "{saved}");
        }
    }

    #[test]
    fn a_finished_sign_in_leaves_a_newer_one_for_the_same_account_cancellable() {
        let mut waiting = SigningIn::default();
        let (first_stop, first) = channel();
        let older = waiting.start("codex-2", first_stop);
        let (second_stop, second) = channel();
        waiting.start("codex-2", second_stop);
        assert_eq!(
            first.try_recv(),
            Ok(()),
            "starting again cancels the older one"
        );
        waiting.finish("codex-2", older);
        waiting.cancel("codex-2");
        assert_eq!(
            second.try_recv(),
            Ok(()),
            "Cancel still reaches the newer one"
        );
    }

    #[test]
    fn a_profile_without_a_sign_in_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let error = profile_at(folder.path(), &folder.path().to_string_lossy()).unwrap_err();
        assert!(error.contains("no Codex sign-in"), "{error}");
    }
}
