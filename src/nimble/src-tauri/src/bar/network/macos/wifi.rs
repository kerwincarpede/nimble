use std::ptr::null_mut;

use objc2::{
    AnyThread, DefinedClass, class, define_class, msg_send,
    rc::{Allocated, Retained},
    runtime::{AnyObject, Bool, NSObject},
};
use objc2_foundation::{NSArray, NSInteger, NSString};

use super::super::super::opt_in::Changed;

#[link(name = "CoreWLAN", kind = "framework")]
unsafe extern "C" {}

const POWER_CHANGED: NSInteger = 1;
const NAME_CHANGED: NSInteger = 2;
const LINK_CHANGED: NSInteger = 5;
const QUALITY_CHANGED: NSInteger = 6;

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "NimbleWifiEvents"]
    #[ivars = Changed]
    struct Events;

    impl Events {
        #[unsafe(method(powerStateDidChangeForWiFiInterfaceWithName:))]
        fn power_changed(&self, _interface: &NSString) {
            self.ivars().notify();
        }

        #[unsafe(method(ssidDidChangeForWiFiInterfaceWithName:))]
        fn name_changed(&self, _interface: &NSString) {
            self.ivars().notify();
        }

        #[unsafe(method(linkDidChangeForWiFiInterfaceWithName:))]
        fn link_changed(&self, _interface: &NSString) {
            self.ivars().notify();
        }

        #[unsafe(method(linkQualityDidChangeForWiFiInterfaceWithName:rssi:transmitRate:))]
        fn quality_changed(&self, _interface: &NSString, _rssi: NSInteger, _rate: f64) {
            self.ivars().notify();
        }
    }
);

impl Events {
    fn new(changed: Changed) -> Retained<Self> {
        let this = Self::alloc().set_ivars(changed);
        unsafe { msg_send![super(this), init] }
    }
}

pub(super) struct Client {
    client: Retained<AnyObject>,
    _events: Retained<Events>,
}

pub(super) struct Signal {
    pub name: Option<String>,
    pub rssi: Option<isize>,
}

impl Client {
    pub fn start(changed: Changed) -> Option<Self> {
        let client: Allocated<AnyObject> = unsafe { msg_send![class!(CWWiFiClient), alloc] };
        let client: Option<Retained<AnyObject>> = unsafe { msg_send![client, init] };
        let client = client?;
        let events = Events::new(changed);
        let _: () = unsafe { msg_send![&*client, setDelegate: &*events] };
        for event in [POWER_CHANGED, NAME_CHANGED, LINK_CHANGED, QUALITY_CHANGED] {
            let _: Bool = unsafe {
                msg_send![
                    &*client,
                    startMonitoringEventWithType: event,
                    error: null_mut::<*mut AnyObject>(),
                ]
            };
        }
        Some(Self {
            client,
            _events: events,
        })
    }

    pub fn signal(&self, interface: &str) -> Option<Signal> {
        let interfaces: Option<Retained<NSArray<AnyObject>>> =
            unsafe { msg_send![&*self.client, interfaces] };
        let found = interfaces?.iter().find(|found| {
            let name: Option<Retained<NSString>> = unsafe { msg_send![&**found, interfaceName] };
            name.is_some_and(|name| name.to_string() == interface)
        })?;
        let name: Option<Retained<NSString>> = unsafe { msg_send![&*found, ssid] };
        let rssi: NSInteger = unsafe { msg_send![&*found, rssiValue] };
        Some(Signal {
            name: name
                .map(|name| name.to_string())
                .filter(|name| !name.is_empty()),
            rssi: (rssi != 0).then_some(rssi),
        })
    }
}

impl Client {
    pub fn power(&self) -> Option<bool> {
        let interface: Option<Retained<AnyObject>> = unsafe { msg_send![&*self.client, interface] };
        let on: Bool = unsafe { msg_send![&*interface?, powerOn] };
        Some(on.as_bool())
    }
}

pub(in super::super) fn set_power(on: bool) -> bool {
    objc2::rc::autoreleasepool(|_| {
        let client: Retained<AnyObject> =
            unsafe { msg_send![class!(CWWiFiClient), sharedWiFiClient] };
        let interface: Option<Retained<AnyObject>> = unsafe { msg_send![&*client, interface] };
        let Some(interface) = interface else {
            return false;
        };
        let done: Bool = unsafe {
            msg_send![
                &*interface,
                setPower: Bool::new(on),
                error: null_mut::<*mut AnyObject>(),
            ]
        };
        done.as_bool()
    })
}

impl Drop for Client {
    fn drop(&mut self) {
        unsafe {
            let _: Bool = msg_send![
                &*self.client,
                stopMonitoringAllEventsAndReturnError: null_mut::<*mut AnyObject>(),
            ];
            let _: () = msg_send![&*self.client, setDelegate: None::<&AnyObject>];
        }
    }
}
