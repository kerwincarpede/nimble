//! The focus highlight on GNOME Wayland, drawn by Nimble's extension as a
//! click-through border above the focused window.
//!
//! It redraws only when the extension reports a focus or window change, so it
//! costs nothing while nothing moves. GNOME draws a plain border: the colour,
//! opacity, width, roundness, placement and the ignored apps apply; glow and
//! motion are not drawn there.

use std::{
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use super::{HighlightSettings, Placement, Roundness, paint};
use crate::gnome::client::Shell;
use crate::tiling::Rect;
use crate::wayland::model::Window;

static RUNNING: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);
static CHANGES: (Mutex<u64>, Condvar) = (Mutex::new(0), Condvar::new());
/// A safety net if a change signal is lost; normal updates are immediate.
const IDLE: Duration = Duration::from_secs(2);
/// GNOME's accent blue, used when the colour follows the system accent.
const ACCENT: &str = "#3584e4";
pub(super) const AUTO_RADIUS: i32 = 15;

/// The extension draws the highlight. While it is turned on in GNOME but not
/// answering yet, as just after Nimble starts, it is still the drawer: the
/// drawing thread keeps asking, and Nimble's full-screen Wayland overlay
/// would only take focus on GNOME.
pub(super) fn available() -> bool {
    crate::gnome::ready() || (crate::gnome::in_gnome_wayland() && crate::gnome::install::enabled())
}

/// Called from the extension's FocusChanged and WindowsChanged signals.
pub(crate) fn changed() {
    let (count, wake) = &CHANGES;
    *count.lock().unwrap_or_else(|p| p.into_inner()) += 1;
    wake.notify_all();
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Border {
    pub frame: Rect,
    pub width: i32,
    pub radius: i32,
    pub colour: String,
}

pub(super) fn colour(setting: &str, opacity: u8) -> String {
    let hex = setting.strip_prefix('#').unwrap_or_default();
    let rgb = if hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        setting
    } else {
        ACCENT
    };
    let alpha = (u32::from(opacity.min(100)) * 255 + 50) / 100;
    format!("{rgb}{alpha:02x}")
}

fn workspace_colour(settings: &HighlightSettings, desk: Option<&str>) -> Option<String> {
    if settings.color != super::DESK_COLOUR {
        return None;
    }
    let rgb = paint::resolve_color(settings, Some(desk?), None, super::is_dark(), None);
    Some(format!("#{:02x}{:02x}{:02x}", rgb.r, rgb.g, rgb.b))
}

/// The border for the focused window, or none when it should not show.
pub(super) fn border(
    settings: &HighlightSettings,
    focused: Option<&Window>,
    desk: Option<&str>,
) -> Option<Border> {
    let window = focused.filter(|window| {
        window.normal
            && !window.transient
            && !window.nimble
            && (!window.fullscreen || !settings.hide_in_full_screen)
            && !window.minimised
            && !settings
                .ignore
                .iter()
                .any(|app| crate::tiling::rules::same_name(app, &window.app_name()))
    })?;
    let width = i32::from(settings.width.max(1));
    // The extension draws the border just outside the frame it is given.
    let inset = match &settings.placement {
        Placement::Outside => 0,
        Placement::Inside => width,
        Placement::Center => width / 2,
    };
    let frame = Rect::from(window.frame);
    let corner = match settings.roundness {
        Roundness::Pixels(pixels) => i32::from(pixels),
        Roundness::Auto(_) => AUTO_RADIUS,
    };
    Some(Border {
        frame: Rect {
            x: frame.x + inset,
            y: frame.y + inset,
            width: (frame.width - 2 * inset).max(1),
            height: (frame.height - 2 * inset).max(1),
        },
        width,
        radius: corner + width - inset,
        colour: colour(
            workspace_colour(settings, desk)
                .as_deref()
                .unwrap_or(&settings.color),
            settings.opacity,
        ),
    })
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
        let mut shown: Option<Border> = None;
        let mut desk: Option<String> = None;
        let mut seen = u64::MAX;
        while !stop.load(Ordering::SeqCst) {
            let (settings, hidden) = {
                let inner = super::lock();
                (inner.settings.clone(), inner.layout.hidden)
            };
            let next = if hidden {
                None
            } else {
                let focused = shell.focused().ok().filter(|id| *id != 0).and_then(|id| {
                    shell
                        .windows()
                        .ok()?
                        .into_iter()
                        .find(|window| window.id == id)
                });
                if let Some(context) = focused
                    .as_ref()
                    .and_then(|window| crate::manager::highlight_context(window.id))
                {
                    desk = context.desk_color;
                }
                border(&settings, focused.as_ref(), desk.as_deref())
            };
            if next != shown {
                let _ = match &next {
                    Some(b) => shell.highlight(Some(b.frame), b.width, b.radius, &b.colour),
                    None => shell.highlight(None, 0, 0, ACCENT),
                };
                shown = next;
            }
            let (count, wake) = &CHANGES;
            let mut current = count.lock().unwrap_or_else(|p| p.into_inner());
            if *current == seen {
                current = wake
                    .wait_timeout(current, IDLE)
                    .unwrap_or_else(|p| p.into_inner())
                    .0;
            }
            seen = *current;
        }
        let _ = shell.highlight(None, 0, 0, ACCENT);
    });
}

pub(super) fn stop() {
    if let Some(flag) = RUNNING.lock().unwrap_or_else(|p| p.into_inner()).take() {
        flag.store(true, Ordering::SeqCst);
        changed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wayland::model::Frame;

    fn window() -> Window {
        Window {
            id: 1,
            wm_class: "editor".into(),
            frame: Frame {
                x: 100,
                y: 100,
                width: 400,
                height: 300,
            },
            normal: true,
            ..Window::default()
        }
    }

    #[test]
    fn only_plain_hex_colours_reach_the_extension() {
        assert_eq!(colour("#ff8800", 100), "#ff8800ff");
        assert_eq!(colour("accent", 100), "#3584e4ff");
        assert_eq!(colour("#ff88", 50), "#3584e480");
        assert_eq!(colour("#gg0000", 0), "#3584e400");
    }

    #[test]
    fn the_border_takes_the_colour_of_its_workspace() {
        let settings = HighlightSettings {
            color: super::super::DESK_COLOUR.into(),
            opacity: 100,
            ..HighlightSettings::default()
        };
        let drawn = |desk| border(&settings, Some(&window()), desk).unwrap().colour;
        assert_eq!(drawn(Some("#aa3344")), "#aa3344ff");
        assert_ne!(drawn(Some("var(--c2)")), "#3584e4ff");
        assert_eq!(drawn(None), "#3584e4ff");
    }

    #[test]
    fn the_border_follows_width_roundness_and_placement() {
        let mut settings = HighlightSettings {
            width: 4,
            roundness: Roundness::Pixels(6),
            placement: Placement::Outside,
            ..HighlightSettings::default()
        };
        let outside = border(&settings, Some(&window()), None).unwrap();
        assert_eq!((outside.frame.x, outside.frame.width), (100, 400));
        assert_eq!((outside.width, outside.radius), (4, 10));
        settings.placement = Placement::Inside;
        let inside = border(&settings, Some(&window()), None).unwrap();
        assert_eq!((inside.frame.x, inside.frame.width), (104, 392));
        assert_eq!(inside.radius, 6);
        settings.placement = Placement::Center;
        settings.roundness = Roundness::Auto(super::super::Auto::Auto);
        let center = border(&settings, Some(&window()), None).unwrap();
        assert_eq!((center.frame.x, center.radius), (102, AUTO_RADIUS + 2));
    }

    #[test]
    fn the_line_curves_around_the_roundness_it_is_given() {
        let automatic = Roundness::Auto(super::super::Auto::Auto);
        for (roundness, corner) in [
            (automatic, AUTO_RADIUS),
            (Roundness::Pixels(16), 16),
            (Roundness::Pixels(0), 0),
        ] {
            for (placement, width, outside) in [
                (Placement::Outside, 2, 2),
                (Placement::Outside, 12, 12),
                (Placement::Center, 4, 2),
                (Placement::Center, 3, 2),
                (Placement::Inside, 5, 0),
            ] {
                let settings = HighlightSettings {
                    width,
                    roundness,
                    placement,
                    ..HighlightSettings::default()
                };
                let drawn = border(&settings, Some(&window()), None).unwrap();
                assert_eq!(drawn.radius, corner + outside, "{settings:?}");
                assert_eq!(drawn.frame.x - drawn.width, 100 - outside, "{settings:?}");
            }
        }
    }

    #[test]
    fn no_border_over_a_full_screen_window_unless_asked_for() {
        let mut full = window();
        full.fullscreen = true;
        let settings = HighlightSettings::default();
        assert!(settings.hide_in_full_screen);
        assert_eq!(border(&settings, Some(&full), None), None);
        let shown = HighlightSettings {
            hide_in_full_screen: false,
            ..HighlightSettings::default()
        };
        assert!(border(&shown, Some(&full), None).is_some());
    }

    #[test]
    fn no_border_for_ignored_minimised_or_missing_windows() {
        let settings = HighlightSettings {
            ignore: vec!["Editor".into()],
            ..HighlightSettings::default()
        };
        assert_eq!(border(&settings, Some(&window()), None), None);
        let mut hidden = window();
        hidden.minimised = true;
        assert_eq!(
            border(&HighlightSettings::default(), Some(&hidden), None),
            None
        );
        assert_eq!(border(&HighlightSettings::default(), None, None), None);
    }
}
