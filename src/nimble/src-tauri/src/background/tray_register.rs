use std::time::Duration;

const WAITS: [Duration; 5] = [
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(4),
    Duration::from_secs(8),
    Duration::from_secs(15),
];

fn registers(
    mut registered: impl FnMut() -> bool,
    mut register: impl FnMut(),
    mut sleep: impl FnMut(Duration),
) -> bool {
    for wait in WAITS {
        sleep(wait);
        if registered() {
            return true;
        }
        register();
    }
    sleep(WAITS[0]);
    registered()
}

#[cfg(windows)]
mod icon {
    use tauri::{AppHandle, Runtime};
    use windows::{
        Win32::{
            Foundation::{HWND, LPARAM, WPARAM},
            UI::{
                Shell::{
                    NIM_DELETE, NIM_MODIFY, NOTIFY_ICON_MESSAGE, NOTIFYICONDATAW, Shell_NotifyIconW,
                },
                WindowsAndMessaging::{PostMessageW, RegisterWindowMessageW},
            },
        },
        core::w,
    };

    #[derive(Clone, Copy)]
    pub(super) struct Icon(isize);

    impl Icon {
        pub(super) fn find<R: Runtime>(app: &AppHandle<R>) -> Option<Self> {
            app.tray_by_id(super::super::tray_menu::TRAY_ID)?
                .with_inner_tray_icon(|icon| icon.window_handle() as isize)
                .ok()
                .map(Self)
        }

        fn window(self) -> HWND {
            HWND(self.0 as _)
        }

        fn tell(self, message: NOTIFY_ICON_MESSAGE) -> bool {
            (1..=4).any(|id| {
                let icon = NOTIFYICONDATAW {
                    cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: self.window(),
                    uID: id,
                    ..Default::default()
                };
                unsafe { Shell_NotifyIconW(message, &icon) }.as_bool()
            })
        }

        pub(super) fn registered(self) -> bool {
            self.tell(NIM_MODIFY)
        }

        #[cfg_attr(not(feature = "desktop-tests"), allow(dead_code))]
        pub(super) fn lose(self) -> bool {
            self.tell(NIM_DELETE)
        }

        pub(super) fn register(self) {
            let _ = unsafe {
                PostMessageW(
                    Some(self.window()),
                    RegisterWindowMessageW(w!("TaskbarCreated")),
                    WPARAM(0),
                    LPARAM(0),
                )
            };
        }
    }
}

#[cfg(windows)]
pub(super) fn start<R: tauri::Runtime>(app: &tauri::AppHandle<R>, hidden: bool) {
    let app = app.clone();
    std::thread::spawn(move || {
        let found = icon::Icon::find(&app).is_some_and(|icon| {
            registers(|| icon.registered(), || icon.register(), std::thread::sleep)
        });
        if found {
            return;
        }
        eprintln!("Windows did not add Nimble's icon to the notification area.");
        if hidden {
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || {
                if !crate::main_window::was_opened() {
                    crate::main_window::show(&handle);
                }
            });
        }
    });
}

#[cfg(all(windows, feature = "desktop-tests"))]
pub(crate) fn probe_registered(app: &tauri::AppHandle) -> bool {
    icon::Icon::find(app).is_some_and(icon::Icon::registered)
}

#[cfg(all(windows, feature = "desktop-tests"))]
pub(crate) fn probe_lose(app: &tauri::AppHandle) -> bool {
    let lost = icon::Icon::find(app).is_some_and(|icon| icon.lose() && !icon.registered());
    start(app, false);
    lost
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn attempts(added_after: usize) -> (bool, usize, Duration) {
        let registered = Cell::new(0);
        let waited = Cell::new(Duration::ZERO);
        let found = registers(
            || registered.get() >= added_after,
            || registered.set(registered.get() + 1),
            |time| waited.set(waited.get() + time),
        );
        (found, registered.get(), waited.get())
    }

    #[test]
    fn an_icon_that_is_there_is_left_alone() {
        assert_eq!(attempts(0), (true, 0, WAITS[0]));
    }

    #[test]
    fn an_icon_windows_refused_is_added_again() {
        assert_eq!(attempts(1), (true, 1, WAITS[0] + WAITS[1]));
        assert!(attempts(WAITS.len()).0);
    }

    #[test]
    fn a_taskbar_that_never_answers_ends_the_attempts() {
        let (found, tries, waited) = attempts(usize::MAX);
        assert!(!found);
        assert_eq!(tries, WAITS.len());
        assert_eq!(waited, WAITS.iter().sum::<Duration>() + WAITS[0]);
    }
}
