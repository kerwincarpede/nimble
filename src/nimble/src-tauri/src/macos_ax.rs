//! The macOS Accessibility functions, declared once for tiling, Benches,
//! the highlight, focus, the permission checks and the Teams Dock reader.
//! Each caller keeps its own timeouts, retries and threads.

#![allow(non_upper_case_globals)]

use std::{ffi::c_void, ptr};

use core_foundation::{
    array::{CFArray, CFArrayRef},
    base::{CFType, CFTypeID, CFTypeRef, TCFType},
    boolean::CFBoolean,
    dictionary::{CFDictionary, CFDictionaryRef},
    string::{CFString, CFStringRef},
};

/// What an `AXObserver` calls for each notification: the observer, the
/// element, the notification name and the registration's tag.
pub(crate) type ObserverCallback =
    unsafe extern "C" fn(CFTypeRef, CFTypeRef, CFStringRef, *mut c_void);

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    pub(crate) static kAXTrustedCheckOptionPrompt: CFStringRef;

    pub(crate) fn AXIsProcessTrusted() -> bool;
    pub(crate) fn AXIsProcessTrustedWithOptions(options: CFDictionaryRef) -> bool;
    pub(crate) fn AXUIElementCreateSystemWide() -> CFTypeRef;
    pub(crate) fn AXUIElementCreateApplication(pid: i32) -> CFTypeRef;
    pub(crate) fn AXUIElementCopyElementAtPosition(
        application: CFTypeRef,
        x: f32,
        y: f32,
        element: *mut CFTypeRef,
    ) -> i32;
    pub(crate) fn AXUIElementGetTypeID() -> CFTypeID;
    pub(crate) fn AXUIElementGetPid(element: CFTypeRef, pid: *mut i32) -> i32;
    pub(crate) fn AXUIElementSetMessagingTimeout(element: CFTypeRef, seconds: f32) -> i32;
    pub(crate) fn AXUIElementCopyAttributeValue(
        element: CFTypeRef,
        attribute: CFStringRef,
        value: *mut CFTypeRef,
    ) -> i32;
    pub(crate) fn AXUIElementCopyMultipleAttributeValues(
        element: CFTypeRef,
        attributes: CFArrayRef,
        options: u32,
        values: *mut CFArrayRef,
    ) -> i32;
    pub(crate) fn AXUIElementSetAttributeValue(
        element: CFTypeRef,
        attribute: CFStringRef,
        value: CFTypeRef,
    ) -> i32;
    pub(crate) fn AXUIElementIsAttributeSettable(
        element: CFTypeRef,
        attribute: CFStringRef,
        settable: *mut u8,
    ) -> i32;
    pub(crate) fn AXUIElementPerformAction(element: CFTypeRef, action: CFStringRef) -> i32;
    pub(crate) fn AXValueCreate(kind: u32, value: *const c_void) -> CFTypeRef;
    pub(crate) fn AXValueGetTypeID() -> CFTypeID;
    pub(crate) fn AXValueGetType(value: CFTypeRef) -> u32;
    pub(crate) fn AXValueGetValue(value: CFTypeRef, kind: u32, data: *mut c_void) -> bool;
    pub(crate) fn AXObserverCreate(
        pid: i32,
        callback: ObserverCallback,
        observer: *mut CFTypeRef,
    ) -> i32;
    pub(crate) fn AXObserverAddNotification(
        observer: CFTypeRef,
        element: CFTypeRef,
        notification: CFStringRef,
        refcon: *mut c_void,
    ) -> i32;
    pub(crate) fn AXObserverGetRunLoopSource(observer: CFTypeRef) -> CFTypeRef;
}

/// Whether the user has given Nimble Accessibility access.
pub(crate) fn process_trusted() -> bool {
    unsafe { AXIsProcessTrusted() }
}

/// Asks macOS to show its Accessibility prompt when Nimble is not trusted.
pub(crate) fn prompt_for_trust() {
    let key = unsafe { CFString::wrap_under_get_rule(kAXTrustedCheckOptionPrompt) };
    let options = CFDictionary::from_CFType_pairs(&[(key, CFBoolean::true_value())]);
    unsafe { AXIsProcessTrustedWithOptions(options.as_concrete_TypeRef()) };
}

/// The Accessibility element for the app with `pid`, with no timeout set.
pub(crate) fn application_element(pid: i32) -> Option<CFType> {
    let element = unsafe { AXUIElementCreateApplication(pid) };
    (!element.is_null()).then(|| unsafe { CFType::wrap_under_create_rule(element) })
}

/// The system-wide Accessibility element, with no timeout set.
pub(crate) fn system_wide_element() -> Option<CFType> {
    let element = unsafe { AXUIElementCreateSystemWide() };
    (!element.is_null()).then(|| unsafe { CFType::wrap_under_create_rule(element) })
}

/// The type of Accessibility elements.
pub(crate) fn element_type_id() -> CFTypeID {
    unsafe { AXUIElementGetTypeID() }
}

/// The type of Accessibility values such as positions, sizes and errors.
pub(crate) fn value_type_id() -> CFTypeID {
    unsafe { AXValueGetTypeID() }
}

/// The kind of an Accessibility value. Only meaningful when `value` has
/// [`value_type_id`].
pub(crate) fn value_type(value: &CFType) -> u32 {
    unsafe { AXValueGetType(value.as_CFTypeRef()) }
}

/// Limits how long calls to `element` wait for its app, and returns the
/// Accessibility error code (0 when it worked).
pub(crate) fn set_messaging_timeout(element: &CFType, seconds: f32) -> i32 {
    unsafe { AXUIElementSetMessagingTimeout(element.as_CFTypeRef(), seconds) }
}

/// The process that owns `element`, or the Accessibility error code.
pub(crate) fn element_pid(element: &CFType) -> Result<i32, i32> {
    let mut pid = 0;
    match unsafe { AXUIElementGetPid(element.as_CFTypeRef(), &raw mut pid) } {
        0 => Ok(pid),
        code => Err(code),
    }
}

/// Reads `name` from `element`: the Accessibility error code and the
/// value, which is `None` when the call failed or returned nothing.
pub(crate) fn copy_attribute(element: &CFType, name: &CFString) -> (i32, Option<CFType>) {
    let mut value: CFTypeRef = ptr::null();
    let code = unsafe {
        AXUIElementCopyAttributeValue(
            element.as_CFTypeRef(),
            name.as_concrete_TypeRef(),
            &raw mut value,
        )
    };
    let value = (!value.is_null()).then(|| unsafe { CFType::wrap_under_create_rule(value) });
    (code, value)
}

/// Reads every attribute in `names` from `element` in one call, or the
/// Accessibility error code. Each item is a value, `kCFNull` or an
/// Accessibility error value, in the order of `names`.
pub(crate) fn copy_attributes(
    element: &CFType,
    names: &CFArray<CFString>,
) -> Result<CFArray<*const c_void>, i32> {
    let mut values: CFArrayRef = ptr::null();
    let code = unsafe {
        AXUIElementCopyMultipleAttributeValues(
            element.as_CFTypeRef(),
            names.as_concrete_TypeRef(),
            0,
            &raw mut values,
        )
    };
    if code != 0 {
        return Err(code);
    }
    if values.is_null() {
        return Err(-1);
    }
    Ok(unsafe { CFArray::wrap_under_create_rule(values) })
}

/// Whether `name` on `element` can be written, or the Accessibility error code.
pub(crate) fn attribute_settable(element: &CFType, name: &CFString) -> Result<bool, i32> {
    let mut settable = 0u8;
    let code = unsafe {
        AXUIElementIsAttributeSettable(
            element.as_CFTypeRef(),
            name.as_concrete_TypeRef(),
            &raw mut settable,
        )
    };
    if code == 0 {
        Ok(settable != 0)
    } else {
        Err(code)
    }
}

/// Writes `value` to `name` on `element`, and returns the Accessibility
/// error code (0 when it worked).
pub(crate) fn set_attribute(element: &CFType, name: &CFString, value: &CFType) -> i32 {
    unsafe {
        AXUIElementSetAttributeValue(
            element.as_CFTypeRef(),
            name.as_concrete_TypeRef(),
            value.as_CFTypeRef(),
        )
    }
}

/// Performs `action` on `element`, and returns the Accessibility error
/// code (0 when it worked).
pub(crate) fn perform_action(element: &CFType, action: &CFString) -> i32 {
    unsafe { AXUIElementPerformAction(element.as_CFTypeRef(), action.as_concrete_TypeRef()) }
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFRunLoopDefaultMode: CFStringRef;
    fn CFRunLoopGetCurrent() -> *mut c_void;
    fn CFRunLoopAddSource(run_loop: CFTypeRef, source: CFTypeRef, mode: CFStringRef);
    fn CFRunLoopRemoveSource(run_loop: CFTypeRef, source: CFTypeRef, mode: CFStringRef);
}

/// One app's `AXObserver`, tied to the run loop of the thread that created
/// it. Focus, the highlight and the window watcher each keep their own
/// observers, registrations, callbacks and retries; this only creates,
/// attaches, registers and releases.
pub(crate) struct AxObserver {
    observer: CFType,
    source: CFTypeRef,
    run_loop: CFTypeRef,
    attached: bool,
}

impl AxObserver {
    /// Creates an observer for `pid` that calls `callback`, not yet
    /// attached to this thread's run loop.
    pub(crate) fn create(pid: i32, callback: ObserverCallback) -> Option<Self> {
        let mut observer: CFTypeRef = ptr::null();
        let created = unsafe { AXObserverCreate(pid, callback, &raw mut observer) };
        if created != 0 || observer.is_null() {
            return None;
        }
        let observer = unsafe { CFType::wrap_under_create_rule(observer) };
        let source = unsafe { AXObserverGetRunLoopSource(observer.as_CFTypeRef()) };
        let run_loop = unsafe { CFRunLoopGetCurrent() as CFTypeRef };
        Some(Self {
            observer,
            source,
            run_loop,
            attached: false,
        })
    }

    /// Asks for `name` on `element`, passing `tag` to the callback, and
    /// returns the Accessibility error code (0 when it worked).
    pub(crate) fn register(&self, element: &CFType, name: &str, tag: *mut c_void) -> i32 {
        let name = CFString::new(name);
        unsafe {
            AXObserverAddNotification(
                self.observer.as_CFTypeRef(),
                element.as_CFTypeRef(),
                name.as_concrete_TypeRef(),
                tag,
            )
        }
    }

    /// Starts delivering notifications on the creating thread's run loop.
    pub(crate) fn attach(&mut self) {
        if !self.attached && !self.source.is_null() {
            unsafe { CFRunLoopAddSource(self.run_loop, self.source, kCFRunLoopDefaultMode) };
            self.attached = true;
        }
    }

    /// Stops delivering notifications. Dropping the observer also detaches.
    pub(crate) fn detach(&mut self) {
        if self.attached {
            unsafe { CFRunLoopRemoveSource(self.run_loop, self.source, kCFRunLoopDefaultMode) };
            self.attached = false;
        }
    }
}

impl Drop for AxObserver {
    fn drop(&mut self) {
        self.detach();
    }
}
