//! Keeps Nimble a background app on macOS: no Dock icon, no place in the app
//! switcher, and ⌘Q closes the window instead of quitting. Quit Nimble from
//! the menu bar icon or with `nimble quit`.

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Manager as _, Runtime};

/// The ⌘Q item. It closes the main window, as the close button does.
pub const CLOSE_ID: &str = "nimble-close-window";

pub fn stay_in_background<R: Runtime>(app: &mut tauri::App<R>) {
    app.set_activation_policy(tauri::ActivationPolicy::Accessory);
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
        if closes_window(event.id().as_ref()) {
            close_window(app);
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
            &[About, Separator, Hide, HideOthers, Separator, CloseNimble],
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
