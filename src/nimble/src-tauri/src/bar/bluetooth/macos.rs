mod classic;

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    time::Duration,
};

use block2::RcBlock;
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, class, define_class, msg_send,
    rc::{Allocated, Retained},
    runtime::{AnyObject, NSObject},
};
use objc2_foundation::{
    NSBundle, NSDictionary, NSInteger, NSNumber, NSOperationQueue, NSString, ns_string,
};

use super::{super::opt_in::Changed, Bluetooth, Reading, State};
use crate::runtime::{
    action::{Platform, Target},
    executor::{Launcher, SystemLauncher, opener},
};

pub(super) use classic::set_connected;

pub(super) const IDLE_EVERY: Option<Duration> = Some(Duration::from_secs(60));
pub(super) const READS_ON_TICK: bool = true;

const READ_WITHIN: Duration = Duration::from_secs(5);
const POWERS_WITHIN: Duration = Duration::from_secs(5);
const POWER_CHECK_EVERY: Duration = Duration::from_millis(100);

#[link(name = "IOBluetooth", kind = "framework")]
unsafe extern "C" {
    fn IOBluetoothPreferenceGetControllerPowerState() -> std::ffi::c_int;
    fn IOBluetoothPreferenceSetControllerPowerState(state: std::ffi::c_int);
}

#[link(name = "CoreBluetooth", kind = "framework")]
unsafe extern "C" {
    static CBCentralManagerOptionShowPowerAlertKey: &'static NSString;
}

thread_local! {
    static RADIOS: RefCell<HashMap<u64, Radio>> = RefCell::new(HashMap::new());
}

fn on_main<T: Send + 'static>(
    within: Duration,
    work: impl FnOnce(MainThreadMarker) -> T + Send + 'static,
) -> Option<T> {
    let (sender, done) = mpsc::channel();
    let work = Cell::new(Some(work));
    let block = RcBlock::new(move || {
        if let (Some(work), Some(main)) = (work.take(), MainThreadMarker::new()) {
            let _ = sender.send(work(main));
        }
    });
    unsafe { NSOperationQueue::mainQueue().addOperationWithBlock(&block) };
    done.recv_timeout(within).ok()
}

fn may_ask() -> bool {
    let text = NSBundle::mainBundle()
        .objectForInfoDictionaryKey(ns_string!("NSBluetoothAlwaysUsageDescription"))
        .and_then(|value| value.downcast::<NSString>().ok())
        .map(|text| text.to_string());
    explains_use(text.as_deref())
}

fn explains_use(usage_text: Option<&str>) -> bool {
    usage_text.is_some_and(|text| !text.trim().is_empty())
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NimbleBluetoothState"]
    #[ivars = Changed]
    struct StateEvents;

    impl StateEvents {
        #[unsafe(method(centralManagerDidUpdateState:))]
        fn updated(&self, _manager: &AnyObject) {
            self.ivars().notify();
        }
    }
);

impl StateEvents {
    fn new(changed: Changed, main: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(main).set_ivars(changed);
        unsafe { msg_send![super(this), init] }
    }
}

struct Radio {
    manager: Retained<AnyObject>,
    _events: Retained<StateEvents>,
    changed: Changed,
    devices: Option<classic::Devices>,
}

impl Radio {
    fn start(changed: Changed, main: MainThreadMarker) -> Option<Self> {
        let events = StateEvents::new(changed.clone(), main);
        let options = NSDictionary::from_slices(
            &[unsafe { CBCentralManagerOptionShowPowerAlertKey }],
            &[&*NSNumber::new_bool(false)],
        );
        let manager: Allocated<AnyObject> = unsafe { msg_send![class!(CBCentralManager), alloc] };
        let manager: Option<Retained<AnyObject>> = unsafe {
            msg_send![
                manager,
                initWithDelegate: &*events,
                queue: None::<&NSObject>,
                options: &*options,
            ]
        };
        Some(Self {
            manager: manager?,
            _events: events,
            changed,
            devices: None,
        })
    }

    fn read(&mut self, main: MainThreadMarker) -> Reading {
        let allowed: NSInteger = unsafe { msg_send![class!(CBCentralManager), authorization] };
        let radio: NSInteger = unsafe { msg_send![&*self.manager, state] };
        let state = state(allowed, radio)?;
        if !matches!(state, State::On | State::Off) {
            self.devices = None;
            return Some(Bluetooth {
                state,
                devices: Vec::new(),
            });
        }
        let devices = self
            .devices
            .get_or_insert_with(|| classic::Devices::start(self.changed.clone(), main))
            .read();
        Some(if state == State::On {
            Bluetooth::on(devices)
        } else {
            Bluetooth::off(devices)
        })
    }
}

impl Drop for Radio {
    fn drop(&mut self) {
        let _: () = unsafe { msg_send![&*self.manager, setDelegate: None::<&AnyObject>] };
    }
}

fn state(authorization: NSInteger, radio: NSInteger) -> Option<State> {
    const NOT_DETERMINED: NSInteger = 0;
    const RESTRICTED: NSInteger = 1;
    const DENIED: NSInteger = 2;
    const UNSUPPORTED: NSInteger = 2;
    const UNAUTHORIZED: NSInteger = 3;
    const POWERED_OFF: NSInteger = 4;
    const POWERED_ON: NSInteger = 5;
    match (authorization, radio) {
        (_, UNSUPPORTED) => None,
        (RESTRICTED | DENIED, _) | (_, UNAUTHORIZED) => Some(State::Refused),
        (NOT_DETERMINED, _) => Some(State::Waiting),
        (_, POWERED_OFF) => Some(State::Off),
        (_, POWERED_ON) => Some(State::On),
        _ => None,
    }
}

pub(super) struct Native(Option<u64>);

impl Native {
    pub fn start(changed: Changed) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        if !may_ask() {
            return Self(None);
        }
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        on_main(READ_WITHIN, move |main| {
            if let Some(radio) = Radio::start(changed, main) {
                RADIOS.with_borrow_mut(|radios| radios.insert(id, radio));
            }
        });
        Self(Some(id))
    }

    pub fn read(&mut self) -> Reading {
        let id = self.0?;
        on_main(READ_WITHIN, move |main| {
            RADIOS.with_borrow_mut(|radios| radios.get_mut(&id)?.read(main))
        })
        .flatten()
    }
}

impl Drop for Native {
    fn drop(&mut self) {
        if let Some(id) = self.0 {
            on_main(READ_WITHIN, move |_| {
                drop(RADIOS.with_borrow_mut(|radios| radios.remove(&id)));
            });
        }
    }
}

pub(super) fn set_on(on: bool) -> bool {
    if !may_ask() {
        return false;
    }
    let wanted = std::ffi::c_int::from(on);
    unsafe { IOBluetoothPreferenceSetControllerPowerState(wanted) };
    let started = std::time::Instant::now();
    loop {
        if unsafe { IOBluetoothPreferenceGetControllerPowerState() } == wanted {
            return true;
        }
        if started.elapsed() >= POWERS_WITHIN {
            return false;
        }
        std::thread::sleep(POWER_CHECK_EVERY);
    }
}

pub(super) fn open_settings() -> Result<(), String> {
    let target = Target::Url {
        url: "x-apple.systempreferences:com.apple.BluetoothSettings".into(),
    };
    let (program, args) =
        opener(Platform::Macos, &target).ok_or("Could not open Bluetooth settings.")?;
    SystemLauncher.spawn_detached(&program, &args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_for_permission_and_keeps_a_refusal() {
        assert_eq!(state(0, 0), Some(State::Waiting));
        assert_eq!(state(1, 5), Some(State::Refused));
        assert_eq!(state(2, 3), Some(State::Refused));
        assert_eq!(state(3, 4), Some(State::Off));
        assert_eq!(state(3, 5), Some(State::On));
    }

    #[test]
    fn a_mac_without_bluetooth_or_not_ready_yet_shows_nothing() {
        assert_eq!([0, 1, 2].map(|radio| state(3, radio)), [None, None, None]);
        assert_eq!(state(0, 2), None, "nothing to ask permission for");
        assert_eq!(state(2, 2), None);
    }

    #[test]
    fn a_program_without_usage_text_never_touches_bluetooth() {
        assert!(!explains_use(None));
        assert!(!explains_use(Some(" ")));
        assert!(explains_use(Some("Shows your devices.")));
    }
}
