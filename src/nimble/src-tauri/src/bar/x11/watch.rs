use std::collections::BTreeSet;
use std::os::fd::AsRawFd;
use std::sync::Mutex;
use std::time::Duration;

use tauri::AppHandle;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::randr::{ConnectionExt as _, NotifyMask};
use x11rb::protocol::xinput::{ConnectionExt as _, Device, EventMask as DeviceEvents, XIEventMask};
use x11rb::protocol::xproto::{ChangeWindowAttributesAux, ConnectionExt as _, EventMask};

use super::keyboard;
use super::server::{Connected, View, lock, with_connection};

const CHECK: Duration = Duration::from_secs(5);

static VIEW: Mutex<Option<View>> = Mutex::new(None);

pub(super) fn view() -> Option<View> {
    let known = lock(&VIEW).clone();
    known.or_else(|| {
        refresh();
        lock(&VIEW).clone()
    })
}

pub(super) fn refresh() {
    if let Some((view, _)) = with_connection(Connected::measure) {
        *lock(&VIEW) = Some(view);
    }
}

fn changed(next: View) -> bool {
    let mut known = lock(&VIEW);
    if known.as_ref() == Some(&next) {
        return false;
    }
    *known = Some(next);
    true
}

pub(super) fn start(app: &AppHandle) {
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("bar-x11-watch".into())
        .spawn(move || {
            loop {
                if let Some(x) = Connected::open() {
                    let _ = Watcher::new(&app, &x).run();
                }
                std::thread::sleep(CHECK);
            }
        });
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Due {
    clients: bool,
    displays: bool,
    active: bool,
    bars: bool,
    again: bool,
}

impl Due {
    const EVERYTHING: Self = Self {
        clients: true,
        displays: true,
        active: true,
        bars: true,
        again: true,
    };

    fn any(&self) -> bool {
        *self != Self::default()
    }
}

struct Watcher<'a> {
    app: &'a AppHandle,
    x: &'a Connected,
    clients: BTreeSet<u32>,
    fullscreen: BTreeSet<u32>,
}

impl<'a> Watcher<'a> {
    const fn new(app: &'a AppHandle, x: &'a Connected) -> Self {
        Self {
            app,
            x,
            clients: BTreeSet::new(),
            fullscreen: BTreeSet::new(),
        }
    }

    fn run(&mut self) -> Option<()> {
        self.listen()?;
        let mut due = Due::EVERYTHING;
        loop {
            while let Some(event) = self.x.conn.poll_for_event().ok()? {
                self.note(&event, &mut due);
            }
            if due.any() && super::enabled() {
                self.act(std::mem::take(&mut due));
            } else if !self.wait()? {
                due = Due::EVERYTHING;
            }
        }
    }

    fn listen(&self) -> Option<()> {
        let x = self.x;
        let root = EventMask::PROPERTY_CHANGE | EventMask::STRUCTURE_NOTIFY;
        x.conn
            .change_window_attributes(x.root, &ChangeWindowAttributesAux::new().event_mask(root))
            .ok()?;
        let displays = NotifyMask::SCREEN_CHANGE | NotifyMask::CRTC_CHANGE;
        let _ = x.conn.randr_select_input(x.root, displays);
        let presses = x
            .conn
            .xinput_xi_query_version(2, 1)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .is_some_and(|version| (version.major_version, version.minor_version) >= (2, 1));
        if presses {
            let masks = [DeviceEvents {
                deviceid: u16::from(Device::ALL_MASTER),
                mask: vec![XIEventMask::RAW_BUTTON_PRESS],
            }];
            let _ = x.conn.xinput_xi_select_events(x.root, &masks);
        }
        x.conn.flush().ok()
    }

    fn wait(&self) -> Option<bool> {
        let mut socket = libc::pollfd {
            fd: self.x.conn.stream().as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        let limit = i32::try_from(CHECK.as_millis()).unwrap_or(i32::MAX);
        let ready = unsafe { libc::poll(&raw mut socket, 1, limit) };
        if ready < 0 {
            let interrupted =
                std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted;
            return interrupted.then_some(true);
        }
        Some(ready > 0)
    }

    fn note(&self, event: &Event, due: &mut Due) {
        let atoms = &self.x.atoms;
        match event {
            Event::PropertyNotify(change) if change.window == self.x.root => {
                let named = |names: &[u32]| names.contains(&change.atom);
                due.clients |= named(&[atoms._NET_CLIENT_LIST]);
                due.active |= named(&[atoms._NET_ACTIVE_WINDOW]);
                due.displays |= named(&[
                    atoms._NET_CLIENT_LIST,
                    atoms._NET_CURRENT_DESKTOP,
                    atoms._NET_WORKAREA,
                ]);
            }
            Event::PropertyNotify(change) => {
                due.displays |= [
                    atoms._NET_WM_STATE,
                    atoms._NET_WM_STRUT,
                    atoms._NET_WM_STRUT_PARTIAL,
                ]
                .contains(&change.atom);
            }
            Event::ConfigureNotify(change) => {
                if keyboard::bars().contains(&change.window) {
                    due.bars = true;
                } else {
                    due.displays |=
                        change.window == self.x.root || self.fullscreen.contains(&change.window);
                }
            }
            Event::MapNotify(change) => {
                due.displays = true;
                due.bars |= keyboard::bars().contains(&change.window);
            }
            Event::UnmapNotify(_) | Event::RandrNotify(_) | Event::RandrScreenChangeNotify(_) => {
                due.displays = true
            }
            Event::XinputRawButtonPress(_) => super::pressed(self.app, self.x),
            _ => {}
        }
    }

    fn act(&mut self, due: Due) {
        if due.clients {
            self.follow_clients();
        }
        if due.displays
            && let Some((view, fullscreen)) = self.x.measure()
        {
            self.fullscreen = fullscreen;
            if changed(view) {
                super::redraw(self.app);
            }
        }
        if due.active {
            super::update_front_app(self.app, self.x);
            super::settle_keyboard(self.app, self.x);
        }
        if due.bars {
            super::hold_bars(self.app, due.again);
        }
    }

    fn follow_clients(&mut self) {
        let clients: BTreeSet<u32> = self
            .x
            .clients()
            .into_iter()
            .chain(keyboard::bars())
            .collect();
        let mask = ChangeWindowAttributesAux::new()
            .event_mask(EventMask::PROPERTY_CHANGE | EventMask::STRUCTURE_NOTIFY);
        for client in clients.difference(&self.clients) {
            let _ = self.x.conn.change_window_attributes(*client, &mask);
        }
        self.clients = clients;
    }
}
