//! The tiling backend for GNOME Wayland, carried out by Nimble's extension.
//! Hidden Workspace windows are minimised, so they stay reachable from the
//! dock and overview if Nimble or the extension stops.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use super::{PROTOCOL, Window, client::Shell, stat_start};
use crate::tiling::{
    Desktop, FocusedWindowApp, Hiding, Move, Observed, Rect, Support, WindowId,
    isolation::{Identity, IdentityError, Topology},
};

pub struct GnomeDesktop {
    shell: Arc<Shell>,
    known: BTreeMap<WindowId, Window>,
}

impl GnomeDesktop {
    /// The backend, when the extension is running and speaks this protocol.
    pub fn connect() -> Option<Self> {
        if !super::in_gnome_wayland() {
            return None;
        }
        let shell = Shell::shared().ok()?;
        (shell.protocol().ok()? == PROTOCOL).then(|| Self {
            shell,
            known: BTreeMap::new(),
        })
    }

    fn refresh(&mut self) -> Result<&BTreeMap<WindowId, Window>, String> {
        self.known = self
            .shell
            .windows()?
            .into_iter()
            .map(|window| (window.id, window))
            .collect();
        Ok(&self.known)
    }

    fn fresh(&self, id: WindowId) -> Result<Window, String> {
        self.shell
            .windows()?
            .into_iter()
            .find(|window| window.id == id)
            .ok_or_else(|| "The window closed.".into())
    }
}

fn process_start(pid: i32) -> Option<u64> {
    stat_start(&std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?)
}

impl Desktop for GnomeDesktop {
    fn support(&self) -> Support {
        // Dragging tiled windows and retiling animation are out of scope here.
        Support {
            management: true,
            layout: true,
            drag: false,
            animation: false,
            automation: true,
        }
    }

    fn hiding(&self) -> Hiding {
        Hiding::Minimise
    }

    fn minimised(&self, id: WindowId) -> Result<bool, String> {
        Ok(self.fresh(id)?.minimised)
    }

    fn set_minimised(&mut self, id: WindowId, minimised: bool) -> Result<(), String> {
        self.shell.set_minimised(id, minimised)
    }

    fn windows(&mut self) -> Result<Vec<Observed>, String> {
        Ok(self
            .refresh()?
            .values()
            .filter(|window| window.manageable() && !window.minimised)
            .map(Window::observed)
            .collect())
    }

    fn focused(&self) -> Result<WindowId, String> {
        match self.shell.focused()? {
            0 => Err("No eligible focused window.".into()),
            id => Ok(id),
        }
    }

    fn focused_window_app(&self) -> Option<FocusedWindowApp> {
        let id = self.shell.focused().ok().filter(|id| *id != 0)?;
        let window = self.fresh(id).ok()?;
        Some(FocusedWindowApp {
            window: window.manageable().then_some(id),
            name: Some(window.app_name()),
            bundle_id: None,
            app_ids: window.observed().app_ids,
        })
    }

    fn pointer(&self) -> Option<(i32, i32)> {
        self.shell.pointer().ok()
    }

    fn live_frame(&self, id: WindowId) -> Result<Rect, String> {
        Ok(self.fresh(id)?.frame.into())
    }

    fn focus(&self, id: WindowId) -> Result<(), String> {
        self.shell.focus(id)
    }

    fn close(&self, id: WindowId) -> Result<(), String> {
        self.shell.close(id)
    }

    fn known_ids(&self) -> Option<BTreeSet<WindowId>> {
        Some(self.known.keys().copied().collect())
    }

    fn isolation_topology(&self) -> Result<Topology, String> {
        let displays = self.shell.displays()?;
        if displays.is_empty() {
            return Err("No display is available for Workspace recovery.".into());
        }
        Ok(displays
            .iter()
            .map(|display| {
                (
                    u32::try_from(display.index).unwrap_or(u32::MAX),
                    display.frame.into(),
                )
            })
            .collect())
    }

    fn isolation_identity(&self, id: WindowId) -> Result<Identity, IdentityError> {
        let number = u32::try_from(id).map_err(|_| IdentityError::Window {
            number: None,
            reason: "This window has no recoverable identity.",
        })?;
        let window = self.fresh(id).map_err(|_| IdentityError::Window {
            number: Some(number),
            reason: "The window closed.",
        })?;
        let started = process_start(window.pid).ok_or(IdentityError::Window {
            number: Some(number),
            reason: "This window has no recoverable identity.",
        })?;
        Ok(Identity {
            pid: window.pid,
            started: (started, 0),
            bundle_id: window.desktop_id().unwrap_or_default(),
            identifier: window.wm_class.clone(),
            number,
        })
    }

    fn resolve_isolation(
        &mut self,
        identity: &Identity,
    ) -> Result<Option<(WindowId, Rect)>, IdentityError> {
        // Mutter keeps window ids for the whole session, so after a crash the
        // same id still names the same window if its process is unchanged.
        let id = WindowId::from(identity.number);
        let windows = self.refresh().map_err(IdentityError::Read)?;
        let Some(window) = windows.get(&id) else {
            return Ok(None);
        };
        if window.pid != identity.pid
            || process_start(window.pid) != Some(identity.started.0)
            || window.wm_class != identity.identifier
        {
            return Ok(None);
        }
        Ok(Some((id, window.frame.into())))
    }

    fn isolation_window_visible(&self, identity: &Identity, _: &Topology) -> bool {
        self.fresh(WindowId::from(identity.number))
            .is_ok_and(|window| !window.minimised)
    }

    fn apply(&mut self, moves: &[Move]) {
        for change in moves {
            if let Err(error) = self.shell.move_window(change.id, change.frame) {
                eprintln!("Nimble could not move a GNOME window. {error}");
            }
        }
    }
}
