//! The macOS menu bar's **Automatically hide and show the menu bar** setting.
//! Nimble hides the menu bar only when asked, and remembers what the setting
//! was so it can put it back. macOS keeps the setting as two preferences and
//! follows a change once it is announced, so this needs no permission.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const BEFORE_FILE: &str = "menu-bar-before.json";
const REFUSED: &str =
    "macOS didn't change the menu bar. Set it in System Settings, under Menu Bar.";

/// The two preferences. `None` means macOS uses its default, which is off.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct Setting {
    hides: Option<bool>,
    shows_in_full_screen: Option<bool>,
}

impl Setting {
    const ALWAYS_HIDDEN: Self = Self {
        hides: Some(true),
        shows_in_full_screen: Some(false),
    };

    /// Whether this is **Always**, which hides the menu bar in full screen too.
    fn always_hides(self) -> bool {
        self.hides == Some(true) && self.shows_in_full_screen != Some(true)
    }
}

trait Preferences {
    fn read(&self) -> Setting;
    fn write(&self, setting: Setting);
}

fn before_file(data: &Path) -> PathBuf {
    data.join(BEFORE_FILE)
}

fn hide_in(preferences: &impl Preferences, data: &Path) -> Result<(), String> {
    let before = preferences.read();
    if before.always_hides() {
        return Ok(());
    }
    let bytes = serde_json::to_vec(&before).map_err(|e| e.to_string())?;
    crate::runtime::config::write_atomic(&before_file(data), &bytes).map_err(|e| e.to_string())?;
    preferences.write(Setting::ALWAYS_HIDDEN);
    if preferences.read().always_hides() {
        return Ok(());
    }
    let _ = std::fs::remove_file(before_file(data));
    Err(REFUSED.into())
}

fn show_in(preferences: &impl Preferences, data: &Path) -> Result<(), String> {
    let Some(before) = remembered(data) else {
        return Ok(());
    };
    // Someone who has since changed it in System Settings keeps their choice.
    if preferences.read().always_hides() {
        preferences.write(before);
        if preferences.read().always_hides() {
            return Err(REFUSED.into());
        }
    }
    let _ = std::fs::remove_file(before_file(data));
    Ok(())
}

fn remembered(data: &Path) -> Option<Setting> {
    let bytes = std::fs::read(before_file(data)).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn hidden_by_nimble_in(preferences: &impl Preferences, data: &Path) -> bool {
    remembered(data).is_some() && preferences.read().always_hides()
}

#[cfg(target_os = "macos")]
mod system {
    use super::{Preferences, Setting};
    use core_foundation::base::{CFTypeRef, TCFType};
    use core_foundation::boolean::CFBoolean;
    use core_foundation::string::{CFString, CFStringRef};
    use std::ffi::c_void;
    use std::ptr;

    const HIDES: &str = "_HIHideMenuBar";
    const SHOWS_IN_FULL_SCREEN: &str = "AppleMenuBarVisibleInFullscreen";
    const CHANGED: &str = "AppleInterfaceMenuBarHidingChangedNotification";

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        static kCFPreferencesAnyApplication: CFStringRef;
        static kCFPreferencesCurrentUser: CFStringRef;
        static kCFPreferencesAnyHost: CFStringRef;
        fn CFPreferencesAppSynchronize(application: CFStringRef) -> u8;
        fn CFPreferencesGetAppBooleanValue(
            key: CFStringRef,
            application: CFStringRef,
            exists: *mut u8,
        ) -> u8;
        fn CFPreferencesSetValue(
            key: CFStringRef,
            value: CFTypeRef,
            application: CFStringRef,
            user: CFStringRef,
            host: CFStringRef,
        );
        fn CFPreferencesSynchronize(
            application: CFStringRef,
            user: CFStringRef,
            host: CFStringRef,
        ) -> u8;
        fn CFNotificationCenterGetDistributedCenter() -> *const c_void;
        fn CFNotificationCenterPostNotification(
            center: *const c_void,
            name: CFStringRef,
            object: *const c_void,
            user_info: *const c_void,
            deliver_immediately: u8,
        );
    }

    pub(super) struct GlobalPreferences;

    fn read(key: &str) -> Option<bool> {
        let key = CFString::new(key);
        let mut exists = 0;
        let value = unsafe {
            CFPreferencesGetAppBooleanValue(
                key.as_concrete_TypeRef(),
                kCFPreferencesAnyApplication,
                &raw mut exists,
            )
        };
        (exists != 0).then_some(value != 0)
    }

    fn write(key: &str, value: Option<bool>) {
        let key = CFString::new(key);
        let value = value.map(CFBoolean::from);
        unsafe {
            CFPreferencesSetValue(
                key.as_concrete_TypeRef(),
                value.as_ref().map_or(ptr::null(), TCFType::as_CFTypeRef),
                kCFPreferencesAnyApplication,
                kCFPreferencesCurrentUser,
                kCFPreferencesAnyHost,
            );
        }
    }

    impl Preferences for GlobalPreferences {
        fn read(&self) -> Setting {
            unsafe { CFPreferencesAppSynchronize(kCFPreferencesAnyApplication) };
            Setting {
                hides: read(HIDES),
                shows_in_full_screen: read(SHOWS_IN_FULL_SCREEN),
            }
        }

        fn write(&self, setting: Setting) {
            write(HIDES, setting.hides);
            write(SHOWS_IN_FULL_SCREEN, setting.shows_in_full_screen);
            let changed = CFString::new(CHANGED);
            unsafe {
                CFPreferencesSynchronize(
                    kCFPreferencesAnyApplication,
                    kCFPreferencesCurrentUser,
                    kCFPreferencesAnyHost,
                );
                CFNotificationCenterPostNotification(
                    CFNotificationCenterGetDistributedCenter(),
                    changed.as_concrete_TypeRef(),
                    ptr::null(),
                    ptr::null(),
                    1,
                );
            }
        }
    }
}

/// Whether macOS hides the menu bar everywhere until the pointer asks for it.
#[cfg(target_os = "macos")]
pub(super) fn always_hides() -> bool {
    system::GlobalPreferences.read().always_hides()
}

/// Whether the menu bar is hidden because Nimble hid it.
#[cfg(target_os = "macos")]
pub(super) fn hidden_by_nimble(data: &Path) -> bool {
    hidden_by_nimble_in(&system::GlobalPreferences, data)
}

/// Hides the menu bar, or puts back the setting from before Nimble hid it.
#[cfg(target_os = "macos")]
pub(super) fn set_hidden(hidden: bool, data: &Path) -> Result<(), String> {
    if hidden {
        hide_in(&system::GlobalPreferences, data)
    } else {
        show_in(&system::GlobalPreferences, data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[derive(Default)]
    struct Fake {
        setting: Cell<Setting>,
        managed: bool,
    }

    impl Fake {
        fn with(hides: Option<bool>, shows_in_full_screen: Option<bool>) -> Self {
            Self {
                setting: Cell::new(Setting {
                    hides,
                    shows_in_full_screen,
                }),
                managed: false,
            }
        }
    }

    impl Preferences for Fake {
        fn read(&self) -> Setting {
            self.setting.get()
        }

        fn write(&self, setting: Setting) {
            if !self.managed {
                self.setting.set(setting);
            }
        }
    }

    #[test]
    fn hiding_then_showing_puts_back_each_earlier_setting() {
        for (hides, full_screen) in [
            (None, None),
            (Some(false), Some(true)),
            (Some(true), Some(true)),
        ] {
            let data = tempfile::tempdir().unwrap();
            let mac = Fake::with(hides, full_screen);
            let before = mac.read();
            hide_in(&mac, data.path()).unwrap();
            assert!(mac.read().always_hides());
            assert!(hidden_by_nimble_in(&mac, data.path()));
            hide_in(&mac, data.path()).unwrap();
            show_in(&mac, data.path()).unwrap();
            assert_eq!(mac.read(), before);
            assert!(!hidden_by_nimble_in(&mac, data.path()));
        }
    }

    #[test]
    fn a_menu_bar_the_user_hid_is_never_shown_by_nimble() {
        let data = tempfile::tempdir().unwrap();
        let mac = Fake::with(Some(true), None);
        hide_in(&mac, data.path()).unwrap();
        assert!(!hidden_by_nimble_in(&mac, data.path()));
        show_in(&mac, data.path()).unwrap();
        assert!(mac.read().always_hides());
    }

    #[test]
    fn a_change_made_in_system_settings_since_is_kept() {
        let data = tempfile::tempdir().unwrap();
        let mac = Fake::with(None, None);
        hide_in(&mac, data.path()).unwrap();
        let chosen = Setting {
            hides: Some(false),
            shows_in_full_screen: Some(true),
        };
        mac.write(chosen);
        assert!(!hidden_by_nimble_in(&mac, data.path()));
        show_in(&mac, data.path()).unwrap();
        assert_eq!(mac.read(), chosen);
    }

    #[test]
    fn a_setting_that_does_not_change_is_an_error_and_nothing_is_remembered() {
        let data = tempfile::tempdir().unwrap();
        let mac = Fake {
            managed: true,
            ..Fake::default()
        };
        assert!(hide_in(&mac, data.path()).is_err());
        assert!(!before_file(data.path()).exists());
    }

    /// Changes this Mac's own menu bar for a moment, then puts it back.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "changes this Mac's menu bar for a moment"]
    fn the_real_menu_bar_hides_and_comes_back() {
        struct PutBack(Setting);
        impl Drop for PutBack {
            fn drop(&mut self) {
                system::GlobalPreferences.write(self.0);
            }
        }
        let mac = system::GlobalPreferences;
        let _put_back = PutBack(mac.read());
        let data = tempfile::tempdir().unwrap();
        let shown = Setting {
            hides: None,
            shows_in_full_screen: None,
        };
        mac.write(shown);
        assert_eq!(mac.read(), shown);
        set_hidden(true, data.path()).unwrap();
        assert!(always_hides() && hidden_by_nimble(data.path()));
        set_hidden(false, data.path()).unwrap();
        assert_eq!(mac.read(), shown);
    }
}
