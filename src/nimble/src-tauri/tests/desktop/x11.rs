use std::time::Duration;

use x11rb::{
    COPY_DEPTH_FROM_PARENT, COPY_FROM_PARENT, CURRENT_TIME, NONE,
    connection::{Connection, RequestConnection as _},
    protocol::{
        xinput::{
            self, ConnectionExt as _, DEVICE_KEY_PRESS_EVENT, DEVICE_KEY_RELEASE_EVENT, Device,
            DeviceType, InputStateData,
        },
        xkb::{self, ConnectionExt as _, Group},
        xproto::{
            AtomEnum, BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT, ButtonIndex,
            ChangeWindowAttributesAux, ClientMessageEvent, ConfigureWindowAux, ConnectionExt as _,
            CreateWindowAux, EventMask, GrabMode, GrabStatus, ImageFormat, MOTION_NOTIFY_EVENT,
            MapState, ModMask, NotifyDetail, NotifyMode, PropMode, Window, WindowClass,
        },
        xtest::ConnectionExt as _,
    },
    rust_connection::RustConnection,
    wrapper::ConnectionExt as _,
};

use crate::session::{Frame, Image, Resizing, wait_until};

x11rb::atom_manager! {
    Atoms: AtomCookies {
        _NET_ACTIVE_WINDOW,
        _NET_CLIENT_LIST,
        _NET_CLIENT_LIST_STACKING,
        _NET_CLOSE_WINDOW,
        _NET_CURRENT_DESKTOP,
        _NET_NUMBER_OF_DESKTOPS,
        _NET_WM_DESKTOP,
        _NET_FRAME_EXTENTS,
        _NET_REQUEST_FRAME_EXTENTS,
        _NET_SUPPORTED,
        _NET_SUPPORTING_WM_CHECK,
        _NET_WM_NAME,
        _NET_WM_PID,
        _NET_WM_STATE,
        _NET_WM_STATE_HIDDEN,
        _NET_WM_STATE_MAXIMIZED_HORZ,
        _NET_WM_STATE_MAXIMIZED_VERT,
        _NET_WM_STATE_FULLSCREEN,
        _NET_WM_STRUT_PARTIAL,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_DOCK,
        _OPENBOX_PID,
        UTF8_STRING,
        WM_DELETE_WINDOW,
        WM_PROTOCOLS,
    }
}

pub struct System {
    conn: RustConnection,
    root: Window,
    atoms: Atoms,
    keyboard: u8,
    xtest_keyboard: u8,
    device_events: u8,
}

fn text(error: impl std::fmt::Display) -> String {
    format!("X11: {error}")
}

impl System {
    pub fn open() -> Result<Self, String> {
        let (conn, screen) = RustConnection::connect(None).map_err(text)?;
        let root = conn.setup().roots[screen].root;
        let atoms = Atoms::new(&conn).map_err(text)?.reply().map_err(text)?;
        conn.xinput_xi_query_version(2, 1)
            .map_err(text)?
            .reply()
            .map_err(text)?;
        let devices = conn
            .xinput_xi_query_device(Device::ALL)
            .map_err(text)?
            .reply()
            .map_err(text)?
            .infos;
        let keyboard = |xtest: bool| {
            devices
                .iter()
                .filter(|device| device.type_ == DeviceType::SLAVE_KEYBOARD)
                .find(|device| String::from_utf8_lossy(&device.name).contains("XTEST") == xtest)
                .and_then(|device| u8::try_from(device.deviceid).ok())
                .ok_or("The display lacks a keyboard.")
        };
        let device_events = conn
            .extension_information(xinput::X11_EXTENSION_NAME)
            .map_err(text)?
            .ok_or("The display lacks the X Input extension.")?
            .first_event;
        let system = Self {
            keyboard: keyboard(false)?,
            xtest_keyboard: keyboard(true)?,
            device_events,
            conn,
            root,
            atoms,
        };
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

    /// The titles of the windows on screen, front to back.
    pub fn stacking(&self) -> Result<Vec<String>, String> {
        Ok(self
            .values(
                self.root,
                self.atoms._NET_CLIENT_LIST_STACKING,
                AtomEnum::WINDOW,
            )
            .into_iter()
            .rev()
            .map(|window| self.title(window))
            .filter(|title| self.shown(title) == Ok(true))
            .collect())
    }

    /// How many windows the window manager lists.
    pub fn window_count(&self) -> usize {
        self.values(self.root, self.atoms._NET_CLIENT_LIST, AtomEnum::WINDOW)
            .len()
    }

    fn find_any(&self, title: &str) -> Vec<Window> {
        let children = |window: Window| {
            self.conn
                .query_tree(window)
                .ok()
                .and_then(|cookie| cookie.reply().ok())
                .map(|tree| tree.children)
                .unwrap_or_default()
        };
        children(self.root)
            .into_iter()
            .flat_map(|window| std::iter::once(window).chain(children(window)))
            .filter(|window| self.title(*window) == title)
            .collect()
    }

    pub fn struts(&self, title: &str) -> Vec<Vec<u32>> {
        self.find_any(title)
            .into_iter()
            .map(|window| self.values(window, self.atoms._NET_WM_STRUT_PARTIAL, AtomEnum::CARDINAL))
            .filter(|strut| strut.len() == 12)
            .collect()
    }

    pub fn frames(&self, title: &str) -> Vec<Frame> {
        self.find_any(title)
            .into_iter()
            .filter_map(|window| {
                let attributes = self.conn.get_window_attributes(window).ok()?.reply().ok()?;
                let size = self.conn.get_geometry(window).ok()?.reply().ok()?;
                let place = self
                    .conn
                    .translate_coordinates(window, self.root, 0, 0)
                    .ok()?
                    .reply()
                    .ok()?;
                (attributes.map_state == MapState::VIEWABLE).then(|| Frame {
                    x: i32::from(place.dst_x),
                    y: i32::from(place.dst_y),
                    width: i32::from(size.width),
                    height: i32::from(size.height),
                })
            })
            .collect()
    }

    pub fn open_panel(&self, edge: Edge, thickness: u16) -> Result<Panel, String> {
        let (conn, screen) = RustConnection::connect(None).map_err(text)?;
        let screen = &conn.setup().roots[screen];
        let (width, height) = (screen.width_in_pixels, screen.height_in_pixels);
        let (root, visual, pixel) = (screen.root, screen.root_visual, screen.white_pixel);
        let window = conn.generate_id().map_err(text)?;
        let (y, panel_width, panel_height) = match edge {
            Edge::Top => (0, width, thickness),
            Edge::Bottom => (height - thickness, width, thickness),
            Edge::Left => (0, thickness, height),
        };
        conn.create_window(
            x11rb::COPY_DEPTH_FROM_PARENT,
            window,
            root,
            0,
            y as i16,
            panel_width,
            panel_height,
            0,
            WindowClass::INPUT_OUTPUT,
            visual,
            &CreateWindowAux::new().background_pixel(pixel),
        )
        .map_err(text)?;
        conn.change_property32(
            PropMode::REPLACE,
            window,
            self.atoms._NET_WM_WINDOW_TYPE,
            AtomEnum::ATOM,
            &[self.atoms._NET_WM_WINDOW_TYPE_DOCK],
        )
        .map_err(text)?;
        let mut strut = [0u32; 12];
        let (side, length) = match edge {
            Edge::Left => (0, height),
            Edge::Top => (2, width),
            Edge::Bottom => (3, width),
        };
        strut[side] = u32::from(thickness);
        strut[5 + 2 * side] = u32::from(length) - 1;
        conn.change_property32(
            PropMode::REPLACE,
            window,
            self.atoms._NET_WM_STRUT_PARTIAL,
            AtomEnum::CARDINAL,
            &strut,
        )
        .map_err(text)?;
        conn.change_property32(
            PropMode::REPLACE,
            window,
            AtomEnum::WM_HINTS,
            AtomEnum::WM_HINTS,
            &[1, 0, 0, 0, 0, 0, 0, 0, 0],
        )
        .map_err(text)?;
        conn.map_window(window).map_err(text)?;
        conn.sync().map_err(text)?;
        wait_until("the desktop's own panel opens", || {
            Ok(self
                .conn
                .get_window_attributes(window)
                .map_err(text)?
                .reply()
                .map_err(text)?
                .map_state
                == MapState::VIEWABLE)
        })?;
        Ok(Panel { _conn: conn })
    }

    pub fn watch(&self, title: &str) -> Result<Watch, String> {
        let window = self.require(title)?;
        let (conn, _) = RustConnection::connect(None).map_err(text)?;
        conn.change_window_attributes(
            window,
            &ChangeWindowAttributesAux::new()
                .event_mask(EventMask::FOCUS_CHANGE | EventMask::STRUCTURE_NOTIFY),
        )
        .map_err(text)?;
        conn.sync().map_err(text)?;
        Ok(Watch { conn })
    }

    pub fn typing_in(&self) -> Result<String, String> {
        let mut window = self
            .conn
            .get_input_focus()
            .map_err(text)?
            .reply()
            .map_err(text)?
            .focus;
        while window > 1 && window != self.root {
            let title = self.title(window);
            if !title.is_empty() {
                return Ok(title);
            }
            window = self
                .conn
                .query_tree(window)
                .map_err(text)?
                .reply()
                .map_err(text)?
                .parent;
        }
        Ok(String::new())
    }

    pub fn ask_to_close(&self, title: &str) -> Result<(), String> {
        let window = self.require(title)?;
        let event = ClientMessageEvent::new(
            32,
            window,
            self.atoms.WM_PROTOCOLS,
            [self.atoms.WM_DELETE_WINDOW, CURRENT_TIME, 0, 0, 0],
        );
        self.conn
            .send_event(false, window, EventMask::NO_EVENT, event)
            .map_err(text)?
            .check()
            .map_err(text)
    }

    pub fn input_heights(&self, title: &str) -> Vec<(u16, u16)> {
        use x11rb::protocol::shape::{ConnectionExt as _, SK};
        self.find_any(title)
            .into_iter()
            .filter_map(|window| {
                let height = self.conn.get_geometry(window).ok()?.reply().ok()?.height;
                let shape = self
                    .conn
                    .shape_get_rectangles(window, SK::INPUT)
                    .ok()?
                    .reply()
                    .ok()?;
                let input = shape
                    .rectangles
                    .iter()
                    .map(|rect| rect.y.max(0) as u16 + rect.height)
                    .max()
                    .unwrap_or(0);
                Some((height, input))
            })
            .collect()
    }

    pub fn viewable(&self, title: &str) -> bool {
        self.find_any(title).into_iter().any(|window| {
            self.conn
                .get_window_attributes(window)
                .ok()
                .and_then(|cookie| cookie.reply().ok())
                .is_some_and(|attributes| attributes.map_state == MapState::VIEWABLE)
        })
    }

    pub fn set_fullscreen(&self, title: &str, on: bool) -> Result<(), String> {
        let window = self.require(title)?;
        let fullscreen = self.atoms._NET_WM_STATE_FULLSCREEN;
        self.message(
            window,
            self.atoms._NET_WM_STATE,
            [u32::from(on), fullscreen, 0, 1, 0],
        )?;
        self.conn.flush().map_err(text)
    }

    fn require(&self, title: &str) -> Result<Window, String> {
        self.find(title)
            .ok_or_else(|| format!("No window is titled {title}."))
    }

    pub fn id(&self, title: &str) -> Result<Window, String> {
        self.require(title)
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

    pub fn maximised(&self, title: &str) -> Result<bool, String> {
        let states = self.values(
            self.require(title)?,
            self.atoms._NET_WM_STATE,
            AtomEnum::ATOM,
        );
        Ok(states.contains(&self.atoms._NET_WM_STATE_MAXIMIZED_HORZ)
            && states.contains(&self.atoms._NET_WM_STATE_MAXIMIZED_VERT))
    }

    // X11 does not cloak windows on other desktops.
    pub fn cloaked(&self, title: &str) -> Result<bool, String> {
        self.require(title).map(|_| false)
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

    pub fn window_state(&self, title: &str) -> Result<String, String> {
        Ok(format!(
            "{title} minimised: {}, maximised: {}.",
            self.minimised(title)?,
            self.maximised(title)?
        ))
    }

    pub fn keyboard_focus(&self) -> Result<String, String> {
        let input = self
            .conn
            .get_input_focus()
            .map_err(text)?
            .reply()
            .map_err(text)?
            .focus;
        let active = self.values(self.root, self.atoms._NET_ACTIVE_WINDOW, AtomEnum::WINDOW);
        Ok(format!(
            "{:?} has focus. Active window {active:x?}, keys go to {input:x}.",
            self.focused()?
        ))
    }

    // Openbox can drop a focus request that arrives while it settles another.
    pub fn focus(&self, title: &str) -> Result<(), String> {
        wait_until(&format!("{title} has focus"), || {
            if self.focused()? == title {
                return Ok(true);
            }
            self.message(
                self.require(title)?,
                self.atoms._NET_ACTIVE_WINDOW,
                [2, CURRENT_TIME, 0, 0, 0],
            )?;
            Err(self.keyboard_focus()?)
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

    pub fn click(&self, point: (i32, i32)) -> Result<(), String> {
        self.press(point)?;
        self.lift(point)
    }

    pub fn pointer(&self) -> Result<(i32, i32), String> {
        let at = self
            .conn
            .query_pointer(self.root)
            .map_err(text)?
            .reply()
            .map_err(text)?;
        Ok((i32::from(at.root_x), i32::from(at.root_y)))
    }

    pub fn point_at(&self, (x, y): (i32, i32)) -> Result<(), String> {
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
            .map_err(text)
    }

    /// Moves to the point and holds the mouse button down there.
    pub fn press(&self, point: (i32, i32)) -> Result<(), String> {
        self.point_at(point)?;
        self.button(true)
    }

    pub fn lift(&self, _point: (i32, i32)) -> Result<(), String> {
        self.button(false)?;
        std::thread::sleep(Duration::from_millis(30));
        Ok(())
    }

    /// Presses or lets go of the left button where the pointer is.
    pub fn button(&self, down: bool) -> Result<(), String> {
        self.mouse_button(1, down)
    }

    fn right_button(&self, down: bool) -> Result<(), String> {
        self.mouse_button(3, down)
    }

    fn mouse_button(&self, button: u8, down: bool) -> Result<(), String> {
        let kind = if down {
            BUTTON_PRESS_EVENT
        } else {
            BUTTON_RELEASE_EVENT
        };
        self.conn
            .xtest_fake_input(kind, button, CURRENT_TIME, self.root, 0, 0, 0)
            .map_err(text)?
            .check()
            .map_err(text)?;
        std::thread::sleep(Duration::from_millis(30));
        Ok(())
    }

    pub fn drag_to(&self, point: (i32, i32)) -> Result<(), String> {
        self.point_at(point)
    }

    pub fn resize_with_move_key(
        &self,
        from: (i32, i32),
        path: &[(i32, i32)],
        mut after: impl FnMut(usize) -> Result<(), String>,
    ) -> Result<(), String> {
        const STEPS: i32 = 10;
        self.wait_for_the_alt_move_key()?;
        self.point_at(from)?;
        self.key("Alt", true)?;
        self.right_button(true)?;
        let mut at = from;
        let mut follow = || {
            for (index, &to) in path.iter().enumerate() {
                for step in 1..=STEPS {
                    self.point_at((
                        at.0 + (to.0 - at.0) * step / STEPS,
                        at.1 + (to.1 - at.1) * step / STEPS,
                    ))?;
                    std::thread::sleep(Duration::from_millis(20));
                }
                at = to;
                after(index)?;
            }
            Ok(())
        };
        let followed = follow();
        self.right_button(false)?;
        self.key("Alt", false)?;
        followed
    }

    pub fn wait_for_the_alt_move_key(&self) -> Result<(), String> {
        wait_until("Nimble holds the move key's drags", || {
            self.conn
                .grab_server()
                .map_err(text)?
                .check()
                .map_err(text)?;
            let free = self
                .conn
                .grab_button(
                    false,
                    self.root,
                    EventMask::BUTTON_PRESS,
                    GrabMode::ASYNC,
                    GrabMode::ASYNC,
                    NONE,
                    NONE,
                    ButtonIndex::M3,
                    ModMask::M1,
                )
                .map_err(text)
                .map(|cookie| cookie.check().is_ok());
            if free == Ok(true) {
                self.conn
                    .ungrab_button(ButtonIndex::M3, self.root, ModMask::M1)
                    .map_err(text)?;
            }
            self.conn
                .ungrab_server()
                .map_err(text)?
                .check()
                .map_err(text)?;
            free.map(|free| !free)
        })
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

    pub fn take_key(&self, modifiers: ModMask, key: &str) -> Result<(), String> {
        self.conn
            .grab_key(
                false,
                self.root,
                modifiers,
                self.key_code(key)?,
                GrabMode::ASYNC,
                GrabMode::ASYNC,
            )
            .map_err(text)?
            .check()
            .map_err(text)
    }

    pub fn tap(&self, key: &str) -> Result<(), String> {
        self.key(key, true)?;
        self.key(key, false)
    }

    pub fn hold(&self, key: &str, time: Duration) -> Result<(), String> {
        self.key(key, true)?;
        std::thread::sleep(time);
        self.key(key, false)
    }

    pub fn alt_tab(&self) -> Result<(), String> {
        let before = self.openbox_windows()?;
        self.key("Alt", true)?;
        let opened = self
            .wait_for_openbox_to_handle_earlier_events()
            .and_then(|()| self.tap("Tab"))
            .and_then(|()| {
                wait_until("the desktop's window switcher opens", || {
                    Ok(self
                        .openbox_windows()?
                        .iter()
                        .any(|window| !before.contains(window)))
                })
            });
        self.key("Alt", false)?;
        opened
    }

    pub fn alt_tab_before_nimble_reads_it(&self) -> Result<(), String> {
        let (alt, tab) = (self.key_code("Alt")?, self.key_code("Tab")?);
        self.send_key(alt, true)?;
        let ready = self.wait_for_openbox_to_handle_earlier_events();
        self.conn
            .grab_server()
            .map_err(text)?
            .check()
            .map_err(text)?;
        let sent = [(tab, true), (tab, false), (alt, false)]
            .into_iter()
            .try_for_each(|(code, down)| self.send_key(code, down));
        self.conn
            .ungrab_server()
            .map_err(text)?
            .check()
            .map_err(text)?;
        ready.and(sent)
    }

    pub fn pause_window_manager(&self, time: Duration) -> Result<(), String> {
        let pid = self.window_manager_pid()?;
        let stopped = std::process::Command::new("kill")
            .args(["-STOP", &pid])
            .status()
            .map_err(text)?;
        if !stopped.success() {
            return Err("Could not pause the window manager.".into());
        }
        std::process::Command::new("sh")
            .args([
                "-c",
                &format!("sleep {}; kill -CONT {pid}", time.as_secs_f32()),
            ])
            .spawn()
            .map(drop)
            .map_err(text)
    }

    pub fn window_manager(&self) -> Result<String, String> {
        let check = self.atoms._NET_SUPPORTING_WM_CHECK;
        self.values(self.root, check, AtomEnum::WINDOW)
            .first()
            .map(|window| self.title(*window))
            .ok_or_else(|| "No window manager is running.".into())
    }

    fn window_manager_pid(&self) -> Result<String, String> {
        match self
            .values(self.root, self.atoms._OPENBOX_PID, AtomEnum::CARDINAL)
            .first()
        {
            Some(pid) => Ok(pid.to_string()),
            None => std::env::var("NIMBLE_DESKTOP_WINDOW_MANAGER_PID").map_err(text),
        }
    }

    pub fn restart_openbox(&self, time: Duration) -> Result<(), String> {
        let windows = self.window_count();
        let pid = self.window_manager_pid()?;
        self.stop_openbox()?;
        std::thread::sleep(time);
        start_openbox_after(Duration::ZERO)?;
        wait_until("Openbox runs again", || {
            let listed = self.window_count();
            if self.window_manager_pid()? != pid && listed >= windows {
                return Ok(true);
            }
            Err(format!("It lists {listed} of {windows} windows."))
        })
    }

    pub fn log_in_with_a_late_openbox(&self, time: Duration) -> Result<(), String> {
        self.stop_openbox()?;
        for property in [
            self.atoms._NET_SUPPORTED,
            self.atoms._NET_SUPPORTING_WM_CHECK,
        ] {
            self.conn
                .delete_property(self.root, property)
                .map_err(text)?
                .check()
                .map_err(text)?;
        }
        start_openbox_after(time)
    }

    fn stop_openbox(&self) -> Result<(), String> {
        let pid = self.window_manager_pid()?;
        let killed = std::process::Command::new("kill")
            .args(["-KILL", &pid])
            .status()
            .map_err(text)?;
        if !killed.success() {
            return Err("Could not stop Openbox.".into());
        }
        let list = self.atoms._NET_CLIENT_LIST;
        self.conn
            .change_property32(PropMode::REPLACE, self.root, list, AtomEnum::WINDOW, &[])
            .map_err(text)?
            .check()
            .map_err(text)
    }

    pub fn window_manager_runs(&self) -> Result<bool, String> {
        let pid = self.window_manager_pid()?;
        let status = std::fs::read_to_string(format!("/proc/{pid}/status")).map_err(text)?;
        Ok(!status.contains("State:\tT"))
    }

    pub fn openbox_windows(&self) -> Result<Vec<Window>, String> {
        let check = self.atoms._NET_SUPPORTING_WM_CHECK;
        let manager = self
            .values(self.root, check, AtomEnum::WINDOW)
            .first()
            .copied()
            .ok_or("No window manager is running.")?;
        let client = !self.conn.setup().resource_id_mask;
        let windows = self
            .conn
            .query_tree(self.root)
            .map_err(text)?
            .reply()
            .map_err(text)?
            .children;
        Ok(windows
            .into_iter()
            .filter(|window| window & client == manager & client)
            .filter(|window| {
                self.conn
                    .get_window_attributes(*window)
                    .ok()
                    .and_then(|cookie| cookie.reply().ok())
                    .is_some_and(|reply| reply.map_state == MapState::VIEWABLE)
            })
            .collect())
    }

    fn wait_for_openbox_to_handle_earlier_events(&self) -> Result<(), String> {
        let window = self.conn.generate_id().map_err(text)?;
        self.conn
            .create_window(
                COPY_DEPTH_FROM_PARENT,
                window,
                self.root,
                0,
                0,
                1,
                1,
                0,
                WindowClass::COPY_FROM_PARENT,
                COPY_FROM_PARENT,
                &CreateWindowAux::new(),
            )
            .map_err(text)?
            .check()
            .map_err(text)?;
        let answered = self
            .message(window, self.atoms._NET_REQUEST_FRAME_EXTENTS, [0; 5])
            .and_then(|()| {
                wait_until("the desktop handles earlier events", || {
                    let extents = self.atoms._NET_FRAME_EXTENTS;
                    Ok(!self.values(window, extents, AtomEnum::CARDINAL).is_empty())
                })
            });
        self.conn
            .destroy_window(window)
            .map_err(text)?
            .check()
            .map_err(text)?;
        answered
    }

    /// The keys still down on the XTEST keyboard, where Nimble replays keys.
    pub fn replayed_keys_down(&self) -> Result<Vec<usize>, String> {
        let device = self.xtest_keyboard;
        self.conn
            .xinput_open_device(device)
            .map_err(text)?
            .reply()
            .map_err(text)?;
        let state = self
            .conn
            .xinput_query_device_state(device)
            .map_err(text)?
            .reply()
            .map_err(text)?;
        Ok(state
            .classes
            .iter()
            .filter_map(|class| match &class.data {
                InputStateData::Key(state) => Some(state.keys),
                _ => None,
            })
            .flat_map(|keys| (0..256).filter(move |key| keys[key / 8] & (1 << (key % 8)) != 0))
            .collect())
    }

    pub fn key(&self, key: &str, down: bool) -> Result<(), String> {
        self.send_key(self.key_code(key)?, down)?;
        std::thread::sleep(Duration::from_millis(30));
        Ok(())
    }

    pub fn key_at(&self, keycode: u8, down: bool) -> Result<(), String> {
        self.send_key(keycode, down)?;
        std::thread::sleep(Duration::from_millis(30));
        Ok(())
    }

    pub fn lock_layout(&self, group: Group) -> Result<(), String> {
        self.conn
            .xkb_use_extension(1, 0)
            .map_err(text)?
            .reply()
            .map_err(text)?;
        self.conn
            .xkb_latch_lock_state(
                u16::from(xkb::ID::USE_CORE_KBD),
                ModMask::default(),
                ModMask::default(),
                true,
                group,
                ModMask::default(),
                false,
                0,
            )
            .map_err(text)?
            .check()
            .map_err(text)
    }

    fn key_code(&self, key: &str) -> Result<u8, String> {
        let symbol = match key {
            "F2" => 0xffbf,
            "F8" => 0xffc5,
            "F9" => 0xffc6,
            "F10" => 0xffc7,
            "Escape" => 0xff1b,
            "CapsLock" => 0xffe5,
            "Enter" => 0xff0d,
            "Backspace" => 0xff08,
            "Tab" => 0xff09,
            "Alt" => 0xffe9,
            "Super" => 0xffeb,
            "Control" => 0xffe3,
            "Shift" => 0xffe1,
            "Numpad1" => 0xffb1,
            "Home" => 0xff50,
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
        mapping
            .keysyms
            .chunks(usize::from(mapping.keysyms_per_keycode.max(1)))
            .zip(first..=setup.max_keycode)
            .find_map(|(symbols, code)| symbols.contains(&symbol).then_some(code))
            .ok_or_else(|| format!("The keyboard has no {key} key."))
    }

    /// Presses the key on the display's own keyboard, as a person would. Nimble
    /// replays keys on the XTEST keyboard, so using that one would hide keys it
    /// leaves down.
    fn send_key(&self, code: u8, down: bool) -> Result<(), String> {
        let kind = if down {
            DEVICE_KEY_PRESS_EVENT
        } else {
            DEVICE_KEY_RELEASE_EVENT
        };
        self.conn
            .xtest_fake_input(
                self.device_events + kind,
                code,
                CURRENT_TIME,
                NONE,
                0,
                0,
                self.keyboard,
            )
            .map_err(text)?
            .check()
            .map_err(text)
    }

    pub fn chord(&self, leader: &str, cut: &str) -> Result<(), String> {
        self.key(leader, true)?;
        let result = self.tap(cut);
        result.and(self.key(leader, false))
    }

    fn message(&self, window: Window, kind: u32, data: [u32; 5]) -> Result<(), String> {
        self.conn
            .send_event(
                false,
                self.root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                ClientMessageEvent::new(32, window, kind, data),
            )
            .map_err(text)?
            .check()
            .map_err(text)
    }

    pub fn close(&self, title: &str) -> Result<(), String> {
        if let Some(window) = self.find(title) {
            self.message(
                window,
                self.atoms._NET_CLOSE_WINDOW,
                [CURRENT_TIME, 2, 0, 0, 0],
            )?;
        }
        wait_until(&format!("{title} closes"), || {
            Ok(self.find(title).is_none())
        })
    }

    pub fn keep_resizing(&self, title: &str) -> Result<Resizing, String> {
        let window = self.require(title)?;
        let (conn, _) = RustConnection::connect(None).map_err(text)?;
        Ok(Resizing::start(move |width| {
            let size = ConfigureWindowAux::new().width(width);
            conn.configure_window(window, &size).is_ok() && conn.sync().is_ok()
        }))
    }

    pub fn maximise(&self, title: &str, on: bool) -> Result<(), String> {
        self.message(
            self.require(title)?,
            self.atoms._NET_WM_STATE,
            [
                u32::from(on),
                self.atoms._NET_WM_STATE_MAXIMIZED_HORZ,
                self.atoms._NET_WM_STATE_MAXIMIZED_VERT,
                2,
                0,
            ],
        )?;
        wait_until(&format!("{title} is maximised: {on}"), || {
            Ok(self.maximised(title)? == on)
        })
    }

    /// The virtual desktop a window is on.
    pub fn desktop_of(&self, title: &str) -> Result<Option<u32>, String> {
        Ok(self
            .values(
                self.require(title)?,
                self.atoms._NET_WM_DESKTOP,
                AtomEnum::CARDINAL,
            )
            .first()
            .copied())
    }

    /// Moves a window to another virtual desktop, the way a pager does.
    pub fn send_to_desktop(&self, title: &str, index: u32) -> Result<(), String> {
        self.message(
            self.require(title)?,
            self.atoms._NET_WM_DESKTOP,
            [index, 2, 0, 0, 0],
        )?;
        wait_until(&format!("{title} moves to desktop {index}"), || {
            Ok(self.desktop_of(title)? == Some(index))
        })
    }

    pub fn current_desktop(&self) -> Result<u32, String> {
        self.values(
            self.root,
            self.atoms._NET_CURRENT_DESKTOP,
            AtomEnum::CARDINAL,
        )
        .first()
        .copied()
        .ok_or_else(|| "X11 did not report its current desktop.".into())
    }

    fn switch_desktop(&self, index: u32) -> Result<(), String> {
        if self.current_desktop()? == index {
            return Ok(());
        }
        self.message(
            self.root,
            self.atoms._NET_CURRENT_DESKTOP,
            [index, CURRENT_TIME, 0, 0, 0],
        )?;
        wait_until("the X11 virtual desktop changes", || {
            Ok(self.current_desktop()? == index)
        })
    }

    pub fn virtual_desktop(&self, original_window: &str) -> Result<VirtualDesktop<'_>, String> {
        let original = self.current_desktop()?;
        let count = self.values(
            self.root,
            self.atoms._NET_NUMBER_OF_DESKTOPS,
            AtomEnum::CARDINAL,
        );
        if count.first().is_none_or(|count| *count < 2) {
            return Err("The X11 window manager needs at least two virtual desktops.".into());
        }
        if !self.is_on_current_desktop(original_window)? {
            return Err(format!("{original_window} is off the original desktop."));
        }
        self.switch_desktop(u32::from(original == 0))?;
        Ok(VirtualDesktop {
            system: self,
            original,
        })
    }

    pub fn is_on_current_desktop(&self, title: &str) -> Result<bool, String> {
        let desktop = self.values(
            self.require(title)?,
            self.atoms._NET_WM_DESKTOP,
            AtomEnum::CARDINAL,
        );
        Ok(desktop.first() == Some(&self.current_desktop()?))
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

#[derive(Clone, Copy)]
pub enum Edge {
    Top,
    Bottom,
    Left,
}

pub struct KeyboardLayout(());

impl KeyboardLayout {
    pub fn set(layout: &str) -> Result<Self, String> {
        set_keyboard_layout(layout)?;
        Ok(Self(()))
    }
}

impl Drop for KeyboardLayout {
    fn drop(&mut self) {
        let _ = set_keyboard_layout("us");
    }
}

fn start_openbox_after(time: Duration) -> Result<(), String> {
    std::process::Command::new("sh")
        .args([
            "-c",
            "sleep \"$0\"; exec openbox --config-file /etc/xdg/openbox/rc.xml",
            &time.as_secs_f32().to_string(),
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(drop)
        .map_err(text)
}

fn set_keyboard_layout(layout: &str) -> Result<(), String> {
    let set = std::process::Command::new("setxkbmap")
        .arg(layout)
        .output()
        .map_err(|error| format!("Could not run setxkbmap: {error}"))?;
    if set.status.success() {
        return Ok(());
    }
    Err(format!(
        "setxkbmap could not set {layout}: {}",
        String::from_utf8_lossy(&set.stderr)
    ))
}

pub struct Panel {
    _conn: RustConnection,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Seen {
    pub lost_focus: usize,
    pub heights: Vec<u16>,
}

pub struct Watch {
    conn: RustConnection,
}

impl Watch {
    pub fn seen(&self) -> Result<Seen, String> {
        use x11rb::protocol::Event;
        self.conn.sync().map_err(text)?;
        let mut seen = Seen::default();
        while let Some(event) = self.conn.poll_for_event().map_err(text)? {
            match event {
                Event::FocusOut(lost)
                    if matches!(lost.mode, NotifyMode::NORMAL | NotifyMode::WHILE_GRABBED)
                        && lost.detail != NotifyDetail::INFERIOR
                        && lost.detail != NotifyDetail::POINTER =>
                {
                    seen.lost_focus += 1;
                }
                Event::ConfigureNotify(moved) => seen.heights.push(moved.height),
                _ => {}
            }
        }
        seen.heights.dedup();
        Ok(seen)
    }
}

pub struct VirtualDesktop<'a> {
    system: &'a System,
    original: u32,
}

impl VirtualDesktop<'_> {
    pub fn return_to_original(&mut self, other_window: &str) -> Result<(), String> {
        if !self.system.is_on_current_desktop(other_window)? {
            return Err(format!("{other_window} is off the second desktop."));
        }
        self.system.switch_desktop(self.original)
    }

    pub fn finish(self) -> Result<(), String> {
        self.system.switch_desktop(self.original)
    }
}

impl Drop for VirtualDesktop<'_> {
    fn drop(&mut self) {
        let _ = self.system.switch_desktop(self.original);
    }
}

pub enum Process {
    Known,
    Missing,
    Unknown,
    Of(u32),
}

pub struct AppWindow {
    conn: std::sync::Arc<RustConnection>,
    window: Window,
    atoms: Atoms,
}

impl AppWindow {
    pub fn open(system: &System, title: &str, process: Process) -> Result<Self, String> {
        let (conn, screen) = RustConnection::connect(None).map_err(text)?;
        let screen = &conn.setup().roots[screen];
        let (root, visual, pixel) = (screen.root, screen.root_visual, screen.white_pixel);
        let window = conn.generate_id().map_err(text)?;
        conn.create_window(
            COPY_DEPTH_FROM_PARENT,
            window,
            root,
            40,
            40,
            400,
            280,
            0,
            WindowClass::INPUT_OUTPUT,
            visual,
            &CreateWindowAux::new()
                .background_pixel(pixel)
                .event_mask(EventMask::PROPERTY_CHANGE),
        )
        .map_err(text)?;
        conn.change_property8(
            PropMode::REPLACE,
            window,
            system.atoms._NET_WM_NAME,
            system.atoms.UTF8_STRING,
            title.as_bytes(),
        )
        .map_err(text)?;
        conn.change_property32(
            PropMode::REPLACE,
            window,
            AtomEnum::WM_HINTS,
            AtomEnum::WM_HINTS,
            &[1, 1, 0, 0, 0, 0, 0, 0, 0],
        )
        .map_err(text)?;
        let pid = match process {
            Process::Known => Some(std::process::id()),
            Process::Unknown => Some(u32::MAX / 2),
            Process::Of(pid) => Some(pid),
            Process::Missing => None,
        };
        if let Some(pid) = pid {
            conn.change_property32(
                PropMode::REPLACE,
                window,
                system.atoms._NET_WM_PID,
                AtomEnum::CARDINAL,
                &[pid],
            )
            .map_err(text)?;
        }
        let app = Self {
            conn: std::sync::Arc::new(conn),
            window,
            atoms: system.atoms,
        };
        app.set_class("nimble-test-app")?;
        app.conn.map_window(window).map_err(text)?;
        app.conn.sync().map_err(text)?;
        wait_until(&format!("{title} opens"), || system.shown(title))?;
        Ok(app)
    }

    pub fn set_class(&self, class: &str) -> Result<(), String> {
        self.conn
            .change_property8(
                PropMode::REPLACE,
                self.window,
                AtomEnum::WM_CLASS,
                AtomEnum::STRING,
                format!("{class}\0{class}\0").as_bytes(),
            )
            .map_err(text)?;
        self.conn.sync().map_err(text)
    }

    pub fn blocked_behind(&self, other: Option<&Self>) -> Result<(), String> {
        let property = AtomEnum::WM_TRANSIENT_FOR;
        match other {
            Some(other) => self.conn.change_property32(
                PropMode::REPLACE,
                self.window,
                property,
                AtomEnum::WINDOW,
                &[other.window],
            ),
            None => self.conn.delete_property(self.window, property.into()),
        }
        .map_err(text)?;
        self.conn.sync().map_err(text)
    }

    pub fn leaves_for_the_tray_when_minimised(&self) {
        let conn = self.conn.clone();
        let (window, state, hidden) = (
            self.window,
            self.atoms._NET_WM_STATE,
            self.atoms._NET_WM_STATE_HIDDEN,
        );
        std::thread::spawn(move || {
            while let Ok(event) = conn.wait_for_event() {
                let x11rb::protocol::Event::PropertyNotify(change) = event else {
                    continue;
                };
                let minimised = change.atom == state
                    && conn
                        .get_property(false, window, state, AtomEnum::ATOM, 0, 64)
                        .ok()
                        .and_then(|cookie| cookie.reply().ok())
                        .is_some_and(|reply| {
                            reply
                                .value32()
                                .is_some_and(|mut states| states.any(|state| state == hidden))
                        });
                if minimised {
                    let _ = x11rb::protocol::xproto::ConnectionExt::unmap_window(&*conn, window);
                    let _ = conn.send_event(
                        false,
                        conn.setup().roots[0].root,
                        EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                        x11rb::protocol::xproto::UnmapNotifyEvent {
                            response_type: x11rb::protocol::xproto::UNMAP_NOTIFY_EVENT,
                            sequence: 0,
                            event: conn.setup().roots[0].root,
                            window,
                            from_configure: false,
                        },
                    );
                    let _ = conn.flush();
                }
            }
        });
    }

    pub fn opens_from_the_tray(&self) -> Result<(), String> {
        self.conn.map_window(self.window).map_err(text)?;
        self.conn.sync().map_err(text)?;
        wait_until("the app opens from the tray", || self.mapped())
    }

    pub fn mapped(&self) -> Result<bool, String> {
        Ok(self
            .conn
            .get_window_attributes(self.window)
            .map_err(text)?
            .reply()
            .map_err(text)?
            .map_state
            == MapState::VIEWABLE)
    }
}

impl Drop for AppWindow {
    fn drop(&mut self) {
        let _ = self.conn.destroy_window(self.window);
        let _ = self.conn.flush();
    }
}
