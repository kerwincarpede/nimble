use std::{
    ffi::{c_char, c_void},
    ptr::{null, null_mut},
};

use core_foundation::{
    array::{CFArray, CFArrayRef},
    base::{CFType, CFTypeRef, TCFType},
    dictionary::CFDictionary,
    propertylist::CFPropertyListRef,
    string::{CFString, CFStringRef},
};

use super::super::super::opt_in::Changed;

type DynamicStoreRef = *const c_void;
type Queue = *mut c_void;

#[repr(C)]
struct Context {
    version: isize,
    info: *mut c_void,
    retain: *const c_void,
    release: *const c_void,
    copy_description: *const c_void,
}

#[link(name = "SystemConfiguration", kind = "framework")]
unsafe extern "C" {
    fn SCDynamicStoreCreate(
        allocator: *const c_void,
        name: CFStringRef,
        callback: extern "C" fn(DynamicStoreRef, CFArrayRef, *mut c_void),
        context: *mut Context,
    ) -> DynamicStoreRef;
    fn SCDynamicStoreSetNotificationKeys(
        store: DynamicStoreRef,
        keys: CFArrayRef,
        patterns: CFArrayRef,
    ) -> u8;
    fn SCDynamicStoreSetDispatchQueue(store: DynamicStoreRef, queue: Queue) -> u8;
    fn SCDynamicStoreCopyValue(store: DynamicStoreRef, key: CFStringRef) -> CFPropertyListRef;
    fn SCNetworkInterfaceCopyAll() -> CFArrayRef;
    fn SCNetworkInterfaceGetBSDName(interface: CFTypeRef) -> CFStringRef;
    fn SCNetworkInterfaceGetLocalizedDisplayName(interface: CFTypeRef) -> CFStringRef;
}

unsafe extern "C" {
    fn dispatch_queue_create(label: *const c_char, attributes: *const c_void) -> Queue;
    fn dispatch_sync_f(queue: Queue, context: *mut c_void, work: extern "C" fn(*mut c_void));
    fn dispatch_release(queue: Queue);
}

const GLOBAL: [&str; 2] = ["State:/Network/Global/IPv4", "State:/Network/Global/IPv6"];
const ORDER: &str = "Setup:/Network/Global/IPv4";
const INTERFACES: &str = "State:/Network/Interface/[^/]+/(IPv4|IPv6|AirPort)";

pub(super) struct Store {
    store: CFType,
    queue: Queue,
    changed: *mut Changed,
}

extern "C" fn store_changed(_: DynamicStoreRef, _: CFArrayRef, changed: *mut c_void) {
    if let Some(changed) = unsafe { changed.cast::<Changed>().as_ref() } {
        changed.notify();
    }
}

extern "C" fn finish(_: *mut c_void) {}

impl Store {
    pub fn start(changed: Changed) -> Option<Self> {
        let changed = Box::into_raw(Box::new(changed));
        let mut context = Context {
            version: 0,
            info: changed.cast(),
            retain: null(),
            release: null(),
            copy_description: null(),
        };
        let store = unsafe {
            SCDynamicStoreCreate(
                null(),
                CFString::new("Nimble").as_concrete_TypeRef(),
                store_changed,
                &mut context,
            )
        };
        if store.is_null() {
            drop(unsafe { Box::from_raw(changed) });
            return None;
        }
        let queue = unsafe { dispatch_queue_create(c"nimble.bar.network".as_ptr(), null()) };
        let keys = CFArray::from_CFTypes(&[GLOBAL[0], GLOBAL[1], ORDER].map(CFString::new));
        let patterns = CFArray::from_CFTypes(&[CFString::new(INTERFACES)]);
        unsafe {
            SCDynamicStoreSetNotificationKeys(
                store,
                keys.as_concrete_TypeRef(),
                patterns.as_concrete_TypeRef(),
            );
            SCDynamicStoreSetDispatchQueue(store, queue);
        }
        Some(Self {
            store: unsafe { CFType::wrap_under_create_rule(store) },
            queue,
            changed,
        })
    }

    pub fn primary_interface(&self) -> Option<String> {
        GLOBAL
            .iter()
            .find_map(|key| self.text(key, "PrimaryInterface"))
    }

    pub fn ranked_interfaces(&self) -> Vec<String> {
        let Some(order) = self
            .value(ORDER, "ServiceOrder")
            .and_then(|order| order.downcast::<CFArray>())
        else {
            return Vec::new();
        };
        let order = unsafe { CFArray::<CFType>::wrap_under_get_rule(order.as_concrete_TypeRef()) };
        order
            .iter()
            .filter_map(|service| service.downcast::<CFString>())
            .filter_map(|service| {
                ["IPv4", "IPv6"].iter().find_map(|family| {
                    self.text(
                        &format!("State:/Network/Service/{service}/{family}"),
                        "InterfaceName",
                    )
                })
            })
            .collect()
    }

    fn text(&self, key: &str, property: &str) -> Option<String> {
        self.value(key, property)?
            .downcast::<CFString>()
            .map(|text| text.to_string())
    }

    fn value(&self, key: &str, property: &str) -> Option<CFType> {
        let value = unsafe {
            SCDynamicStoreCopyValue(
                self.store.as_CFTypeRef(),
                CFString::new(key).as_concrete_TypeRef(),
            )
        };
        if value.is_null() {
            return None;
        }
        let value = unsafe { CFType::wrap_under_create_rule(value) };
        let properties = value.downcast::<CFDictionary>()?;
        let properties = unsafe {
            CFDictionary::<CFString, CFType>::wrap_under_get_rule(properties.as_concrete_TypeRef())
        };
        properties
            .find(CFString::new(property))
            .map(|value| value.clone())
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        unsafe {
            SCDynamicStoreSetDispatchQueue(self.store.as_CFTypeRef(), null_mut());
            dispatch_sync_f(self.queue, null_mut(), finish);
            dispatch_release(self.queue);
            drop(Box::from_raw(self.changed));
        }
    }
}

pub(super) fn display_name(interface: &str) -> Option<String> {
    let all = unsafe { SCNetworkInterfaceCopyAll() };
    if all.is_null() {
        return None;
    }
    let all = unsafe { CFArray::<CFType>::wrap_under_create_rule(all) };
    let text = |text: CFStringRef| {
        (!text.is_null()).then(|| unsafe { CFString::wrap_under_get_rule(text) }.to_string())
    };
    all.iter()
        .find(|found| {
            text(unsafe { SCNetworkInterfaceGetBSDName(found.as_CFTypeRef()) }).as_deref()
                == Some(interface)
        })
        .and_then(|found| {
            text(unsafe { SCNetworkInterfaceGetLocalizedDisplayName(found.as_CFTypeRef()) })
        })
}
