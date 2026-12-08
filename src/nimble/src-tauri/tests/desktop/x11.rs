use std::time::Duration;

use x11rb::{
    CURRENT_TIME, NONE,
    connection::Connection,
    protocol::{
        xproto::{
            AtomEnum, BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT, ClientMessageEvent,
            ConnectionExt as _, EventMask, GrabMode, GrabStatus, ImageFormat, KEY_PRESS_EVENT,
            KEY_RELEASE_EVENT, MOTION_NOTIFY_EVENT, MapState, Window,
        },
        xtest::ConnectionExt as _,
    },
    rust_connection::RustConnection,
};

use crate::session::{Frame, Image, wait_until};

x11rb::atom_manager! {
    Atoms: AtomCookies {
        _NET_ACTIVE_WINDOW,
        _NET_CLIENT_LIST,
        _NET_FRAME_EXTENTS,
        _NET_SUPPORTING_WM_CHECK,
        _NET_WM_NAME,
        _NET_WM_STATE,
        _NET_WM_STATE_HIDDEN,
        UTF8_STRING,
    }
}

pub struct System {
    conn: RustConnection,
    root: Window,
    atoms: Atoms,
}

fn text(error: impl std::fmt::Display) -> String {
    format!("X11: {error}")
}

impl System {
    pub fn open() -> Result<Self, String> {
        let (conn, screen) = RustConnection::connect(None).map_err(text)?;
        let root = conn.setup().roots[screen].root;
        let atoms = Atoms::new(&conn).map_err(text)?.reply().map_err(text)?;
        let system = Self { conn, root, atoms };
        wait_until("a window manager is running", || {
            let check = system.atoms._NET_SUPPORTING_WM_CHECK;
            Ok(!system
                .values(system.root, check, AtomEnum::WINDOW)
                .is_empty())
        })?;
        Ok(system)
    }

    fn values(&self, window: Window, property: u32, kind: AtomEnum) -> Vec<u32> {
        self.conn
            .get_property(false, window, property, kind, 0, 4096)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .map(|reply| reply.value32().into_iter().flatten().collect())
            .unwrap_or_default()
    }

    fn title(&self, window: Window) -> String {
        self.conn
            .get_property(
                false,
                window,
                self.atoms._NET_WM_NAME,
                self.atoms.UTF8_STRING,
                0,
                1024,
            )
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .map(|reply| String::from_utf8_lossy(&reply.value).into_owned())
            .unwrap_or_default()
    }

    fn find(&self, title: &str) -> Option<Window> {
        self.values(self.root, self.atoms._NET_CLIENT_LIST, AtomEnum::WINDOW)
            .into_iter()
            .find(|window| self.title(*window) == title)
    }

    fn require(&self, title: &str) -> Result<Window, String> {
        self.find(title)
            .ok_or_else(|| format!("No window is titled {title}."))
    }

    pub fn frame(&self, title: &str) -> Result<Option<Frame>, String> {
        let Some(window) = self.find(title) else {
            return Ok(None);
        };
        let size = self
            .conn
            .get_geometry(window)
            .map_err(text)?
            .reply()
            .map_err(text)?;
        let place = self
            .conn
            .translate_coordinates(window, self.root, 0, 0)
            .map_err(text)?
            .reply()
            .map_err(text)?;
        let extents = self.values(window, self.atoms._NET_FRAME_EXTENTS, AtomEnum::CARDINAL);
        let &[left, right, top, bottom] = extents.as_slice() else {
            return Ok(None);
        };
        Ok(Some(Frame {
            x: i32::from(place.dst_x) - left as i32,
            y: i32::from(place.dst_y) - top as i32,
            width: i32::from(size.width) + (left + right) as i32,
            height: i32::from(size.height) + (top + bottom) as i32,
        }))
    }

    pub fn minimised(&self, title: &str) -> Result<bool, String> {
        let states = self.values(
            self.require(title)?,
            self.atoms._NET_WM_STATE,
            AtomEnum::ATOM,
        );
        Ok(states.contains(&self.atoms._NET_WM_STATE_HIDDEN))
    }

    pub fn shown(&self, title: &str) -> Result<bool, String> {
        let Some(window) = self.find(title) else {
            return Ok(false);
        };
        let attributes = self.conn.get_window_attributes(window).map_err(text)?;
        Ok(attributes
            .reply()
            .is_ok_and(|reply| reply.map_state == MapState::VIEWABLE))
    }

    pub fn focused(&self) -> Result<String, String> {
        let active = self.values(self.root, self.atoms._NET_ACTIVE_WINDOW, AtomEnum::WINDOW);
        Ok(active
            .first()
            .filter(|window| **window != NONE)
            .map(|window| self.title(*window))
            .unwrap_or_default())
    }

    pub fn focus(&self, title: &str) -> Result<(), String> {
        let message = ClientMessageEvent::new(
            32,
            self.require(title)?,
            self.atoms._NET_ACTIVE_WINDOW,
            [2, CURRENT_TIME, 0, 0, 0],
        );
        self.conn
            .send_event(
                false,
                self.root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                message,
            )
            .map_err(text)?
            .check()
            .map_err(text)?;
        wait_until(&format!("{title} has focus"), || {
            Ok(self.focused()? == title)
        })
    }

    pub fn allow_focus(&self, _pid: u32) -> Result<(), String> {
        Ok(())
    }

    pub fn client_point(&self, title: &str, x: i32, y: i32) -> Result<(i32, i32), String> {
        let at = self
            .conn
            .translate_coordinates(self.require(title)?, self.root, x as i16, y as i16)
            .map_err(text)?
            .reply()
            .map_err(text)?;
        Ok((i32::from(at.dst_x), i32::from(at.dst_y)))
    }

    pub fn client_fraction(&self, title: &str, x: f64, y: f64) -> Result<(i32, i32), String> {
        let size = self
            .conn
            .get_geometry(self.require(title)?)
            .map_err(text)?
            .reply()
            .map_err(text)?;
        self.client_point(
            title,
            (x * f64::from(size.width)) as i32,
            (y * f64::from(size.height)) as i32,
        )
    }

    pub fn click(&self, (x, y): (i32, i32)) -> Result<(), String> {
        self.conn
            .xtest_fake_input(
                MOTION_NOTIFY_EVENT,
                0,
                CURRENT_TIME,
                self.root,
                x as i16,
                y as i16,
                0,
            )
            .map_err(text)?
            .check()
            .map_err(text)?;
        for kind in [BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT] {
            self.conn
                .xtest_fake_input(kind, 1, CURRENT_TIME, self.root, 0, 0, 0)
                .map_err(text)?
                .check()
                .map_err(text)?;
            std::thread::sleep(Duration::from_millis(30));
        }
        Ok(())
    }

    pub fn hold_keyboard(&self, held: bool) -> Result<(), String> {
        if held {
            let status = self
                .conn
                .grab_keyboard(
                    false,
                    self.root,
                    CURRENT_TIME,
                    GrabMode::ASYNC,
                    GrabMode::ASYNC,
                )
                .map_err(text)?
                .reply()
                .map_err(text)?
                .status;
            if status != GrabStatus::SUCCESS {
                return Err("The desktop tests could not hold the keyboard.".into());
            }
            return Ok(());
        }
        self.conn
            .ungrab_keyboard(CURRENT_TIME)
            .map_err(text)?
            .check()
            .map_err(text)
    }

    pub fn tap(&self, key: &str) -> Result<(), String> {
        self.key(key, true)?;
        self.key(key, false)
    }

    pub fn key(&self, key: &str, down: bool) -> Result<(), String> {
        let symbol = match key {
            "F2" => 0xffbf,
            "F9" => 0xffc6,
            "F10" => 0xffc7,
            "Escape" => 0xff1b,
            "Backspace" => 0xff08,
            "Tab" => 0xff09,
            "Alt" => 0xffe9,
            "Control" => 0xffe3,
            "Numpad1" => 0xffb1,
            letter if matches!(letter.as_bytes(), [b'A'..=b'Z']) => {
                u32::from(letter.as_bytes()[0].to_ascii_lowercase())
            }
            _ => return Err(format!("The desktop tests cannot press {key}.")),
        };
        let setup = self.conn.setup();
        let first = setup.min_keycode;
        let mapping = self
            .conn
            .get_keyboard_mapping(first, setup.max_keycode - first + 1)
            .map_err(text)?
            .reply()
            .map_err(text)?;
        let code = mapping
            .keysyms
            .chunks(usize::from(mapping.keysyms_per_keycode.max(1)))
            .zip(first..=setup.max_keycode)
            .find_map(|(symbols, code)| symbols.contains(&symbol).then_some(code))
            .ok_or_else(|| format!("The keyboard has no {key} key."))?;
        let kind = if down {
            KEY_PRESS_EVENT
        } else {
            KEY_RELEASE_EVENT
        };
        self.conn
            .xtest_fake_input(kind, code, CURRENT_TIME, self.root, 0, 0, 0)
            .map_err(text)?
            .check()
            .map_err(text)?;
        std::thread::sleep(Duration::from_millis(30));
        Ok(())
    }

    pub fn capture(&self) -> Result<Image, String> {
        let size = self
            .conn
            .get_geometry(self.root)
            .map_err(text)?
            .reply()
            .map_err(text)?;
        let image = self
            .conn
            .get_image(
                ImageFormat::Z_PIXMAP,
                self.root,
                0,
                0,
                size.width,
                size.height,
                u32::MAX,
            )
            .map_err(text)?
            .reply()
            .map_err(text)?;
        let (pixels, _) = image.data.as_chunks::<4>();
        Ok(Image {
            width: u32::from(size.width),
            height: u32::from(size.height),
            scale: 1,
            rgb: pixels
                .iter()
                .flat_map(|[blue, green, red, _]| [*red, *green, *blue])
                .collect(),
        })
    }
}
