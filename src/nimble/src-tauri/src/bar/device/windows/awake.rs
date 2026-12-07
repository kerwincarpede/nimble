use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE},
        System::{
            Power::{
                PowerClearRequest, PowerCreateRequest, PowerRequestDisplayRequired,
                PowerRequestSystemRequired, PowerSetRequest,
            },
            SystemServices::POWER_REQUEST_CONTEXT_VERSION,
            Threading::{POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT, REASON_CONTEXT_0},
        },
    },
    core::{Error, PWSTR},
};

use super::super::awake::{Assertion, AwakeError};

const REASON: &str = "Nimble: Keep the display awake";

pub(in crate::bar::device) struct DisplayAssertion(Option<HANDLE>);

unsafe impl Send for DisplayAssertion {}

impl DisplayAssertion {
    pub(in crate::bar::device) fn acquire() -> Result<Self, AwakeError> {
        let refused = |error: Error| AwakeError::Acquire(error.code().0);
        let mut reason: Vec<u16> = REASON.encode_utf16().chain([0]).collect();
        let context = REASON_CONTEXT {
            Version: POWER_REQUEST_CONTEXT_VERSION,
            Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING,
            Reason: REASON_CONTEXT_0 {
                SimpleReasonString: PWSTR(reason.as_mut_ptr()),
            },
        };
        let request = unsafe { PowerCreateRequest(&context) }.map_err(refused)?;
        let held = Self(Some(request));
        unsafe {
            PowerSetRequest(request, PowerRequestDisplayRequired).map_err(refused)?;
            PowerSetRequest(request, PowerRequestSystemRequired).map_err(refused)?;
        }
        Ok(held)
    }
}

impl Assertion for DisplayAssertion {
    fn release(&mut self) -> Result<(), AwakeError> {
        if let Some(request) = self.0 {
            unsafe {
                let _ = PowerClearRequest(request, PowerRequestDisplayRequired);
                let _ = PowerClearRequest(request, PowerRequestSystemRequired);
                CloseHandle(request).map_err(|error| AwakeError::Release(error.code().0))?;
            }
            self.0 = None;
        }
        Ok(())
    }
}

impl Drop for DisplayAssertion {
    fn drop(&mut self) {
        let _ = self.release();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        process::{Child, Command, Stdio},
        thread,
        time::{Duration, Instant},
    };

    const HOLD: &str = "NIMBLE_TEST_HOLD_AWAKE";
    const WAIT: Duration = Duration::from_secs(20);

    struct Process(Child);

    impl Drop for Process {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    fn requests() -> Option<String> {
        let output = Command::new("powercfg").arg("/requests").output().unwrap();
        output
            .status
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
    }

    fn wait_until_listed(listed: bool) {
        let start = Instant::now();
        loop {
            let requests = requests().unwrap();
            if requests.contains(REASON) == listed {
                return;
            }
            assert!(start.elapsed() < WAIT, "{requests}");
            thread::sleep(Duration::from_millis(200));
        }
    }

    #[test]
    fn killing_the_process_ends_keep_awake() {
        if requests().is_none() {
            assert!(
                std::env::var_os("GITHUB_ACTIONS").is_none(),
                "The Windows runner must be able to list power requests."
            );
            eprintln!("Skipped: powercfg /requests needs an administrator.");
            return;
        }
        let mut holder = Process(
            Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "bar::device::windows::awake::tests::hold_display_awake",
                    "--ignored",
                ])
                .env(HOLD, "1")
                .stdout(Stdio::null())
                .spawn()
                .unwrap(),
        );
        wait_until_listed(true);
        holder.0.kill().unwrap();
        holder.0.wait().unwrap();
        wait_until_listed(false);
    }

    #[test]
    #[ignore = "killing_the_process_ends_keep_awake starts this in a process of its own"]
    fn hold_display_awake() {
        if std::env::var_os(HOLD).is_none() {
            return;
        }
        let _held = DisplayAssertion::acquire().unwrap();
        thread::sleep(Duration::from_secs(60));
    }
}
