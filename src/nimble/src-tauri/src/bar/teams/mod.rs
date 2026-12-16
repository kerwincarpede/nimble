#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
mod unread;
#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
mod unsupported;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "windows")]
use self::windows as native;
#[cfg(target_os = "linux")]
use linux as native;
#[cfg(target_os = "macos")]
use macos as native;
#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
use unsupported as native;

use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use super::{
    opt_in::{Cause, Source, Wanted, Watch},
    panels::PanelId,
    registry,
};
use crate::runtime::{
    action::{AppId, Platform, Target},
    executor::{Launcher, SystemLauncher, opener},
};
use unread::Unread;

pub(super) const WIDGET: &str = "teams";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    running: bool,
    in_call: Option<bool>,
    unread: Option<Unread>,
}

type Reading = Option<Status>;

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct TeamsReading {
    revision: u64,
    status: Reading,
}

trait Probe {
    fn running(&mut self) -> Option<bool>;
    fn in_call(&mut self) -> Option<bool>;
    fn unread(&mut self) -> Option<Unread>;
}

struct Teams<P>(P);

impl<P: Probe> Source for Teams<P> {
    type Reading = Reading;

    const DETAIL_EVERY: Duration = Duration::from_secs(2);
    const IDLE_EVERY: Option<Duration> = Some(Duration::from_secs(5));

    fn read(&mut self, _: Cause, _: bool) -> Reading {
        if !self.0.running()? {
            return Some(Status::default());
        }
        Some(Status {
            running: true,
            in_call: self.0.in_call(),
            unread: self.0.unread(),
        })
    }
}

pub(super) fn prepare<R: tauri::Runtime>(app: &AppHandle<R>) {
    app.manage(Watch::<Reading>::default());
}

pub(super) fn follow(app: &AppHandle, wanted: Wanted) {
    let Some(watch) = app.try_state::<Watch<Reading>>() else {
        return;
    };
    let Some(worker) = watch.follow(wanted) else {
        return;
    };
    let handle = app.clone();
    let spawned = std::thread::Builder::new()
        .name("bar-teams".into())
        .spawn(move || {
            let watch = handle.state::<Watch<Reading>>();
            watch.run(
                worker,
                |_| Teams(native::Native::start()),
                |_| publish(&handle),
            );
        });
    if let Err(error) = spawned {
        eprintln!("Could not watch Microsoft Teams for the Workspace bar: {error}");
    }
}

fn current(app: &AppHandle) -> TeamsReading {
    let Some(watch) = app.try_state::<Watch<Reading>>() else {
        return TeamsReading::default();
    };
    let (revision, reading) = watch.current();
    TeamsReading {
        revision,
        status: reading.flatten(),
    }
}

fn publish(app: &AppHandle) {
    let reading = current(app);
    for (label, _) in registry::widget_targets(app, WIDGET, PanelId::Teams) {
        let event = format!("bar://teams-reading/{label}");
        let _ = app.emit_to(&label, &event, reading.clone());
    }
}

fn launch(app: AppId) -> Result<(), String> {
    let target = Target::App {
        app,
        folder: None,
        args: Vec::new(),
    };
    let (program, args) =
        opener(Platform::current(), &target).ok_or("Could not open Microsoft Teams.")?;
    SystemLauncher.spawn_detached(&program, &args)
}

#[tauri::command]
pub(crate) fn teams_reading(window: WebviewWindow) -> Result<TeamsReading, String> {
    if !window.label().starts_with("bar-") {
        return Err("This window has no Workspace bar.".into());
    }
    Ok(current(window.app_handle()))
}

#[tauri::command]
pub(crate) async fn open_teams(window: WebviewWindow) -> Result<(), String> {
    let app = window.app_handle().clone();
    if !registry::has_detail(&app, window.label(), PanelId::Teams) {
        return Err("Open the Teams panel to open Microsoft Teams.".into());
    }
    tauri::async_runtime::spawn_blocking(move || native::open(&app))
        .await
        .map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy)]
    struct Fake {
        running: Option<bool>,
        in_call: Option<bool>,
        unread: Option<Unread>,
    }

    impl Probe for Fake {
        fn running(&mut self) -> Option<bool> {
            self.running
        }

        fn in_call(&mut self) -> Option<bool> {
            self.in_call
        }

        fn unread(&mut self) -> Option<Unread> {
            self.unread
        }
    }

    const IN_CALL: Fake = Fake {
        running: Some(true),
        in_call: Some(true),
        unread: Some(Unread::NONE),
    };

    fn read(probe: Fake) -> Reading {
        Teams(probe).read(Cause::Tick, false)
    }

    #[test]
    fn closing_teams_mid_call_ends_the_call_and_clears_its_badge() {
        let mut teams = Teams(Fake {
            unread: Some(Unread::items(3)),
            ..IN_CALL
        });
        assert_eq!(
            teams.read(Cause::Change, false),
            Some(Status {
                running: true,
                in_call: Some(true),
                unread: Some(Unread::items(3)),
            })
        );
        teams.0.running = Some(false);
        assert_eq!(teams.read(Cause::Tick, false), Some(Status::default()));
    }

    #[test]
    fn a_badge_or_call_the_system_cannot_read_is_left_out() {
        let status = read(Fake {
            in_call: None,
            unread: None,
            ..IN_CALL
        });
        assert_eq!(
            status,
            Some(Status {
                running: true,
                in_call: None,
                unread: None
            })
        );
        assert_eq!(
            read(Fake {
                running: None,
                ..IN_CALL
            }),
            None
        );
    }

    #[test]
    fn the_page_reads_each_state() {
        let json = |status| {
            serde_json::to_value(TeamsReading {
                revision: 2,
                status,
            })
            .unwrap()
        };
        assert_eq!(
            json(None),
            serde_json::json!({ "revision": 2, "status": null })
        );
        assert_eq!(
            json(read(Fake {
                unread: Some(Unread::items(5)),
                ..IN_CALL
            })),
            serde_json::json!({ "revision": 2, "status": {
                "running": true, "inCall": true, "unread": { "any": true, "count": 5 }
            } })
        );
    }

    #[test]
    fn reads_this_computer_without_asking_for_anything() {
        let watch = Watch::<Reading>::default();
        let worker = watch
            .follow(Wanted {
                shown: true,
                detail: true,
            })
            .unwrap();
        watch.run(
            worker,
            |_| Teams(native::Native::start()),
            |_| {
                watch.follow(Wanted::default());
            },
        );
        assert_eq!(watch.current().1, None);
    }
}
