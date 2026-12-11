use std::sync::{Arc, Mutex, OnceLock};

use super::{Compositor, Refusal, Session, Support, choose, hyprland, kwin, model, sway};

pub(crate) fn session() -> Option<Session> {
    static SESSION: OnceLock<Option<Session>> = OnceLock::new();
    *SESSION.get_or_init(|| choose(|name| std::env::var(name).ok()))
}

type Connection = Result<Arc<dyn Compositor>, Refusal>;

static FOUND: Mutex<Option<Connection>> = Mutex::new(None);

fn connect(session: Session) -> Connection {
    match session {
        Session::Gnome => {
            if !crate::gnome::ready() {
                return Err(Refusal::Unreachable(crate::gnome::EXTENSION_OFF.into()));
            }
            crate::gnome::client::Shell::shared()
                .map(|shell| shell as Arc<dyn Compositor>)
                .map_err(Refusal::Unreachable)
        }
        Session::Sway => sway::connect(),
        Session::Kde => kwin::connect(),
        Session::Hyprland => hyprland::connect(),
    }
}

pub(crate) fn connection() -> Option<Connection> {
    let session = session()?;
    if session == Session::Gnome {
        return Some(connect(session));
    }
    let mut found = FOUND.lock().unwrap_or_else(|p| p.into_inner());
    Some(found.get_or_insert_with(|| connect(session)).clone())
}

pub(crate) fn reconnect() -> Option<Connection> {
    let last = connection()?;
    if !matches!(last, Err(Refusal::Unreachable(_))) {
        return Some(last);
    }
    let next = connect(session()?);
    *FOUND.lock().unwrap_or_else(|p| p.into_inner()) = Some(next.clone());
    Some(next)
}

pub(crate) fn stop() {
    if let Some(Ok(compositor)) = FOUND.lock().unwrap_or_else(|p| p.into_inner()).as_ref() {
        compositor.leave();
    }
}

pub(crate) fn compositor() -> Option<Arc<dyn Compositor>> {
    connection()?.ok()
}

pub(crate) fn ready() -> bool {
    match session() {
        Some(Session::Gnome) => crate::gnome::ready(),
        Some(_) => connection().is_some_and(|found| found.is_ok()),
        None => false,
    }
}

pub(crate) fn manages() -> bool {
    match session() {
        Some(Session::Gnome) => crate::gnome::ready(),
        Some(_) => !matches!(connection(), Some(Err(Refusal::Unsupported(_)))),
        None => false,
    }
}

pub(crate) fn support() -> Option<Support> {
    let session = session().filter(|session| *session != Session::Gnome)?;
    let reason = connection()?
        .err()
        .map(|refusal| refusal.reason().to_owned());
    Some(Support {
        code: session.code(),
        name: session.name(),
        ready: reason.is_none(),
        reason,
    })
}

pub(crate) fn session_stamp(server: i32) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::hash::DefaultHasher::new();
    std::fs::read_to_string("/proc/sys/kernel/random/boot_id")
        .unwrap_or_default()
        .hash(&mut hasher);
    (server, model::process_start(server)).hash(&mut hasher);
    hasher.finish()
}
