use std::time::Duration;

#[cfg(target_os = "linux")]
const LIMIT: Duration = Duration::from_secs(10);
const CHECK_EVERY: Duration = Duration::from_millis(250);

#[cfg(target_os = "linux")]
pub(super) fn start<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    let app = app.clone();
    std::thread::spawn(move || {
        let started = std::time::Instant::now();
        let missing = tray_is_missing(
            LIMIT,
            || tauri::async_runtime::block_on(super::tray_host()) == Some(true),
            crate::main_window::was_opened,
            || started.elapsed(),
            std::thread::sleep,
        );
        if missing {
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || {
                if !crate::main_window::was_opened() {
                    crate::main_window::show(&handle);
                }
            });
        }
    });
}

fn tray_is_missing(
    limit: Duration,
    mut tray: impl FnMut() -> bool,
    mut opened: impl FnMut() -> bool,
    mut elapsed: impl FnMut() -> Duration,
    mut sleep: impl FnMut(Duration),
) -> bool {
    loop {
        let last = elapsed() >= limit;
        if opened() || tray() {
            return false;
        }
        if last {
            return true;
        }
        sleep(CHECK_EVERY);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    const WAIT: Duration = Duration::from_secs(10);

    fn wait(tray_from: Option<Duration>, opened_from: Option<Duration>) -> (bool, Duration) {
        let clock = Cell::new(Duration::ZERO);
        let since = |from: Option<Duration>| from.is_some_and(|from| clock.get() >= from);
        let missing = tray_is_missing(
            WAIT,
            || since(tray_from),
            || since(opened_from),
            || clock.get(),
            |time| clock.set(clock.get() + time),
        );
        (missing, clock.get())
    }

    #[test]
    fn a_tray_that_is_there_ends_the_wait_at_once() {
        assert_eq!(wait(Some(Duration::ZERO), None), (false, Duration::ZERO));
    }

    #[test]
    fn a_desktop_without_a_tray_needs_the_window_after_the_whole_wait() {
        assert_eq!(wait(None, None), (true, WAIT));
        let too_late = WAIT + Duration::from_secs(1);
        assert_eq!(wait(Some(too_late), None), (true, WAIT));
    }

    #[test]
    fn a_tray_that_arrives_during_the_wait_keeps_the_window_hidden() {
        for arrives in [Duration::from_secs(3), WAIT] {
            assert_eq!(wait(Some(arrives), None), (false, arrives));
        }
    }

    #[test]
    fn a_window_the_user_opened_ends_the_wait_without_a_tray() {
        let opened = Duration::from_secs(4);
        assert_eq!(wait(None, Some(opened)), (false, opened));
    }

    #[test]
    fn a_slow_tray_check_does_not_make_the_wait_longer() {
        let clock = Cell::new(Duration::ZERO);
        let checks = Cell::new(0);
        let missing = tray_is_missing(
            WAIT,
            || {
                checks.set(checks.get() + 1);
                clock.set(clock.get() + WAIT);
                false
            },
            || false,
            || clock.get(),
            |_| {},
        );
        assert!(missing);
        assert_eq!(checks.get(), 2);
    }
}
