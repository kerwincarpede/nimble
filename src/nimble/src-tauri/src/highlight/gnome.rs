//! The focus highlight on GNOME Wayland, drawn by Nimble's extension as a
//! click-through border above the focused window.

use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use crate::gnome::{PROTOCOL, client::Shell, in_gnome_wayland};
use crate::tiling::Rect;

static RUNNING: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);
const POLL: Duration = Duration::from_millis(50);
/// GNOME's accent blue, used when the colour follows the system accent.
const ACCENT: &str = "#3584e4";

pub(super) fn available() -> bool {
    in_gnome_wayland()
        && Shell::shared().ok().and_then(|shell| shell.protocol().ok()) == Some(PROTOCOL)
}

pub(super) fn colour(setting: &str) -> &str {
    let hex = setting.strip_prefix('#').unwrap_or_default();
    if hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        setting
    } else {
        ACCENT
    }
}

pub(super) fn start() {
    let mut running = RUNNING.lock().unwrap_or_else(|p| p.into_inner());
    if running.is_some() {
        return;
    }
    let stop = Arc::new(AtomicBool::new(false));
    *running = Some(stop.clone());
    drop(running);
    thread::spawn(move || {
        let Ok(shell) = Shell::shared() else {
            return;
        };
        let mut shown: Option<(Rect, String, i32)> = None;
        while !stop.load(Ordering::SeqCst) {
            let (colour, width, ignore) = {
                let inner = super::lock();
                (
                    colour(&inner.settings.color).to_string(),
                    i32::from(inner.settings.width.max(1)),
                    inner.settings.ignore.clone(),
                )
            };
            let frame = shell.focused().ok().filter(|id| *id != 0).and_then(|id| {
                shell
                    .windows()
                    .ok()?
                    .into_iter()
                    .find(|window| window.id == id)
                    .filter(|window| {
                        window.manageable()
                            && !window.minimised
                            && !ignore
                                .iter()
                                .any(|app| app.eq_ignore_ascii_case(&window.app_name()))
                    })
                    .map(|window| Rect::from(window.frame))
            });
            let next = frame.map(|frame| (frame, colour.clone(), width));
            if next != shown {
                let _ = shell.highlight(frame, width, 8, &colour);
                shown = next;
            }
            thread::sleep(POLL);
        }
        let _ = shell.highlight(None, 0, 0, ACCENT);
    });
}

pub(super) fn stop() {
    if let Some(flag) = RUNNING.lock().unwrap_or_else(|p| p.into_inner()).take() {
        flag.store(true, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_hex_colours_reach_the_extension() {
        assert_eq!(colour("#ff8800"), "#ff8800");
        assert_eq!(colour("accent"), ACCENT);
        assert_eq!(colour("#ff88"), ACCENT);
        assert_eq!(colour("#gg0000"), ACCENT);
    }
}
