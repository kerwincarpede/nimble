use std::{ffi::OsString, path::Path};

const LAUNCHD: u32 = 1;

struct Start<'a> {
    args: &'a [OsString],
    program: &'a Path,
    parent: u32,
}

impl Start<'_> {
    fn hand_over(
        &self,
        running: impl FnOnce() -> bool,
        open: impl FnOnce(&[OsString]) -> bool,
    ) -> bool {
        if self.parent == LAUNCHD
            || !self
                .args
                .iter()
                .any(|arg| arg == crate::leader::ACTIVATE_ARG)
        {
            return false;
        }
        let Some(bundle) = crate::main_window::bundle_of(self.program) else {
            return false;
        };
        if running() {
            return false;
        }
        let mut words: Vec<OsString> = vec!["-n".into(), bundle.into(), "--args".into()];
        words.extend_from_slice(self.args);
        open(&words)
    }
}

#[cfg(target_os = "macos")]
pub(super) fn to_launch_services(args: &[OsString]) -> bool {
    let Ok(program) = std::env::current_exe().and_then(std::fs::canonicalize) else {
        return false;
    };
    Start {
        args,
        program: &program,
        parent: std::os::unix::process::parent_id(),
    }
    .hand_over(super::endpoint::running, |words| {
        std::process::Command::new("/usr/bin/open")
            .args(words)
            .status()
            .is_ok_and(|status| status.success())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUNDLED: &str = "/Applications/Nimble.app/Contents/MacOS/nimble";

    fn opened(args: &[&str], program: &str, parent: u32, running: bool) -> Option<Vec<OsString>> {
        let args: Vec<OsString> = args.iter().map(Into::into).collect();
        let mut opened = None;
        let handed_over = Start {
            args: &args,
            program: Path::new(program),
            parent,
        }
        .hand_over(
            || running,
            |words| {
                opened = Some(words.to_vec());
                true
            },
        );
        assert_eq!(handed_over, opened.is_some());
        opened
    }

    #[test]
    fn a_terminal_that_starts_nimble_for_the_leader_opens_the_app_itself() {
        let words = opened(&["--leader"], BUNDLED, 512, false).unwrap();
        assert_eq!(
            words,
            ["-n", "/Applications/Nimble.app", "--args", "--leader"]
        );
    }

    #[test]
    fn nimble_starts_in_place_when_there_is_nothing_to_hand_over() {
        assert_eq!(opened(&["--leader"], BUNDLED, LAUNCHD, false), None);
        assert_eq!(opened(&["--leader"], BUNDLED, 512, true), None);
        assert_eq!(opened(&[], BUNDLED, 512, false), None);
        assert_eq!(
            opened(&["--leader"], "/dev/nimble/target/debug/nimble", 512, false),
            None
        );
    }

    #[test]
    fn nimble_starts_in_place_when_the_app_cannot_be_opened() {
        let start = Start {
            args: &["--leader".into()],
            program: Path::new(BUNDLED),
            parent: 512,
        };
        assert!(!start.hand_over(|| false, |_| false));
    }
}
