use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Runtime};

use super::model::LeaderTrigger;

#[cfg(target_os = "linux")]
mod app_id;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum PortalStatus {
    NotUsed,
    Bound,
    Pending,
    Unavailable { reason: String },
}

static STATUS: Mutex<Option<PortalStatus>> = Mutex::new(None);

pub fn status() -> PortalStatus {
    STATUS
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .clone()
        .unwrap_or(PortalStatus::NotUsed)
}

#[cfg(target_os = "linux")]
fn set_status<R: Runtime>(app: &AppHandle<R>, status: PortalStatus) {
    use tauri::Emitter;
    *STATUS.lock().unwrap_or_else(|p| p.into_inner()) = Some(status);
    let _ = app.emit(super::TRIGGER_STATUS_EVENT, ());
}

pub fn xdg_trigger(shortcut: &str) -> String {
    super::shortcut::expand_hyper(shortcut)
        .split('+')
        .map(|part| match part.to_ascii_lowercase().as_str() {
            "control" | "ctrl" => "CTRL".to_string(),
            "alt" | "option" => "ALT".to_string(),
            "shift" => "SHIFT".to_string(),
            "super" | "meta" | "command" | "cmd" => "LOGO".to_string(),
            _ => xkb_name(part),
        })
        .collect::<Vec<_>>()
        .join("+")
}

fn xkb_name(key: &str) -> String {
    let Ok(shortcut) = super::shortcut::parse(key) else {
        return key.to_ascii_lowercase();
    };
    let code = shortcut.key.to_string();
    let name = match code.as_str() {
        "Quote" => "apostrophe",
        "Backquote" => "grave",
        "Enter" => "Return",
        "Backspace" => "BackSpace",
        "PageUp" => "Page_Up",
        "PageDown" => "Page_Down",
        "PrintScreen" => "Print",
        "CapsLock" => "Caps_Lock",
        "NumLock" => "Num_Lock",
        "ScrollLock" => "Scroll_Lock",
        "AudioVolumeUp" => "XF86AudioRaiseVolume",
        "AudioVolumeDown" => "XF86AudioLowerVolume",
        "AudioVolumeMute" => "XF86AudioMute",
        "MediaPlay" | "MediaPlayPause" => "XF86AudioPlay",
        "MediaPause" => "XF86AudioPause",
        "MediaStop" => "XF86AudioStop",
        "MediaTrackNext" => "XF86AudioNext",
        "MediaTrackPrevious" => "XF86AudioPrev",
        "Minus" | "Equal" | "BracketLeft" | "BracketRight" | "Backslash" | "Semicolon"
        | "Comma" | "Period" | "Slash" | "Space" => return code.to_ascii_lowercase(),
        _ => {
            if let Some(key) = code.strip_prefix("Numpad") {
                return format!("KP_{key}");
            }
            if let Some(letter) = code.strip_prefix("Key") {
                return letter.to_ascii_lowercase();
            }
            code.strip_prefix("Digit")
                .or_else(|| code.strip_prefix("Arrow"))
                .unwrap_or(&code)
        }
    };
    name.to_owned()
}

pub fn reason(error: &str) -> String {
    let error = error.replace('`', "");
    let missing = [
        "No such interface",
        "UnknownMethod",
        "ServiceUnknown",
        "not provided by any .service",
        "portal frontend implementing org.freedesktop.portal.GlobalShortcuts was not found",
    ];
    if missing.iter().any(|m| error.contains(m)) {
        return "your desktop has no shortcuts portal".into();
    }
    error
}

type Binding = (u32, String);
static WANTED: Mutex<Vec<Binding>> = Mutex::new(Vec::new());

#[cfg(target_os = "linux")]
static SESSION: Mutex<
    Option<
        std::sync::Arc<ashpd::desktop::Session<ashpd::desktop::global_shortcuts::GlobalShortcuts>>,
    >,
> = Mutex::new(None);

#[cfg(target_os = "linux")]
static TASK: Mutex<Option<tauri::async_runtime::JoinHandle<()>>> = Mutex::new(None);

fn note_wanted(wanted: &[Binding]) -> bool {
    let mut current = super::lock(&WANTED);
    if *current == wanted {
        return false;
    }
    *current = wanted.to_vec();
    true
}

static LEADER_KEYS: Mutex<Vec<Binding>> = Mutex::new(Vec::new());
static WORKSPACE_KEYS: Mutex<Vec<Binding>> = Mutex::new(Vec::new());

/// Leader and Workspace keys share one portal session, because the portal
/// binds a session's shortcuts once and may ask the user each time.
fn combined(leader: &[Binding], workspace: &[Binding]) -> Vec<Binding> {
    let mut all: Vec<Binding> = leader.iter().chain(workspace).cloned().collect();
    all.sort();
    all.dedup_by_key(|(id, _)| *id);
    all
}

pub fn start<R: Runtime>(app: &AppHandle<R>, triggers: &[LeaderTrigger]) {
    if super::input::session() != super::input::Session::Wayland {
        return;
    }
    let mut wanted: Vec<_> = super::shortcut::bindings(triggers)
        .unwrap_or_default()
        .into_iter()
        .map(|(shortcut, trigger)| (shortcut.id(), xdg_trigger(&trigger.key)))
        .collect();
    wanted.sort();
    *super::lock(&LEADER_KEYS) = wanted;
    rebind(app);
}

/// Asks the portal for the Workspace and window keys on Wayland. Nothing is
/// bound again, and the user isn't asked again, while the keys are unchanged.
pub fn workspace_keys<R: Runtime>(app: &AppHandle<R>, keys: &[(u32, String)]) {
    if super::input::session() != super::input::Session::Wayland {
        return;
    }
    let mut wanted: Vec<_> = keys
        .iter()
        .map(|(id, chord)| (*id, xdg_trigger(chord)))
        .collect();
    wanted.sort();
    *super::lock(&WORKSPACE_KEYS) = wanted;
    rebind(app);
}

static WORKSPACE_PROBLEM: Mutex<Option<String>> = Mutex::new(None);

/// Workspace keys the portal didn't bind, or why it couldn't, for the
/// Workspace shortcut error.
pub(crate) fn workspace_problem() -> Option<String> {
    if super::lock(&WORKSPACE_KEYS).is_empty() {
        return None;
    }
    super::lock(&WORKSPACE_PROBLEM).clone()
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn note_workspace_result(bound: Result<&[String], &str>) {
    let workspace = super::lock(&WORKSPACE_KEYS).clone();
    *super::lock(&WORKSPACE_PROBLEM) = workspace_problem_for(&workspace, bound);
}

fn workspace_problem_for(workspace: &[Binding], bound: Result<&[String], &str>) -> Option<String> {
    if workspace.is_empty() {
        return None;
    }
    match bound {
        Err(reason) => Some(format!(
            "Workspace keys aren't bound: {reason}. Bind a command such as \
             `nimble workspace-switch <id>` in your desktop's keyboard settings instead."
        )),
        Ok(bound) => {
            let missing: Vec<&str> = workspace
                .iter()
                .filter(|(id, _)| !bound.contains(&id.to_string()))
                .map(|(_, trigger)| trigger.as_str())
                .collect();
            (!missing.is_empty())
                .then(|| format!("Your desktop didn't approve {}.", missing.join(", ")))
        }
    }
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn is_workspace_key(id: u32) -> bool {
    super::lock(&WORKSPACE_KEYS)
        .iter()
        .any(|(key, _)| *key == id)
}

fn rebind<R: Runtime>(app: &AppHandle<R>) {
    let wanted = combined(&super::lock(&LEADER_KEYS), &super::lock(&WORKSPACE_KEYS));
    if !note_wanted(&wanted) {
        return;
    }
    #[cfg(target_os = "linux")]
    {
        let mut task = super::lock(&TASK);
        if let Some(old) = task.take() {
            old.abort();
        }
        set_status(
            app,
            if wanted.is_empty() {
                PortalStatus::NotUsed
            } else {
                PortalStatus::Pending
            },
        );
        let app = app.clone();
        *task = Some(tauri::async_runtime::spawn(async move {
            let old = super::lock(&SESSION).take();
            if let Some(old) = old {
                let _ = old.close().await;
            }
            if wanted.is_empty() {
                return;
            }
            if let Err(error) = bind(&app, &wanted).await {
                note_workspace_result(Err(error.as_str()));
                set_status(&app, PortalStatus::Unavailable { reason: error });
            }
        }));
    }
    #[cfg(not(target_os = "linux"))]
    let _ = app;
}

#[cfg(target_os = "linux")]
async fn bind<R: Runtime>(app: &AppHandle<R>, wanted: &[Binding]) -> Result<(), String> {
    use ashpd::desktop::CreateSessionOptions;
    use ashpd::desktop::global_shortcuts::{BindShortcutsOptions, GlobalShortcuts, NewShortcut};
    use futures_util::StreamExt;
    use tauri::Manager;

    let text = |e: ashpd::Error| reason(&e.to_string());
    let connection = zbus::Connection::session()
        .await
        .map_err(|error| reason(&error.to_string()))?;
    let appimage = app.env().appimage.is_some();
    app_id::register(&connection, &app.package_info().name, appimage).await;
    let portal = GlobalShortcuts::with_connection(connection)
        .await
        .map_err(text)?;
    let session = std::sync::Arc::new(
        portal
            .create_session(CreateSessionOptions::default())
            .await
            .map_err(text)?,
    );
    *super::lock(&SESSION) = Some(session.clone());
    let path = serde_json::to_value(&*session)
        .ok()
        .and_then(|v| v.as_str().map(String::from));
    let new: Vec<_> = wanted
        .iter()
        .map(|(id, trigger)| {
            NewShortcut::new(
                id.to_string(),
                if is_workspace_key(*id) {
                    format!("Run a Nimble Workspace key ({trigger})")
                } else {
                    format!("Open a Nimble leader menu ({trigger})")
                },
            )
            .preferred_trigger(trigger.as_str())
        })
        .collect();
    let mut activated = portal.receive_activated().await.map_err(text)?;
    let bound = portal
        .bind_shortcuts(&session, &new, None, BindShortcutsOptions::default())
        .await
        .map_err(text)?
        .response()
        .map_err(text)?;
    let bound_ids: Vec<String> = bound
        .shortcuts()
        .iter()
        .map(|item| item.id().to_string())
        .collect();
    note_workspace_result(Ok(bound_ids.as_slice()));
    let all_bound = wanted.iter().all(|(id, _)| {
        bound
            .shortcuts()
            .iter()
            .any(|item| item.id() == id.to_string())
    });
    set_status(
        app,
        if all_bound {
            PortalStatus::Bound
        } else {
            PortalStatus::Unavailable {
                reason: "The desktop did not approve every shortcut.".into(),
            }
        },
    );
    while let Some(event) = activated.next().await {
        if is_current(event.session_handle().as_str(), path.as_deref())
            && let Ok(id) = event.shortcut_id().parse()
        {
            if is_workspace_key(id) {
                crate::manager::portal_key(id);
            } else {
                super::activate_shortcut(app, id);
            }
        }
    }
    Err("The desktop shortcut session ended.".into())
}

pub fn is_current(handle: &str, session: Option<&str>) -> bool {
    session.is_some_and(|path| path == handle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_workspace_key_problem_goes_once_there_are_no_keys() {
        *crate::leader::lock(&WORKSPACE_KEYS) = vec![(1, "ALT+1".into())];
        note_workspace_result(Err("your desktop has no shortcuts portal"));
        assert!(workspace_problem().is_some());
        crate::leader::lock(&WORKSPACE_KEYS).clear();
        assert_eq!(workspace_problem(), None);
    }

    #[test]
    fn a_missing_shortcuts_backend_reads_as_a_missing_portal() {
        let raw = "Portal request failed: A portal frontend implementing `org.freedesktop.portal.GlobalShortcuts` was not found";
        assert_eq!(reason(raw), "your desktop has no shortcuts portal");
        assert_eq!(
            reason("ServiceUnknown: x"),
            "your desktop has no shortcuts portal"
        );
        assert_eq!(reason("denied by `user`"), "denied by user");
    }

    #[test]
    fn only_the_current_session_s_activations_count() {
        let current = "/org/freedesktop/portal/desktop/session/1_2/nimble2";
        assert!(is_current(current, Some(current)));
        assert!(!is_current(
            "/org/freedesktop/portal/desktop/session/1_2/nimble1",
            Some(current)
        ));
        assert!(!is_current(current, None));
    }

    #[test]
    fn portal_errors_read_as_plain_text() {
        assert_eq!(
            reason(
                "org.freedesktop.DBus.Error.UnknownMethod: No such interface \
                 `org.freedesktop.portal.GlobalShortcuts` on object at path /org/freedesktop/portal/desktop"
            ),
            "your desktop has no shortcuts portal"
        );
        assert_eq!(
            reason("Portal request `BindShortcuts` was cancelled"),
            "Portal request BindShortcuts was cancelled"
        );
    }

    #[test]
    fn keys_take_their_xkbcommon_names() {
        for (key, name) in [
            ("KeyK", "k"),
            ("Digit1", "1"),
            ("Quote", "apostrophe"),
            ("Backquote", "grave"),
            ("Minus", "minus"),
            ("Equal", "equal"),
            ("BracketLeft", "bracketleft"),
            ("BracketRight", "bracketright"),
            ("Backslash", "backslash"),
            ("Semicolon", "semicolon"),
            ("Comma", "comma"),
            ("Period", "period"),
            ("Slash", "slash"),
            ("Space", "space"),
            ("Enter", "Return"),
            ("Tab", "Tab"),
            ("Escape", "Escape"),
            ("Backspace", "BackSpace"),
            ("Delete", "Delete"),
            ("Insert", "Insert"),
            ("Home", "Home"),
            ("End", "End"),
            ("PageUp", "Page_Up"),
            ("PageDown", "Page_Down"),
            ("ArrowUp", "Up"),
            ("ArrowDown", "Down"),
            ("ArrowLeft", "Left"),
            ("ArrowRight", "Right"),
            ("PrintScreen", "Print"),
            ("Pause", "Pause"),
            ("CapsLock", "Caps_Lock"),
            ("NumLock", "Num_Lock"),
            ("ScrollLock", "Scroll_Lock"),
            ("F1", "F1"),
            ("F24", "F24"),
            ("Numpad0", "KP_0"),
            ("Numpad9", "KP_9"),
            ("NumpadAdd", "KP_Add"),
            ("NumpadSubtract", "KP_Subtract"),
            ("NumpadMultiply", "KP_Multiply"),
            ("NumpadDivide", "KP_Divide"),
            ("NumpadDecimal", "KP_Decimal"),
            ("NumpadEnter", "KP_Enter"),
            ("NumpadEqual", "KP_Equal"),
            ("AudioVolumeUp", "XF86AudioRaiseVolume"),
            ("AudioVolumeDown", "XF86AudioLowerVolume"),
            ("AudioVolumeMute", "XF86AudioMute"),
            ("MediaPlay", "XF86AudioPlay"),
            ("MediaPlayPause", "XF86AudioPlay"),
            ("MediaPause", "XF86AudioPause"),
            ("MediaStop", "XF86AudioStop"),
            ("MediaTrackNext", "XF86AudioNext"),
            ("MediaTrackPrevious", "XF86AudioPrev"),
        ] {
            assert_eq!(xdg_trigger(&format!("Alt+{key}")), format!("ALT+{name}"));
            let shortcut = crate::leader::shortcut::parse(&format!("Alt+{key}")).unwrap();
            assert_eq!(
                xdg_trigger(&shortcut.to_string()),
                format!("ALT+{name}"),
                "{shortcut}"
            );
        }
    }

    #[test]
    fn shortcuts_become_xdg_triggers() {
        assert_eq!(xdg_trigger("Control+Alt+Space"), "CTRL+ALT+space");
        assert_eq!(xdg_trigger("Super+Shift+Space"), "LOGO+SHIFT+space");
        assert_eq!(xdg_trigger("Hyper+KeyK"), "CTRL+ALT+SHIFT+LOGO+k");
        assert_eq!(xdg_trigger("Control+Alt+Super+KeyK"), "CTRL+ALT+LOGO+k");
    }

    #[test]
    fn only_a_changed_shortcut_is_bound_again() {
        let first = [(1, "CTRL+ALT+space".into())];
        assert!(note_wanted(&first));
        assert!(!note_wanted(&first));
        assert!(note_wanted(&[(2, "ALT+SHIFT+space".into())]));
        assert!(note_wanted(&[]));
        assert!(!note_wanted(&[]));
    }

    #[test]
    fn workspace_keys_the_portal_refuses_are_named() {
        let workspace = [(1, "ALT+1".to_string()), (2, "ALT+2".to_string())];
        assert_eq!(workspace_problem_for(&[], Err("x")), None);
        assert_eq!(
            workspace_problem_for(&workspace, Ok(&["1".into(), "2".into()])),
            None
        );
        assert_eq!(
            workspace_problem_for(&workspace, Ok(&["1".into(), "9".into()])).as_deref(),
            Some("Your desktop didn't approve ALT+2.")
        );
        let missing =
            workspace_problem_for(&workspace, Err("your desktop has no shortcuts portal")).unwrap();
        assert!(
            missing
                .starts_with("Workspace keys aren't bound: your desktop has no shortcuts portal.")
        );
        assert!(missing.contains("`nimble workspace-switch <id>`"));
    }

    #[test]
    fn leader_and_workspace_keys_share_one_session() {
        let leader = [(3, "CTRL+ALT+space".to_string())];
        let workspace = [(1, "ALT+1".to_string()), (3, "CTRL+ALT+space".to_string())];
        assert_eq!(
            combined(&leader, &workspace),
            vec![(1, "ALT+1".into()), (3, "CTRL+ALT+space".into())]
        );
        assert_eq!(combined(&[], &[]), Vec::<Binding>::new());
        assert_eq!(xdg_trigger("shift+alt+Digit1"), "SHIFT+ALT+1");
        assert_eq!(xdg_trigger("alt+KeyJ"), "ALT+j");
    }

    #[test]
    fn the_portal_is_not_used_until_asked() {
        assert_eq!(status(), PortalStatus::NotUsed);
        assert_eq!(
            serde_json::to_value(PortalStatus::Unavailable { reason: "x".into() }).unwrap(),
            serde_json::json!({ "state": "unavailable", "reason": "x" })
        );
    }
}
