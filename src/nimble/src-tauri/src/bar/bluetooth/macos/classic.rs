use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Sender},
    },
    time::Duration,
};

use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, class, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, NSObject, Sel},
    sel,
};
use objc2_foundation::{NSArray, NSNumber, NSString, ns_string};

use super::{
    super::{
        super::opt_in::Changed,
        device::{Device, Kind},
    },
    on_main,
};

#[link(name = "IOBluetooth", kind = "framework")]
unsafe extern "C" {}

const STARTS_WITHIN: Duration = Duration::from_secs(10);
const CONNECTS_WITHIN: Duration = Duration::from_secs(30);
const CANCELS_WITHIN: Duration = Duration::from_secs(5);

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NimbleBluetoothLinks"]
    #[ivars = Changed]
    struct LinkEvents;

    impl LinkEvents {
        #[unsafe(method(linkChanged:device:))]
        fn changed(&self, _notification: &AnyObject, _device: &AnyObject) {
            self.ivars().notify();
        }
    }
);

impl LinkEvents {
    fn new(changed: Changed, main: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(main).set_ivars(changed);
        unsafe { msg_send![super(this), init] }
    }
}

struct Registration(Retained<AnyObject>);

impl Drop for Registration {
    fn drop(&mut self) {
        let _: () = unsafe { msg_send![&*self.0, unregister] };
    }
}

pub(super) struct Devices {
    _connects: Option<Registration>,
    disconnects: HashMap<String, Registration>,
    events: Retained<LinkEvents>,
}

impl Devices {
    pub fn start(changed: Changed, main: MainThreadMarker) -> Self {
        let events = LinkEvents::new(changed, main);
        let connects: Option<Retained<AnyObject>> = unsafe {
            msg_send![
                class!(IOBluetoothDevice),
                registerForConnectNotifications: &*events,
                selector: sel!(linkChanged:device:),
            ]
        };
        Self {
            _connects: connects.map(Registration),
            disconnects: HashMap::new(),
            events,
        }
    }

    pub fn read(&mut self) -> Vec<Device> {
        let paired: Option<Retained<NSArray<AnyObject>>> =
            unsafe { msg_send![class!(IOBluetoothDevice), pairedDevices] };
        let mut connected = HashSet::new();
        let devices = paired
            .iter()
            .flat_map(|paired| paired.iter())
            .filter_map(|found| {
                let device = describe(&found)?;
                if device.connected {
                    self.follow_disconnect(&device.id, &found);
                    connected.insert(device.id.clone());
                }
                Some(device)
            })
            .collect();
        self.disconnects.retain(|id, _| connected.contains(id));
        listed_once(devices)
    }

    fn follow_disconnect(&mut self, id: &str, device: &AnyObject) {
        if self.disconnects.contains_key(id) {
            return;
        }
        let registration: Option<Retained<AnyObject>> = unsafe {
            msg_send![
                device,
                registerForDisconnectNotification: &*self.events,
                selector: sel!(linkChanged:device:),
            ]
        };
        if let Some(registration) = registration {
            self.disconnects
                .insert(id.to_owned(), Registration(registration));
        }
    }
}

// IOBluetooth can list one paired device twice under the same address.
fn listed_once(devices: Vec<Device>) -> Vec<Device> {
    let mut listed: Vec<Device> = Vec::with_capacity(devices.len());
    for device in devices {
        match listed.iter_mut().find(|seen| seen.id == device.id) {
            Some(seen) if device.connected && !seen.connected => *seen = device,
            Some(_) => {}
            None => listed.push(device),
        }
    }
    listed
}

fn describe(device: &AnyObject) -> Option<Device> {
    let id: Option<Retained<NSString>> = unsafe { msg_send![device, addressString] };
    let id = id?.to_string();
    let name: Option<Retained<NSString>> = unsafe { msg_send![device, name] };
    let connected: bool = unsafe { msg_send![device, isConnected] };
    let major: u32 = unsafe { msg_send![device, deviceClassMajor] };
    let minor: u32 = unsafe { msg_send![device, deviceClassMinor] };
    let battery = connected
        .then(|| {
            battery([
                percent(
                    device,
                    sel!(batteryPercentSingle),
                    ns_string!("batteryPercentSingle"),
                ),
                percent(
                    device,
                    sel!(batteryPercentLeft),
                    ns_string!("batteryPercentLeft"),
                ),
                percent(
                    device,
                    sel!(batteryPercentRight),
                    ns_string!("batteryPercentRight"),
                ),
            ])
        })
        .flatten();
    Some(Device {
        name: name
            .map(|name| name.to_string())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| id.clone()),
        id,
        kind: Kind::of_class(major, minor),
        connected,
        battery,
        switchable: true,
    })
}

fn percent(device: &AnyObject, selector: Sel, key: &NSString) -> Option<i32> {
    let reported: bool = unsafe { msg_send![device, respondsToSelector: selector] };
    if !reported {
        return None;
    }
    let value: Option<Retained<NSNumber>> = unsafe { msg_send![device, valueForKey: key] };
    value.map(|value| value.intValue())
}

fn battery([single, left, right]: [Option<i32>; 3]) -> Option<u8> {
    let known = |percent: Option<i32>| {
        percent
            .and_then(|percent| u8::try_from(percent).ok())
            .filter(|percent| (1..=100).contains(percent))
    };
    known(single).or_else(|| known(left).into_iter().chain(known(right)).min())
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NimbleBluetoothAnswer"]
    #[ivars = Sender<bool>]
    struct Answer;

    impl Answer {
        #[unsafe(method(connectionComplete:status:))]
        fn connected(&self, _device: &AnyObject, status: i32) {
            let _ = self.ivars().send(status == 0);
        }
    }
);

impl Answer {
    fn new(sender: Sender<bool>, main: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(main).set_ivars(sender);
        unsafe { msg_send![super(this), init] }
    }
}

type Attempt = (Retained<AnyObject>, Retained<Answer>);

thread_local! {
    static ATTEMPTS: RefCell<HashMap<u64, Attempt>> = RefCell::new(HashMap::new());
}

fn find(id: &str) -> Option<Retained<AnyObject>> {
    let address = NSString::from_str(id);
    unsafe { msg_send![class!(IOBluetoothDevice), deviceWithAddressString: &*address] }
}

pub(in super::super) fn set_connected(id: &str, connected: bool) -> bool {
    if connected {
        connect(id.to_owned())
    } else {
        let id = id.to_owned();
        on_main(STARTS_WITHIN, move |_| {
            find(&id).is_some_and(|device| {
                let status: i32 = unsafe { msg_send![&*device, closeConnection] };
                status == 0
            })
        })
        .unwrap_or(false)
    }
}

fn connect(id: String) -> bool {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let attempt = NEXT.fetch_add(1, Ordering::Relaxed);
    let (sender, answered) = mpsc::channel();
    let started = on_main(STARTS_WITHIN, move |main| {
        let Some(device) = find(&id) else {
            return false;
        };
        let answer = Answer::new(sender, main);
        let status: i32 = unsafe { msg_send![&*device, openConnection: &*answer] };
        if status == 0 {
            ATTEMPTS.with_borrow_mut(|attempts| attempts.insert(attempt, (device, answer)));
        }
        status == 0
    });
    if started != Some(true) {
        return false;
    }
    let (connected, has_answered) = match answered.recv_timeout(CONNECTS_WITHIN) {
        Ok(connected) => (connected, true),
        Err(_) => {
            let connected = on_main(STARTS_WITHIN, move |_| connected_or_cancelled(attempt));
            let cancelled =
                connected == Some(false) && answered.recv_timeout(CANCELS_WITHIN).is_ok();
            (connected.unwrap_or(false), cancelled)
        }
    };
    // IOBluetooth may not retain its target, so an attempt it never answered stays alive for a late call.
    if has_answered {
        on_main(STARTS_WITHIN, move |_| {
            drop(ATTEMPTS.with_borrow_mut(|attempts| attempts.remove(&attempt)));
        });
    }
    connected
}

fn connected_or_cancelled(attempt: u64) -> bool {
    let device =
        ATTEMPTS.with_borrow(|attempts| attempts.get(&attempt).map(|(device, _)| device.clone()));
    let Some(device) = device else {
        return false;
    };
    let connected: bool = unsafe { msg_send![&*device, isConnected] };
    if !connected {
        let _: i32 = unsafe { msg_send![&*device, closeConnection] };
    }
    connected
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(id: &str, name: &str, connected: bool) -> Device {
        Device {
            id: id.to_owned(),
            name: name.to_owned(),
            kind: Kind::Audio,
            connected,
            battery: None,
            switchable: true,
        }
    }

    #[test]
    fn a_device_macos_lists_twice_shows_once_and_keeps_its_connection() {
        let listed = listed_once(vec![
            device("50-c2", "Earbuds", false),
            device("88-66", "Tablet", false),
            device("50-c2", "Earbuds", true),
        ]);
        assert_eq!(
            listed,
            vec![
                device("50-c2", "Earbuds", true),
                device("88-66", "Tablet", false)
            ]
        );
    }

    #[test]
    fn earbuds_show_the_emptier_side_and_a_missing_reading_stays_out() {
        assert_eq!(battery([Some(60), None, None]), Some(60));
        assert_eq!(battery([Some(0), Some(80), Some(45)]), Some(45));
        assert_eq!(battery([None, Some(0), Some(45)]), Some(45));
        assert_eq!(battery([Some(0), Some(0), Some(0)]), None);
        assert_eq!(battery([Some(255), None, None]), None);
        assert_eq!(battery([None, None, None]), None);
    }
}
