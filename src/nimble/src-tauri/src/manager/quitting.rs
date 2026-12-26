use std::sync::{Mutex, mpsc};
use std::time::Duration;

pub(super) const TIME_TO_RECOVER: Duration = Duration::from_secs(10);

pub(super) fn within<T: Send + 'static>(
    limit: Duration,
    work: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let (done, result) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = done.send(work());
    });
    result.recv_timeout(limit).ok()
}

enum Stage {
    Idle,
    Recovering { system_waits: bool },
    Finished,
}

pub(super) struct Recovery(Mutex<Stage>);

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Step {
    Recover,
    Wait,
    Quit,
}

impl Recovery {
    pub(super) const fn new() -> Self {
        Self(Mutex::new(Stage::Idle))
    }

    pub(super) fn request(&self, by_system: bool) -> Step {
        let mut stage = self.0.lock().unwrap();
        match &mut *stage {
            Stage::Idle => {
                *stage = Stage::Recovering {
                    system_waits: by_system,
                };
                Step::Recover
            }
            Stage::Recovering { system_waits } => {
                *system_waits |= by_system;
                Step::Wait
            }
            Stage::Finished => Step::Quit,
        }
    }

    pub(super) fn finish(&self) -> bool {
        let stage = std::mem::replace(&mut *self.0.lock().unwrap(), Stage::Finished);
        matches!(stage, Stage::Recovering { system_waits: true })
    }
}

#[cfg(target_os = "macos")]
pub(super) mod system {
    use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
    use objc2::{MainThreadMarker, sel};
    use objc2_app_kit::{NSApplication, NSApplicationTerminateReply};
    use std::sync::OnceLock;

    type MayQuit = Box<dyn Fn() -> bool + Send + Sync>;

    static MAY_QUIT: OnceLock<MayQuit> = OnceLock::new();

    extern "C-unwind" fn should_terminate(
        _: &AnyObject,
        _: Sel,
        _: *mut AnyObject,
    ) -> NSApplicationTerminateReply {
        if MAY_QUIT.get().is_none_or(|may_quit| may_quit()) {
            NSApplicationTerminateReply::TerminateNow
        } else {
            NSApplicationTerminateReply::TerminateLater
        }
    }

    fn add_to(delegate: &AnyClass) -> bool {
        let method: extern "C-unwind" fn(
            &AnyObject,
            Sel,
            *mut AnyObject,
        ) -> NSApplicationTerminateReply = should_terminate;
        unsafe {
            objc2::ffi::class_addMethod(
                std::ptr::from_ref(delegate).cast_mut(),
                sel!(applicationShouldTerminate:),
                std::mem::transmute::<
                    extern "C-unwind" fn(
                        &AnyObject,
                        Sel,
                        *mut AnyObject,
                    ) -> NSApplicationTerminateReply,
                    Imp,
                >(method),
                c"Q@:@".as_ptr(),
            )
            .as_bool()
        }
    }

    pub(crate) fn ask_before_quitting(may_quit: impl Fn() -> bool + Send + Sync + 'static) -> bool {
        let Some(delegate) = MainThreadMarker::new()
            .and_then(|main| NSApplication::sharedApplication(main).delegate())
        else {
            return false;
        };
        let delegate: &AnyObject = (*delegate).as_ref();
        MAY_QUIT.set(Box::new(may_quit)).is_ok() && add_to(delegate.class())
    }

    pub(crate) fn quit_now() {
        if let Some(main) = MainThreadMarker::new() {
            NSApplication::sharedApplication(main).replyToApplicationShouldTerminate(true);
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use objc2::runtime::NSObject;
        use objc2::{ClassType, define_class, msg_send, rc::Retained};
        use std::sync::atomic::{AtomicBool, Ordering};

        define_class!(
            #[unsafe(super(NSObject))]
            #[name = "NimbleQuitTestDelegate"]
            struct Delegate;
        );

        #[test]
        fn a_quit_from_the_dock_waits_until_hidden_windows_are_back() {
            static RECOVERED: AtomicBool = AtomicBool::new(false);
            assert!(add_to(Delegate::class()));
            assert!(
                MAY_QUIT
                    .set(Box::new(|| RECOVERED.load(Ordering::SeqCst)))
                    .is_ok()
            );
            let delegate: Retained<Delegate> = unsafe { msg_send![Delegate::class(), new] };
            let ask = || -> NSApplicationTerminateReply {
                unsafe {
                    msg_send![
                        &*delegate,
                        applicationShouldTerminate: std::ptr::null::<AnyObject>()
                    ]
                }
            };
            assert_eq!(ask(), NSApplicationTerminateReply::TerminateLater);
            RECOVERED.store(true, Ordering::SeqCst);
            assert_eq!(ask(), NSApplicationTerminateReply::TerminateNow);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quitting_stops_waiting_for_a_recovery_that_is_stuck() {
        assert_eq!(within(Duration::from_secs(5), || 7), Some(7));
        let (release, stuck) = mpsc::channel::<()>();
        assert_eq!(
            within(Duration::from_millis(20), move || stuck.recv().is_ok()),
            None
        );
        drop(release);
    }

    #[test]
    fn windows_are_brought_back_once_however_often_nimble_is_asked_to_quit() {
        let recovery = Recovery::new();
        assert_eq!(recovery.request(false), Step::Recover);
        assert_eq!(recovery.request(false), Step::Wait);
        assert!(!recovery.finish());
        assert_eq!(recovery.request(false), Step::Quit);
        assert_eq!(recovery.request(true), Step::Quit);
    }

    #[test]
    fn a_system_quit_is_answered_even_when_it_arrives_during_the_menus_quit() {
        let recovery = Recovery::new();
        assert_eq!(recovery.request(false), Step::Recover);
        assert_eq!(recovery.request(true), Step::Wait);
        assert!(recovery.finish());

        let recovery = Recovery::new();
        assert_eq!(recovery.request(true), Step::Recover);
        assert_eq!(recovery.request(false), Step::Wait);
        assert!(recovery.finish());
    }
}
