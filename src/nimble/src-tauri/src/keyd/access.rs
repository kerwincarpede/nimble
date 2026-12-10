//! Who may use the helper: only Nimble, run by the user of the seat's active
//! session. systemd-logind keeps the seat's state in `/run/systemd/seats`.

use std::path::{Path, PathBuf};

const SEAT: &str = "/run/systemd/seats/seat0";

/// The user of the active session on the first seat, read from logind's state.
pub fn active_uid(seat: &str) -> Option<u32> {
    seat.lines()
        .find_map(|line| line.strip_prefix("ACTIVE_UID="))
        .and_then(|uid| uid.trim().parse().ok())
}

pub fn seat_active_uid() -> Option<u32> {
    active_uid(&std::fs::read_to_string(SEAT).ok()?)
}

/// The programs allowed to connect: the packaged Nimble, plus any listed in
/// `NIMBLE_KEYD_CLIENTS`, separated by colons, for a copy installed elsewhere.
pub fn allowed_clients(extra: Option<&str>) -> Vec<PathBuf> {
    let mut clients = vec![PathBuf::from("/usr/bin/nimble")];
    clients.extend(
        extra
            .unwrap_or_default()
            .split(':')
            .filter(|path| path.starts_with('/'))
            .map(PathBuf::from),
    );
    clients
}

#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    NotActiveUser,
    NotNimble,
}

pub fn check(
    peer_uid: u32,
    active_uid: Option<u32>,
    exe: Option<&Path>,
    clients: &[PathBuf],
) -> Result<(), Refusal> {
    if active_uid != Some(peer_uid) {
        return Err(Refusal::NotActiveUser);
    }
    match exe {
        Some(exe) if clients.iter().any(|client| client == exe) => Ok(()),
        _ => Err(Refusal::NotNimble),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_active_user_of_the_seat() {
        let seat = "# This is private data. Do not parse.\nIS_SEAT0=1\nACTIVE=3\nACTIVE_UID=1000\nSESSIONS=3 c1\n";
        assert_eq!(active_uid(seat), Some(1000));
        assert_eq!(active_uid("IS_SEAT0=1\n"), None);
    }

    #[test]
    fn only_nimble_run_by_the_active_user_is_accepted() {
        let clients = allowed_clients(Some("/opt/nimble/nimble:relative/nimble"));
        assert_eq!(clients.len(), 2);
        let nimble = Path::new("/usr/bin/nimble");
        assert_eq!(check(1000, Some(1000), Some(nimble), &clients), Ok(()));
        assert_eq!(
            check(
                1000,
                Some(1000),
                Some(Path::new("/opt/nimble/nimble")),
                &clients
            ),
            Ok(())
        );
        assert_eq!(
            check(1001, Some(1000), Some(nimble), &clients),
            Err(Refusal::NotActiveUser)
        );
        assert_eq!(
            check(1000, None, Some(nimble), &clients),
            Err(Refusal::NotActiveUser)
        );
        assert_eq!(
            check(
                1000,
                Some(1000),
                Some(Path::new("/usr/bin/python3")),
                &clients
            ),
            Err(Refusal::NotNimble)
        );
        assert_eq!(
            check(1000, Some(1000), None, &clients),
            Err(Refusal::NotNimble)
        );
    }
}
