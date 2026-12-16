mod microphone;
mod process;
mod taskbar;

use ::windows::Win32::System::Com::{
    COINIT_DISABLE_OLE1DDE, COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize,
};
use tauri::AppHandle;

use super::{Probe, launch, unread::Unread};
use crate::{runtime::action::AppId, workspace::LeaderAppWindows};

const FAMILY: &str = "MSTeams_8wekyb3d8bbwe";
const APP: &str = "MSTeams_8wekyb3d8bbwe!MSTeams";

pub(super) struct Native {
    taskbar: Option<taskbar::Taskbar>,
    _com: Com,
}

struct Com(bool);

impl Com {
    fn start() -> Self {
        Self(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED | COINIT_DISABLE_OLE1DDE) }.is_ok())
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

impl Native {
    pub fn start() -> Self {
        Self {
            _com: Com::start(),
            taskbar: None,
        }
    }
}

impl Probe for Native {
    fn running(&mut self) -> Option<bool> {
        process::is_running()
    }

    fn in_call(&mut self) -> Option<bool> {
        microphone::in_use()
    }

    fn unread(&mut self) -> Option<Unread> {
        if self.taskbar.is_none() {
            self.taskbar = taskbar::Taskbar::open().ok();
        }
        self.taskbar
            .as_ref()?
            .statuses()
            .iter()
            .find_map(|status| Unread::on_taskbar(status))
    }
}

pub(super) fn open(app: &AppHandle) -> Result<(), String> {
    let teams = AppId::Aumid { id: APP.into() };
    crate::foreground::share();
    if LeaderAppWindows::default().run(app, &teams, false)? {
        return Ok(());
    }
    launch(teams)
}
