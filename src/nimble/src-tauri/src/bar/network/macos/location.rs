use std::cell::RefCell;

use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, class, define_class, msg_send,
    rc::{Allocated, Retained},
    runtime::{AnyObject, NSObject},
};
use tauri::{AppHandle, Manager};

use super::super::{NameAccess, Reading, Watch};

#[link(name = "CoreLocation", kind = "framework")]
unsafe extern "C" {}

const NOT_DETERMINED: i32 = 0;
const RESTRICTED: i32 = 1;
const DENIED: i32 = 2;

thread_local! {
    static QUESTION: RefCell<Option<Question>> = const { RefCell::new(None) };
}

struct Question {
    manager: Retained<AnyObject>,
    _answer: Retained<Answer>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NimbleLocationAnswer"]
    #[ivars = AppHandle]
    struct Answer;

    impl Answer {
        #[unsafe(method(locationManagerDidChangeAuthorization:))]
        fn answered(&self, _manager: &AnyObject) {
            self.ivars().state::<Watch<Reading>>().poke();
        }
    }
);

impl Answer {
    fn new(app: AppHandle, main: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(main).set_ivars(app);
        unsafe { msg_send![super(this), init] }
    }
}

pub(in super::super) fn ask(app: &AppHandle) {
    let Some(main) = MainThreadMarker::new() else {
        return;
    };
    QUESTION.with_borrow_mut(|question| {
        if question.is_none() {
            let manager: Allocated<AnyObject> =
                unsafe { msg_send![class!(CLLocationManager), alloc] };
            let manager: Option<Retained<AnyObject>> = unsafe { msg_send![manager, init] };
            let Some(manager) = manager else {
                return;
            };
            let answer = Answer::new(app.clone(), main);
            let _: () = unsafe { msg_send![&*manager, setDelegate: &*answer] };
            *question = Some(Question {
                manager,
                _answer: answer,
            });
        }
        if let Some(question) = question {
            let _: () = unsafe { msg_send![&*question.manager, requestWhenInUseAuthorization] };
        }
    });
}

pub(super) fn name_access(named: bool) -> Option<NameAccess> {
    if named {
        return None;
    }
    access(unsafe { msg_send![class!(CLLocationManager), authorizationStatus] })
}

fn access(status: i32) -> Option<NameAccess> {
    match status {
        NOT_DETERMINED => Some(NameAccess::Ask),
        RESTRICTED | DENIED => Some(NameAccess::Refused),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offers_to_ask_once_and_keeps_wifi_when_refused() {
        assert_eq!(access(0), Some(NameAccess::Ask));
        assert_eq!(access(1), Some(NameAccess::Refused));
        assert_eq!(access(2), Some(NameAccess::Refused));
        assert_eq!(access(3), None);
        assert_eq!(access(4), None);
        assert_eq!(name_access(true), None);
    }
}
