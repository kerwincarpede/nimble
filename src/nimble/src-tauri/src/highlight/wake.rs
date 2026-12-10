use std::{
    ffi::c_void,
    ptr::{self, NonNull},
    sync::{Mutex, MutexGuard},
    time::Duration,
};

use block2::RcBlock;
use core_foundation::{
    base::TCFType,
    runloop::{
        CFRunLoop, CFRunLoopRunResult, CFRunLoopSource, CFRunLoopSourceContext,
        CFRunLoopSourceCreate, CFRunLoopSourceInvalidate, CFRunLoopSourceSignal, CFRunLoopWakeUp,
        kCFRunLoopDefaultMode,
    },
};
use objc2::{
    rc::Retained,
    runtime::{AnyObject, ProtocolObject},
};
use objc2_app_kit::{NSWorkspace, NSWorkspaceDidActivateApplicationNotification};
use objc2_foundation::{NSNotification, NSObjectProtocol};

struct Target {
    run_loop: CFRunLoop,
    source: CFRunLoopSource,
}

unsafe impl Send for Target {}

pub(crate) struct RunLoopWake {
    target: Mutex<Option<Target>>,
}

impl RunLoopWake {
    pub(crate) const fn new() -> Self {
        Self {
            target: Mutex::new(None),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Option<Target>> {
        self.target.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn attach(&'static self) -> Option<Attached> {
        let mut context = CFRunLoopSourceContext {
            version: 0,
            info: ptr::null_mut(),
            retain: None,
            release: None,
            copyDescription: None,
            equal: None,
            hash: None,
            schedule: None,
            cancel: None,
            perform: woken,
        };
        let source = unsafe { CFRunLoopSourceCreate(ptr::null(), 0, &raw mut context) };
        if source.is_null() {
            return None;
        }
        let source = unsafe { CFRunLoopSource::wrap_under_create_rule(source) };
        let run_loop = CFRunLoop::get_current();
        run_loop.add_source(&source, unsafe { kCFRunLoopDefaultMode });
        *self.lock() = Some(Target {
            run_loop: run_loop.clone(),
            source: source.clone(),
        });
        Some(Attached {
            wake: self,
            run_loop,
            source,
        })
    }

    pub(crate) fn wake(&self) -> bool {
        let target = self.lock();
        let Some(target) = target.as_ref() else {
            return false;
        };
        unsafe {
            CFRunLoopSourceSignal(target.source.as_concrete_TypeRef());
            CFRunLoopWakeUp(target.run_loop.as_concrete_TypeRef());
        }
        true
    }
}

pub(crate) struct Attached {
    wake: &'static RunLoopWake,
    run_loop: CFRunLoop,
    source: CFRunLoopSource,
}

impl Drop for Attached {
    fn drop(&mut self) {
        {
            let mut target = self.wake.lock();
            if target.as_ref().is_some_and(|target| {
                target.source.as_concrete_TypeRef() == self.source.as_concrete_TypeRef()
            }) {
                *target = None;
            }
        }
        self.run_loop
            .remove_source(&self.source, unsafe { kCFRunLoopDefaultMode });
        unsafe { CFRunLoopSourceInvalidate(self.source.as_concrete_TypeRef()) };
    }
}

extern "C" fn woken(_info: *const c_void) {}

pub(crate) fn run_until_woken(wait: Duration) -> bool {
    let mode = unsafe { kCFRunLoopDefaultMode };
    match CFRunLoop::run_in_mode(mode, wait, true) {
        CFRunLoopRunResult::HandledSource => {
            CFRunLoop::run_in_mode(mode, Duration::ZERO, false);
            true
        }
        CFRunLoopRunResult::Finished => {
            std::thread::sleep(wait);
            false
        }
        _ => false,
    }
}

pub(crate) struct Activations {
    token: Retained<ProtocolObject<dyn NSObjectProtocol>>,
}

impl Activations {
    pub(crate) fn wake(wake: &'static RunLoopWake) -> Self {
        let block = RcBlock::new(move |_: NonNull<NSNotification>| {
            wake.wake();
        });
        let token = unsafe {
            NSWorkspace::sharedWorkspace()
                .notificationCenter()
                .addObserverForName_object_queue_usingBlock(
                    Some(NSWorkspaceDidActivateApplicationNotification),
                    None,
                    None,
                    &block,
                )
        };
        Self { token }
    }
}

impl Drop for Activations {
    fn drop(&mut self) {
        unsafe {
            NSWorkspace::sharedWorkspace()
                .notificationCenter()
                .removeObserver(AsRef::<AnyObject>::as_ref(&*self.token));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn a_wake_from_another_thread_ends_the_wait_at_once() {
        static WAKE: RunLoopWake = RunLoopWake::new();
        let attached = WAKE.attach().expect("a run loop source");
        let started = Instant::now();
        let waker = std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(20));
            WAKE.wake()
        });
        assert!(run_until_woken(Duration::from_secs(5)));
        assert!(waker.join().unwrap());
        assert!(started.elapsed() < Duration::from_secs(2));
        drop(attached);
        assert!(!WAKE.wake());
    }

    #[test]
    fn a_wake_that_arrives_before_the_wait_is_not_lost() {
        static WAKE: RunLoopWake = RunLoopWake::new();
        let _attached = WAKE.attach().expect("a run loop source");
        assert!(WAKE.wake());
        let started = Instant::now();
        assert!(run_until_woken(Duration::from_secs(5)));
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn without_a_wake_the_wait_ends_at_its_fallback() {
        static WAKE: RunLoopWake = RunLoopWake::new();
        let _attached = WAKE.attach().expect("a run loop source");
        let started = Instant::now();
        assert!(!run_until_woken(Duration::from_millis(30)));
        assert!(started.elapsed() >= Duration::from_millis(25));
    }

    #[test]
    fn a_run_loop_with_nothing_to_wait_on_still_waits_instead_of_spinning() {
        let started = Instant::now();
        let quiet = std::thread::spawn(|| run_until_woken(Duration::from_millis(30)));
        assert!(!quiet.join().unwrap());
        assert!(started.elapsed() >= Duration::from_millis(25));
    }

    #[test]
    fn a_finished_watcher_does_not_take_a_newer_one_s_wake() {
        static WAKE: RunLoopWake = RunLoopWake::new();
        let (attached, ready) = std::sync::mpsc::channel();
        let (release, released) = std::sync::mpsc::channel::<()>();
        let old = std::thread::spawn(move || {
            let watcher = WAKE.attach();
            let _ = attached.send(watcher.is_some());
            let _ = released.recv();
            drop(watcher);
        });
        assert!(ready.recv().unwrap());
        let _current = WAKE.attach().expect("a run loop source");
        release.send(()).unwrap();
        old.join().unwrap();
        assert!(WAKE.wake());
        assert!(run_until_woken(Duration::from_secs(5)));
    }
}
