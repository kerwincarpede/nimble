//! The session bus connection to the extension. Nimble owns [`OWNER`] on this
//! connection; the extension refuses callers that do not own it.

use std::sync::{Arc, Mutex};

use serde::{Serialize, de::DeserializeOwned};
use zbus::blocking::Connection;

use super::{Display, INTERFACE, OWNER, PATH, SHELL, Window, parse_displays, parse_windows};
use crate::tiling::{Rect, WindowId};

#[derive(Clone)]
pub struct Shell {
    connection: Connection,
}

static SHARED: Mutex<Option<Arc<Shell>>> = Mutex::new(None);

impl Shell {
    /// The one connection that owns Nimble's bus name, opened on first use.
    pub fn shared() -> Result<Arc<Self>, String> {
        let mut shared = SHARED.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(shell) = shared.as_ref() {
            return Ok(shell.clone());
        }
        let connection = Connection::session()
            .map_err(|error| format!("Could not reach the session bus. {error}"))?;
        connection
            .request_name(OWNER)
            .map_err(|error| format!("Another program owns {OWNER}. {error}"))?;
        let shell = Arc::new(Self { connection });
        *shared = Some(shell.clone());
        Ok(shell)
    }

    fn call<B, R>(&self, method: &str, body: &B) -> Result<R, String>
    where
        B: Serialize + zbus::zvariant::DynamicType,
        R: DeserializeOwned + zbus::zvariant::Type,
    {
        let reply = self
            .connection
            .call_method(Some(SHELL), PATH, Some(INTERFACE), method, body)
            .map_err(|error| {
                format!("Nimble's GNOME extension did not answer {method}. {error}")
            })?;
        reply.body().deserialize().map_err(|error| {
            format!("Nimble's GNOME extension sent an unreadable {method} reply. {error}")
        })
    }

    pub fn protocol(&self) -> Result<u32, String> {
        let (protocol, _version): (u32, u32) = self.call("Version", &())?;
        Ok(protocol)
    }

    pub fn displays(&self) -> Result<Vec<Display>, String> {
        parse_displays(&self.call::<_, String>("Displays", &())?)
    }

    pub fn windows(&self) -> Result<Vec<Window>, String> {
        parse_windows(&self.call::<_, String>("Windows", &())?)
    }

    pub fn focused(&self) -> Result<WindowId, String> {
        self.call("Focused", &())
    }

    pub fn pointer(&self) -> Result<(i32, i32), String> {
        self.call("Pointer", &())
    }

    pub fn move_window(&self, id: WindowId, frame: Rect) -> Result<(), String> {
        self.call("Move", &(id, frame.x, frame.y, frame.width, frame.height))
    }

    pub fn focus(&self, id: WindowId) -> Result<(), String> {
        self.call("Focus", &(id,))
    }

    pub fn set_minimised(&self, id: WindowId, minimised: bool) -> Result<(), String> {
        self.call("SetMinimised", &(id, minimised))
    }

    pub fn close(&self, id: WindowId) -> Result<(), String> {
        self.call("Close", &(id,))
    }

    /// Places one of Nimble's own windows by title. `reserve` keeps maximised
    /// windows out of its space; `focusable` false hands focus straight back.
    pub fn place_surface(
        &self,
        title: &str,
        frame: Rect,
        reserve: bool,
        focusable: bool,
    ) -> Result<(), String> {
        self.call(
            "PlaceSurface",
            &(
                title,
                frame.x,
                frame.y,
                frame.width,
                frame.height,
                reserve,
                focusable,
            ),
        )
    }

    pub fn release_surface(&self, title: &str) -> Result<(), String> {
        self.call("ReleaseSurface", &(title,))
    }

    pub fn highlight(
        &self,
        frame: Option<Rect>,
        thickness: i32,
        radius: i32,
        colour: &str,
    ) -> Result<(), String> {
        let frame = frame.unwrap_or_default();
        self.call(
            "Highlight",
            &(
                frame != Rect::default(),
                frame.x,
                frame.y,
                frame.width,
                frame.height,
                thickness,
                radius,
                colour,
            ),
        )
    }

    /// Puts back every window the extension moved or minimised.
    pub fn restore(&self) -> Result<(), String> {
        self.call("Restore", &())
    }
}
