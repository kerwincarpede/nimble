use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use super::model::Window;
use crate::{runtime::action::AppId, tiling::Observed};

const LOOK_AGAIN: Duration = Duration::from_secs(30);

type Names = (String, String);

struct Found {
    entry: Option<String>,
    at: Instant,
}

static FOUND: Mutex<Option<HashMap<Names, Found>>> = Mutex::new(None);

pub(crate) fn entry_id(window: &Window) -> Option<String> {
    let names = (window.app_id.clone(), window.wm_class.clone());
    let mut found = FOUND.lock().unwrap_or_else(|p| p.into_inner());
    let found = found.get_or_insert_default();
    if let Some(known) = found.get(&names)
        && (known.entry.is_some() || known.at.elapsed() < LOOK_AGAIN)
    {
        return known.entry.clone();
    }
    let entry = crate::workspace::desktop_entry_named(&[&names.0, &names.1]);
    found.insert(
        names,
        Found {
            entry: entry.clone(),
            at: Instant::now(),
        },
    );
    entry
}

pub(crate) fn observed(window: &Window) -> Observed {
    with_entry(window, entry_id(window))
}

fn with_entry(window: &Window, entry: Option<String>) -> Observed {
    let mut observed = window.observed();
    if let Some(id) = entry.map(|id| AppId::DesktopId { id })
        && !observed.app_ids.contains(&id)
    {
        observed.app_ids.insert(0, id);
    }
    observed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_is_known_by_its_desktop_entry_and_its_own_name() {
        let window = Window {
            app_id: "code-oss".into(),
            ..Window::default()
        };
        let id = |id: &str| AppId::DesktopId { id: id.into() };
        assert_eq!(
            with_entry(&window, Some("code".into())).app_ids,
            [id("code"), id("code-oss")]
        );
        assert_eq!(
            with_entry(&window, Some("code-oss".into())).app_ids,
            [id("code-oss")]
        );
        assert_eq!(with_entry(&window, None).app_ids, [id("code-oss")]);
    }
}
