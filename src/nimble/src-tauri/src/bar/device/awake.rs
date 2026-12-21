use std::{fs, io::ErrorKind, path::Path};

const REMEMBERED: &str = "display-awake";

/// Whether the display was being kept awake when Nimble last stopped.
pub(super) fn remembered(folder: &Path) -> bool {
    folder.join(REMEMBERED).is_file()
}

pub(super) fn remember(folder: &Path, awake: bool) -> Result<(), String> {
    let file = folder.join(REMEMBERED);
    if awake {
        return fs::create_dir_all(folder)
            .and_then(|()| fs::write(&file, b"1"))
            .map_err(|error| error.to_string());
    }
    match fs::remove_file(file) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error.to_string()),
        _ => Ok(()),
    }
}

pub(super) trait Assertion {
    fn release(&mut self) -> Result<(), AwakeError>;
}

#[derive(Debug, PartialEq, Eq)]
#[cfg_attr(target_os = "linux", allow(dead_code))]
pub(super) enum AwakeError {
    Acquire(i32),
    Release(i32),
    #[cfg(target_os = "linux")]
    NoService,
    Quitting,
}

impl std::fmt::Display for AwakeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Acquire(code) => {
                write!(formatter, "Could not keep the display awake ({code:#x}).")
            }
            Self::Release(code) => {
                write!(formatter, "Could not let the display sleep ({code:#x}).")
            }
            #[cfg(target_os = "linux")]
            Self::NoService => {
                formatter.write_str("This desktop has no service for keeping the display awake.")
            }
            Self::Quitting => formatter.write_str("Nimble is quitting."),
        }
    }
}

pub(super) struct Awake<A> {
    held: Option<(A, u64)>,
    quitting: bool,
}

impl<A: Assertion> Default for Awake<A> {
    fn default() -> Self {
        Self {
            held: None,
            quitting: false,
        }
    }
}

impl<A: Assertion> Awake<A> {
    pub(super) fn since_ms(&self) -> Option<u64> {
        self.held.as_ref().map(|(_, since_ms)| *since_ms)
    }

    pub(super) fn toggle(
        &mut self,
        now_ms: u64,
        acquire: impl FnOnce() -> Result<A, AwakeError>,
    ) -> Result<(), AwakeError> {
        if self.quitting {
            return Err(AwakeError::Quitting);
        }
        if self.held.is_some() {
            return self.stop();
        }
        self.held = Some((acquire()?, now_ms));
        Ok(())
    }

    pub(super) fn restore(
        &mut self,
        now_ms: u64,
        acquire: impl FnOnce() -> Result<A, AwakeError>,
    ) -> Result<(), AwakeError> {
        if self.held.is_some() {
            return Ok(());
        }
        self.toggle(now_ms, acquire)
    }

    pub(super) fn stop(&mut self) -> Result<(), AwakeError> {
        if let Some((assertion, _)) = &mut self.held {
            assertion.release()?;
            self.held = None;
        }
        Ok(())
    }

    pub(super) fn shutdown(&mut self) -> Result<(), AwakeError> {
        self.quitting = true;
        self.stop()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[derive(Default)]
    struct FakePower {
        acquired: Cell<u32>,
        released: Cell<u32>,
        fail_release: Cell<bool>,
    }

    struct FakeAssertion<'a>(&'a FakePower);

    impl FakePower {
        fn acquire(&self) -> Result<FakeAssertion<'_>, AwakeError> {
            self.acquired.set(self.acquired.get() + 1);
            Ok(FakeAssertion(self))
        }
    }

    impl Assertion for FakeAssertion<'_> {
        fn release(&mut self) -> Result<(), AwakeError> {
            if self.0.fail_release.get() {
                return Err(AwakeError::Release(2));
            }
            self.0.released.set(self.0.released.get() + 1);
            Ok(())
        }
    }

    #[test]
    fn toggles_and_releases_on_stop_or_quit() {
        let power = FakePower::default();
        let mut awake = Awake::default();
        assert_eq!(awake.since_ms(), None);
        assert_eq!(awake.stop(), Ok(()));

        assert_eq!(awake.toggle(123, || power.acquire()), Ok(()));
        assert_eq!(awake.since_ms(), Some(123));
        assert_eq!(awake.toggle(234, || unreachable!()), Ok(()));
        assert_eq!(awake.since_ms(), None);

        assert_eq!(awake.toggle(345, || power.acquire()), Ok(()));
        assert_eq!(awake.stop(), Ok(()));
        assert_eq!(awake.stop(), Ok(()));
        assert_eq!(awake.since_ms(), None);

        assert_eq!(awake.toggle(456, || power.acquire()), Ok(()));
        assert_eq!(awake.shutdown(), Ok(()));
        assert_eq!(awake.since_ms(), None);
        assert_eq!(
            awake.toggle(567, || unreachable!()),
            Err(AwakeError::Quitting)
        );
        assert_eq!(power.acquired.get(), 3);
        assert_eq!(power.released.get(), 3);
    }

    #[test]
    fn remembers_the_choice_until_it_is_turned_off() {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path().join("not-made-yet");
        assert!(!remembered(&folder));
        assert_eq!(remember(&folder, false), Ok(()));
        assert_eq!(remember(&folder, true), Ok(()));
        assert!(remembered(&folder));
        assert_eq!(remember(&folder, false), Ok(()));
        assert!(!remembered(&folder));
    }

    #[test]
    fn restoring_never_turns_off_a_display_already_kept_awake() {
        let power = FakePower::default();
        let mut awake = Awake::default();
        assert_eq!(awake.restore(123, || power.acquire()), Ok(()));
        assert_eq!(awake.restore(234, || unreachable!()), Ok(()));
        assert_eq!(awake.since_ms(), Some(123));
    }

    #[test]
    fn a_failed_native_call_does_not_change_the_shown_state() {
        let power = FakePower::default();
        let mut awake = Awake::default();
        assert_eq!(
            awake.toggle(123, || Err(AwakeError::Acquire(1))),
            Err(AwakeError::Acquire(1))
        );
        assert_eq!(awake.since_ms(), None);

        assert_eq!(awake.toggle(234, || power.acquire()), Ok(()));
        power.fail_release.set(true);
        assert_eq!(awake.stop(), Err(AwakeError::Release(2)));
        assert_eq!(awake.since_ms(), Some(234));
        power.fail_release.set(false);
        assert_eq!(awake.stop(), Ok(()));
        assert_eq!(awake.since_ms(), None);
        assert_eq!(power.released.get(), 1);
    }
}
