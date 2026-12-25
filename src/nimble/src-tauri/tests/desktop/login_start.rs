use std::time::Duration;

use crate::{
    cases::main_window,
    session::{Nimble, wait_until, wait_within},
    system::System,
    tray::Tray,
    wayland::Shell,
};

pub const MAIN_WINDOW: &str = "Nimble";
const TRAY_WAIT: Duration = Duration::from_secs(10);

pub fn on_screen(shell: &dyn Shell) -> Result<bool, String> {
    Ok(shell.find(MAIN_WINDOW)?.is_some_and(|seen| !seen.hidden))
}

pub fn outlast_the_tray_wait() {
    std::thread::sleep(TRAY_WAIT + Duration::from_secs(1));
}

fn second_login() -> Result<Nimble, String> {
    let first = Nimble::start()?;
    let home = first.home().to_path_buf();
    first.stop()?;
    let mut nimble = Nimble::start_at_login(home)?;
    if main_window(&mut nimble, "mainWindowOpened")? {
        return Err("A login start opened the main window.".into());
    }
    Ok(nimble)
}

pub fn without_a_tray(shown: impl Fn() -> Result<bool, String>) -> Result<(), String> {
    let _nimble = second_login()?;
    if shown()? {
        return Err("The main window opened before Nimble had looked for a tray.".into());
    }
    wait_within(TRAY_WAIT * 2, "the main window opens without a tray", shown)
}

pub fn tray_after_nimble(shown: impl Fn() -> Result<bool, String>) -> Result<(), String> {
    let mut nimble = second_login()?;
    std::thread::sleep(Duration::from_secs(3));
    let tray = Tray::start()?;
    tray.has_an_icon()?;
    outlast_the_tray_wait();
    if shown()? || main_window(&mut nimble, "mainWindowShown")? {
        return Err("The main window opened beside its tray icon.".into());
    }
    Ok(())
}

pub fn opened_and_closed_while_waiting() -> Result<(), String> {
    let system = System::open()?;
    let nimble = second_login()?;
    nimble.open_again(&[])?;
    wait_until("opening Nimble again shows the main window", || {
        system.shown(MAIN_WINDOW)
    })?;
    system.close(MAIN_WINDOW)?;
    outlast_the_tray_wait();
    if system.shown(MAIN_WINDOW)? {
        return Err("The main window came back after it was closed.".into());
    }
    Ok(())
}
