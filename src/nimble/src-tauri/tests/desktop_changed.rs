#[path = "desktop/changed.rs"]
mod changed;

use std::{
    sync::{
        atomic::{AtomicU32, Ordering},
        mpsc,
    },
    time::Duration,
};

use changed::Changed;

fn put_back(changed: &Changed<u32>, setting: &AtomicU32) -> Result<(), String> {
    changed.put_back_or_keep(|before| {
        setting.store(before, Ordering::SeqCst);
        Ok(())
    })
}

#[test]
fn a_setting_returns_to_what_it_was_before_the_first_change() {
    let changed = Changed::new();
    let setting = AtomicU32::new(0);
    for next in [1, 2] {
        changed.remember_if_first(setting.load(Ordering::SeqCst));
        setting.store(next, Ordering::SeqCst);
    }

    put_back(&changed, &setting).unwrap();
    assert_eq!(setting.load(Ordering::SeqCst), 0);

    setting.store(5, Ordering::SeqCst);
    put_back(&changed, &setting).unwrap();
    assert_eq!(
        setting.load(Ordering::SeqCst),
        5,
        "nothing left to put back"
    );
}

#[test]
fn a_case_that_never_finishes_gets_its_setting_put_back() {
    static CHANGED: Changed<u32> = Changed::new();
    static SETTING: AtomicU32 = AtomicU32::new(0);
    let (started, waiting) = mpsc::channel();
    let (_finish, never) = mpsc::channel::<()>();
    std::thread::spawn(move || {
        CHANGED.remember_if_first(SETTING.swap(1, Ordering::SeqCst));
        started.send(()).unwrap();
        let _ = never.recv();
    });
    waiting.recv_timeout(Duration::from_secs(10)).unwrap();

    put_back(&CHANGED, &SETTING).unwrap();
    assert_eq!(SETTING.load(Ordering::SeqCst), 0);
}

#[test]
fn a_panic_does_not_stop_the_setting_from_being_put_back() {
    let changed = Changed::new();
    changed.remember_if_first(7);
    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = changed.put_back_or_keep(|_| panic!("the case panicked"));
    }));
    assert!(panicked.is_err());

    let setting = AtomicU32::new(1);
    put_back(&changed, &setting).unwrap();
    assert_eq!(setting.load(Ordering::SeqCst), 7);
}

#[test]
fn a_setting_that_could_not_be_put_back_is_tried_again() {
    let changed = Changed::new();
    let setting = AtomicU32::new(1);
    assert!(changed.remember_if_first(0));
    assert!(!changed.remember_if_first(1));

    assert_eq!(
        changed.put_back_or_keep(|_| Err("busy".into())),
        Err("busy".into())
    );
    put_back(&changed, &setting).unwrap();
    assert_eq!(setting.load(Ordering::SeqCst), 0);
}
