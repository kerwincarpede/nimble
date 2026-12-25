//! Keeps Nimble a background app on macOS. It has a Dock icon and a place in
//! the app switcher only while its window is open, and ⌘Q closes the window
//! instead of quitting. Quit Nimble from the menu bar icon, the app menu's
//! Quit item, which has no key, or with `nimble quit`.

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Manager as _, Runtime};

/// The ⌘Q item. It closes the main window, as the close button does.
pub const CLOSE_ID: &str = "nimble-close-window";
/// Quit in the app menu, with no key so it is never pressed by accident.
pub const QUIT_ID: &str = "nimble-quit";

/// macOS lists only apps with a Dock icon in ⌘Tab, so Nimble takes one while
/// its window is open and gives it up when the window closes.
pub fn policy(window_open: bool) -> tauri::ActivationPolicy {
    if window_open {
        tauri::ActivationPolicy::Regular
    } else {
        tauri::ActivationPolicy::Accessory
    }
}

pub fn follow_main_window<R: Runtime>(app: &AppHandle<R>, open: bool) {
    let _ = app.set_activation_policy(policy(open));
}

pub fn launch_in_background<R: Runtime>(app: &mut tauri::App<R>) {
    app.set_activation_policy(policy(false));
}

pub fn stay_in_background<R: Runtime>(app: &mut tauri::App<R>) {
    let args: Vec<String> = std::env::args().collect();
    let open = !super::opens_leader(&args)
        && app
            .get_webview_window(super::MAIN)
            .is_some_and(|window| window.is_visible().unwrap_or(false));
    app.set_activation_policy(policy(open));
    let handle = app.handle().clone();
    match menu(&handle) {
        Ok(menu) => {
            if let Err(error) = handle.set_menu(menu) {
                eprintln!("Nimble could not set its menu: {error}");
            }
        }
        Err(error) => eprintln!("Nimble could not build its menu: {error}"),
    }
    handle.on_menu_event(|app, event| {
        let id = event.id().as_ref();
        if closes_window(id) {
            close_window(app);
        } else if id == QUIT_ID {
            super::quit(app);
        }
    });
}

pub fn closes_window(id: &str) -> bool {
    id == CLOSE_ID
}

fn close_window<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window(super::MAIN) {
        let _ = crate::main_window::put_away(&window);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Entry {
    About,
    Separator,
    Hide,
    HideOthers,
    /// ⌘Q, which closes the main window.
    CloseNimble,
    /// Quits, with no key.
    Quit,
    CloseWindow,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    Minimize,
    Fullscreen,
}

const CLOSE_KEY: &str = "CmdOrCtrl+Q";

/// Tauri's default macOS menu with Quit swapped for an item that only closes
/// the window, so the editing keys still work and ⌘Q can't stop Nimble. An
/// empty title is the app menu, named after Nimble.
const LAYOUT: &[(&str, &[Entry])] = {
    use Entry::*;
    &[
        (
            "",
            &[
                About,
                Separator,
                Hide,
                HideOthers,
                Separator,
                CloseNimble,
                Quit,
            ],
        ),
        ("File", &[CloseWindow]),
        (
            "Edit",
            &[Undo, Redo, Separator, Cut, Copy, Paste, SelectAll],
        ),
        ("Window", &[Minimize, Fullscreen]),
    ]
};

fn item<R: Runtime>(
    app: &AppHandle<R>,
    entry: Entry,
) -> tauri::Result<Box<dyn tauri::menu::IsMenuItem<R>>> {
    Ok(match entry {
        Entry::About => Box::new(PredefinedMenuItem::about(app, None, None)?),
        Entry::Separator => Box::new(PredefinedMenuItem::separator(app)?),
        Entry::Hide => Box::new(PredefinedMenuItem::hide(app, None)?),
        Entry::HideOthers => Box::new(PredefinedMenuItem::hide_others(app, None)?),
        Entry::CloseNimble => Box::new(MenuItem::with_id(
            app,
            CLOSE_ID,
            "Close Nimble",
            true,
            Some(CLOSE_KEY),
        )?),
        Entry::Quit => Box::new(MenuItem::with_id(
            app,
            QUIT_ID,
            "Quit Nimble",
            true,
            None::<&str>,
        )?),
        Entry::CloseWindow => Box::new(PredefinedMenuItem::close_window(app, None)?),
        Entry::Undo => Box::new(PredefinedMenuItem::undo(app, None)?),
        Entry::Redo => Box::new(PredefinedMenuItem::redo(app, None)?),
        Entry::Cut => Box::new(PredefinedMenuItem::cut(app, None)?),
        Entry::Copy => Box::new(PredefinedMenuItem::copy(app, None)?),
        Entry::Paste => Box::new(PredefinedMenuItem::paste(app, None)?),
        Entry::SelectAll => Box::new(PredefinedMenuItem::select_all(app, None)?),
        Entry::Minimize => Box::new(PredefinedMenuItem::minimize(app, None)?),
        Entry::Fullscreen => Box::new(PredefinedMenuItem::fullscreen(app, None)?),
    })
}

fn menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let menu = Menu::new(app)?;
    for (title, entries) in LAYOUT {
        let title = if title.is_empty() {
            app.package_info().name.clone()
        } else {
            (*title).to_owned()
        };
        let items = entries
            .iter()
            .map(|entry| item(app, *entry))
            .collect::<tauri::Result<Vec<_>>>()?;
        let refs: Vec<&dyn tauri::menu::IsMenuItem<R>> = items.iter().map(|i| i.as_ref()).collect();
        menu.append(&Submenu::with_items(app, title, true, &refs)?)?;
    }
    Ok(menu)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_q_closes_the_window_and_nothing_else_quits() {
        let entries: Vec<Entry> = LAYOUT
            .iter()
            .flat_map(|(_, entries)| entries.iter().copied())
            .collect();
        assert_eq!(
            entries.iter().filter(|e| **e == Entry::CloseNimble).count(),
            1
        );
        assert_eq!(CLOSE_KEY, "CmdOrCtrl+Q");
        assert!(closes_window(CLOSE_ID));
        assert!(!closes_window("quit"));
    }

    #[test]
    fn nimble_is_in_the_app_switcher_only_while_its_window_is_open() {
        assert!(matches!(policy(true), tauri::ActivationPolicy::Regular));
        assert!(matches!(policy(false), tauri::ActivationPolicy::Accessory));
    }

    #[test]
    fn the_editing_keys_stay_in_the_menu() {
        let edit = LAYOUT.iter().find(|(title, _)| *title == "Edit").unwrap().1;
        for entry in [
            Entry::Undo,
            Entry::Cut,
            Entry::Copy,
            Entry::Paste,
            Entry::SelectAll,
        ] {
            assert!(edit.contains(&entry), "{entry:?} is missing");
        }
    }
}
