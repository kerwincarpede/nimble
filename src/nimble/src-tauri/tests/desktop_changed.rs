#[path = "desktop/changed.rs"]
mod changed;

use std::{
    fs,
    path::PathBuf,
    sync::{
        atomic::{AtomicU32, Ordering},
        mpsc,
    },
    time::Duration,
};

use changed::Changed;

fn folder() -> PathBuf {
    std::env::temp_dir().join(format!("nimble-desktop-changed-{}", std::process::id()))
}

fn put_back(changed: &Changed<u32>, setting: &AtomicU32) -> Result<(), String> {
    changed.put_back_or_keep(|before| {
        setting.store(before, Ordering::SeqCst);
        Ok(())
    })
}

#[test]
fn a_setting_returns_to_what_it_was_before_the_first_change() {
    let changed = Changed::new("first", folder);
    let setting = AtomicU32::new(0);
    for next in [1, 2] {
        changed
            .remember_if_first(setting.load(Ordering::SeqCst))
            .unwrap();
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
    static CHANGED: Changed<u32> = Changed::new("never-finishes", folder);
    static SETTING: AtomicU32 = AtomicU32::new(0);
    let (started, waiting) = mpsc::channel();
    let (_finish, never) = mpsc::channel::<()>();
    std::thread::spawn(move || {
        CHANGED
            .remember_if_first(SETTING.swap(1, Ordering::SeqCst))
            .unwrap();
        started.send(()).unwrap();
        let _ = never.recv();
    });
    waiting.recv_timeout(Duration::from_secs(10)).unwrap();

    put_back(&CHANGED, &SETTING).unwrap();
    assert_eq!(SETTING.load(Ordering::SeqCst), 0);
}

#[test]
fn a_panic_does_not_stop_the_setting_from_being_put_back() {
    let changed = Changed::new("panic", folder);
    changed.remember_if_first(7).unwrap();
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
    let changed = Changed::new("tried-again", folder);
    let setting = AtomicU32::new(1);
    assert!(changed.remember_if_first(0).unwrap());
    assert!(!changed.remember_if_first(1).unwrap());

    assert_eq!(
        changed.put_back_or_keep(|_| Err("busy".into())),
        Err("busy".into())
    );
    put_back(&changed, &setting).unwrap();
    assert_eq!(setting.load(Ordering::SeqCst), 0);
}

#[test]
fn the_run_after_a_killed_one_puts_its_setting_back_once() {
    let setting = AtomicU32::new(3);
    Changed::new("killed", folder)
        .remember_if_first(setting.swap(9, Ordering::SeqCst))
        .unwrap();

    let next = Changed::new("killed", folder);
    put_back(&next, &setting).unwrap();
    assert_eq!(setting.load(Ordering::SeqCst), 3);

    setting.store(4, Ordering::SeqCst);
    put_back(&Changed::new("killed", folder), &setting).unwrap();
    assert_eq!(setting.load(Ordering::SeqCst), 4);
}

#[test]
fn a_change_after_a_killed_run_keeps_the_original_setting() {
    let setting = AtomicU32::new(3);
    let killed = Changed::new("changed-twice", folder);
    killed
        .remember_if_first(setting.swap(9, Ordering::SeqCst))
        .unwrap();

    let next = Changed::new("changed-twice", folder);
    next.remember_if_first(setting.swap(10, Ordering::SeqCst))
        .unwrap();
    put_back(&next, &setting).unwrap();
    assert_eq!(setting.load(Ordering::SeqCst), 3);
}

#[test]
fn a_setting_that_did_not_exist_is_recorded_as_missing() {
    let killed: Changed<Option<u32>> = Changed::new("missing", folder);
    killed.remember_if_first(None).unwrap();

    let mut put_back_to = Some(1);
    Changed::<Option<u32>>::new("missing", folder)
        .put_back_or_keep(|before| {
            put_back_to = before;
            Ok(())
        })
        .unwrap();
    assert_eq!(put_back_to, None);
}

#[test]
fn a_damaged_record_is_reported_once() {
    fs::create_dir_all(folder()).unwrap();
    fs::write(folder().join("damaged"), "{").unwrap();
    let changed: Changed<u32> = Changed::new("damaged", folder);
    assert!(changed.put_back_or_keep(|_| Ok(())).is_err());
    assert_eq!(changed.put_back_or_keep(|_| Ok(())), Ok(()));
}
