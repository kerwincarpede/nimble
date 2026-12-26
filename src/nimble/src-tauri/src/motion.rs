#[cfg(any(target_os = "macos", test))]
const EVENT: &str = "appearance://reduced-motion";

#[cfg(any(target_os = "macos", test))]
fn news(told: &std::cell::Cell<Option<bool>>, now: Option<bool>) -> Option<bool> {
    now.filter(|_| told.replace(now) != now)
}

#[tauri::command]
pub fn reduced_motion() -> Option<bool> {
    system()
}

#[cfg(target_os = "macos")]
fn system() -> Option<bool> {
    Some(objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion())
}

#[cfg(not(target_os = "macos"))]
fn system() -> Option<bool> {
    None
}

#[cfg(target_os = "macos")]
pub fn start<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    use tauri::Emitter;

    let app = app.clone();
    let told = std::cell::Cell::new(system());
    on_change(move || {
        if let Some(reduced) = news(&told, system()) {
            let _ = app.emit(EVENT, reduced);
        }
    });
}

#[cfg(target_os = "macos")]
fn on_change(changed: impl Fn() + 'static) {
    use objc2_app_kit::{NSWorkspace, NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification};

    let block = block2::RcBlock::new(
        move |_: std::ptr::NonNull<objc2_foundation::NSNotification>| changed(),
    );
    unsafe {
        NSWorkspace::sharedWorkspace()
            .notificationCenter()
            .addObserverForName_object_queue_usingBlock(
                Some(NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification),
                None,
                None,
                &block,
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn pages_hear_of_reduce_motion_only_when_it_changes() {
        let told = Cell::new(Some(false));
        let heard = [false, true, true, false].map(|now| news(&told, Some(now)));
        assert_eq!(heard, [None, Some(true), None, Some(false)]);
    }

    #[test]
    fn a_system_nimble_cannot_ask_leaves_the_pages_to_their_media_query() {
        let told = Cell::new(None);
        assert_eq!(news(&told, None), None);
        assert_eq!(reduced_motion().is_some(), cfg!(target_os = "macos"));
    }

    #[test]
    fn the_pages_listen_for_the_event_nimble_sends() {
        assert!(
            include_str!("../../src/app/motion.ts").contains(&format!("\"{EVENT}\"")),
            "{EVENT}"
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_change_of_the_display_options_is_heard_each_time() {
        use objc2_app_kit::{
            NSWorkspace, NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification,
        };
        use std::rc::Rc;

        let heard = Rc::new(Cell::new(0));
        let count = Rc::clone(&heard);
        on_change(move || count.set(count.get() + 1));
        for _ in 0..2 {
            unsafe {
                NSWorkspace::sharedWorkspace()
                    .notificationCenter()
                    .postNotificationName_object(
                        NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification,
                        None,
                    );
            }
        }
        assert_eq!(heard.get(), 2);
    }
}
