//! The system's own swipes, or three-finger drag, that also fire with a
//! swipe Nimble runs. Nimble reads touches without taking them from the
//! system, so **Mouse and trackpad** names each one to turn off.

use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

use super::gestures::{Gestures, Trigger};
use crate::runtime::action::Platform;

/// How long a reading of the system's settings stands.
const FRESH: Duration = Duration::from_secs(10);

const THREE_SIDEWAYS: [Trigger; 2] = [Trigger::Swipe3Left, Trigger::Swipe3Right];
const THREE_UP_DOWN: [Trigger; 2] = [Trigger::Swipe3Up, Trigger::Swipe3Down];
const FOUR_SIDEWAYS: [Trigger; 2] = [Trigger::Swipe4Left, Trigger::Swipe4Right];
const FOUR_UP_DOWN: [Trigger; 2] = [Trigger::Swipe4Up, Trigger::Swipe4Down];
const THREE_ANY: [Trigger; 4] = [
    Trigger::Swipe3Left,
    Trigger::Swipe3Right,
    Trigger::Swipe3Up,
    Trigger::Swipe3Down,
];

/// A system gesture that is on, and the swipes it shares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SystemGesture {
    pub name: &'static str,
    pub swipes: &'static [Trigger],
    pub keeps: bool,
}

#[must_use]
pub(crate) fn kept_of(system: &[SystemGesture]) -> Vec<Trigger> {
    system
        .iter()
        .filter(|gesture| gesture.keeps)
        .flat_map(|gesture| gesture.swipes)
        .copied()
        .collect()
}

/// The system gestures that fire with a swipe Nimble has bound.
#[must_use]
pub(crate) fn clashing(system: &[SystemGesture], gestures: &Gestures) -> Vec<&'static str> {
    system
        .iter()
        .filter(|gesture| {
            !gesture.keeps
                && gesture
                    .swipes
                    .iter()
                    .any(|&swipe| gestures.swipe(swipe).is_some())
        })
        .map(|gesture| gesture.name)
        .collect()
}

/// The Mac's trackpad gestures from its settings. A setting never changed
/// is read as the Mac's default.
#[cfg_attr(not(any(test, target_os = "macos")), allow(dead_code))]
pub(crate) fn mac_gestures(read: impl Fn(&str) -> Option<i64>) -> Vec<SystemGesture> {
    let mut on = Vec::new();
    if read("TrackpadThreeFingerDrag").unwrap_or(0) != 0 {
        on.push(SystemGesture {
            name: "three-finger drag",
            swipes: &THREE_ANY,
            keeps: false,
        });
    }
    let gestures: [(&str, i64, &'static str, &'static [Trigger]); 4] = [
        (
            "TrackpadThreeFingerHorizSwipeGesture",
            2,
            "three-finger swipe between full-screen apps",
            &THREE_SIDEWAYS,
        ),
        (
            "TrackpadThreeFingerVertSwipeGesture",
            2,
            "three-finger Mission Control and App Exposé",
            &THREE_UP_DOWN,
        ),
        (
            "TrackpadFourFingerHorizSwipeGesture",
            2,
            "four-finger swipe between full-screen apps",
            &FOUR_SIDEWAYS,
        ),
        (
            "TrackpadFourFingerVertSwipeGesture",
            2,
            "four-finger Mission Control and App Exposé",
            &FOUR_UP_DOWN,
        ),
    ];
    for (key, default, name, swipes) in gestures {
        if read(key).unwrap_or(default) == 2 {
            on.push(SystemGesture {
                name,
                swipes,
                keeps: matches!(swipes, [Trigger::Swipe3Up | Trigger::Swipe4Up, ..]),
            });
        }
    }
    on
}

/// Windows' precision touchpad swipes, which are on unless set to nothing.
#[cfg_attr(not(any(test, windows)), allow(dead_code))]
pub(crate) fn windows_gestures(read: impl Fn(&str) -> Option<u32>) -> Vec<SystemGesture> {
    let mut on = Vec::new();
    if read("ThreeFingerSlideEnabled").unwrap_or(1) != 0 {
        on.push(SystemGesture {
            name: "Windows' three-finger swipes",
            swipes: &THREE_ANY,
            keeps: false,
        });
    }
    if read("FourFingerSlideEnabled").unwrap_or(1) != 0 {
        on.push(SystemGesture {
            name: "Windows' four-finger swipes",
            swipes: &[
                Trigger::Swipe4Left,
                Trigger::Swipe4Right,
                Trigger::Swipe4Up,
                Trigger::Swipe4Down,
            ],
            keeps: false,
        });
    }
    on
}

/// GNOME Shell swipes three fingers on X11 too; other X11 desktops leave
/// swipes to apps.
#[cfg_attr(not(any(test, target_os = "linux")), allow(dead_code))]
pub(crate) fn linux_gestures(desktop: &str) -> Vec<SystemGesture> {
    if desktop
        .split(':')
        .any(|name| name.eq_ignore_ascii_case("gnome"))
    {
        vec![SystemGesture {
            name: "GNOME's three-finger swipes",
            swipes: &THREE_ANY,
            keeps: false,
        }]
    } else {
        Vec::new()
    }
}

#[cfg(target_os = "macos")]
fn system() -> Vec<SystemGesture> {
    use core_foundation::{
        base::{CFType, CFTypeRef, TCFType},
        boolean::CFBoolean,
        number::CFNumber,
        string::{CFString, CFStringRef},
    };

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFPreferencesAppSynchronize(application: CFStringRef) -> u8;
        fn CFPreferencesCopyAppValue(key: CFStringRef, application: CFStringRef) -> CFTypeRef;
    }

    // The built-in trackpad's domain, then a Magic Trackpad's.
    let domains = [
        CFString::from_static_string("com.apple.AppleMultitouchTrackpad"),
        CFString::from_static_string("com.apple.driver.AppleBluetoothMultitouch.trackpad"),
    ];
    for domain in &domains {
        unsafe { CFPreferencesAppSynchronize(domain.as_concrete_TypeRef()) };
    }
    mac_gestures(|key| {
        let key = CFString::new(key);
        domains.iter().find_map(|domain| {
            let value = unsafe {
                CFPreferencesCopyAppValue(key.as_concrete_TypeRef(), domain.as_concrete_TypeRef())
            };
            if value.is_null() {
                return None;
            }
            let value = unsafe { CFType::wrap_under_create_rule(value) };
            if let Some(flag) = value.downcast::<CFBoolean>() {
                return Some(i64::from(bool::from(flag)));
            }
            value.downcast::<CFNumber>()?.to_i64()
        })
    })
}

#[cfg(windows)]
fn system() -> Vec<SystemGesture> {
    use windows::{
        Win32::{
            Foundation::ERROR_SUCCESS,
            System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
        },
        core::{HSTRING, w},
    };

    windows_gestures(|name| {
        let mut value = 0_u32;
        let mut size = size_of::<u32>() as u32;
        let name = HSTRING::from(name);
        let result = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                w!("Software\\Microsoft\\Windows\\CurrentVersion\\PrecisionTouchPad"),
                &name,
                RRF_RT_REG_DWORD,
                None,
                Some((&raw mut value).cast()),
                Some(&mut size),
            )
        };
        (result == ERROR_SUCCESS).then_some(value)
    })
}

#[cfg(target_os = "linux")]
fn system() -> Vec<SystemGesture> {
    linux_gestures(&std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default())
}

#[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
fn system() -> Vec<SystemGesture> {
    Vec::new()
}

static READ: Mutex<Option<(Instant, Vec<SystemGesture>)>> = Mutex::new(None);

/// The system gestures that fire with a bound swipe while swipes are on,
/// for **Mouse and trackpad**.
pub(crate) fn clashes(config: &super::TilingConfig) -> Vec<&'static str> {
    // A system that can't read swipes has none to clash.
    if !config.pointer.swipes || super::pointer::swipes_unavailable().is_some() {
        return Vec::new();
    }
    let gestures = Gestures::new(&config.gestures, Platform::current());
    with_system(|system| clashing(system, &gestures))
}

pub(crate) fn kept(config: &super::TilingConfig) -> Vec<&'static str> {
    if !config.pointer.swipes || super::pointer::swipes_unavailable().is_some() {
        return Vec::new();
    }
    with_system(kept_of)
        .into_iter()
        .filter_map(Trigger::name)
        .collect()
}

#[cfg_attr(not(any(target_os = "macos", target_os = "linux")), allow(dead_code))]
pub(crate) fn keeps(trigger: Trigger) -> bool {
    with_system(|system| kept_of(system).contains(&trigger))
}

fn with_system<T: Default>(ask: impl FnOnce(&[SystemGesture]) -> T) -> T {
    let mut read = READ
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let now = Instant::now();
    if read
        .as_ref()
        .is_none_or(|(at, _)| now.saturating_duration_since(*at) > FRESH)
    {
        *read = Some((now, system()));
    }
    read.as_ref()
        .map(|(_, system)| ask(system))
        .unwrap_or_default()
}

#[cfg(test)]
pub(crate) fn assume_system_gestures(gestures: Vec<SystemGesture>) {
    let later = Instant::now() + Duration::from_secs(3600);
    *READ
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some((later, gestures));
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    #[test]
    fn a_mac_with_its_default_gestures_names_each_swipe_that_also_fires() {
        let gestures = Gestures::new(&BTreeMap::new(), Platform::Macos);
        let system = mac_gestures(|_| None);
        assert_eq!(
            clashing(&system, &gestures),
            [
                "three-finger swipe between full-screen apps",
                "four-finger swipe between full-screen apps",
            ]
        );
    }

    #[test]
    fn mission_control_keeps_the_swipes_up_and_down_it_uses() {
        let four = mac_gestures(|key| {
            Some(if key == "TrackpadFourFingerVertSwipeGesture" {
                2
            } else {
                0
            })
        });
        assert_eq!(kept_of(&four), [Trigger::Swipe4Up, Trigger::Swipe4Down]);
        assert_eq!(kept_of(&mac_gestures(|_| None)).len(), 4);
        assert!(kept_of(&mac_gestures(|_| Some(0))).is_empty());
        assert!(kept_of(&windows_gestures(|_| None)).is_empty());
        assert!(kept_of(&linux_gestures("GNOME")).is_empty());
    }

    #[test]
    fn three_finger_drag_and_turned_off_gestures_follow_the_mac_settings() {
        let system = mac_gestures(|key| {
            Some(match key {
                "TrackpadThreeFingerDrag" => 1,
                _ => 0,
            })
        });
        let gestures = Gestures::new(&BTreeMap::new(), Platform::Macos);
        assert_eq!(clashing(&system, &gestures), ["three-finger drag"]);
        let quiet = Gestures::new(
            &[("Swipe3Left", "off"), ("Swipe3Right", "off")]
                .into_iter()
                .map(|(key, value)| (key.to_owned(), value.into()))
                .collect(),
            Platform::Macos,
        );
        assert!(clashing(&system, &quiet).is_empty());
    }

    #[test]
    fn windows_and_gnome_name_their_own_swipes() {
        let gestures = Gestures::new(&BTreeMap::new(), Platform::Windows);
        assert_eq!(
            clashing(
                &windows_gestures(|name| (name == "FourFingerSlideEnabled").then_some(0)),
                &gestures
            ),
            ["Windows' three-finger swipes"]
        );
        let linux = Gestures::new(&BTreeMap::new(), Platform::Linux);
        assert_eq!(
            clashing(&linux_gestures("ubuntu:GNOME"), &linux),
            ["GNOME's three-finger swipes"]
        );
        assert!(clashing(&linux_gestures("XFCE"), &linux).is_empty());
    }
}
