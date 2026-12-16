use x11rb::{
    connection::Connection,
    protocol::xproto::{Atom, AtomEnum, ClientMessageEvent, ConnectionExt as _, EventMask},
    rust_connection::RustConnection,
};

use super::super::unread::Unread;
use crate::{
    tiling::{
        WindowId,
        x11_desktop::{connect, x11_session},
    },
    wayland::compositor,
};

const APP: &str = "teams-for-linux";
const WEB_APP: [&str; 4] = [
    "cifhbcnohmdccbgoicgdjpfamggdegmo",
    "teams.microsoft.com",
    "teams.cloud.microsoft",
    "teams.live.com",
];
const PAGE: &str = " | Microsoft Teams";
const AFTER_PAGE: [&str; 4] = [" - ", " — ", " – ", " and "];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Form {
    App,
    WebApp,
    Browser,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Window {
    pub id: WindowId,
    pub class: String,
    pub form: Form,
    title: String,
    minimised: bool,
}

pub(super) fn form_of_class(class: &str) -> Option<Form> {
    let class = class.to_ascii_lowercase().replace('_', "-");
    if class.contains(APP) {
        Some(Form::App)
    } else {
        WEB_APP
            .iter()
            .any(|name| class.contains(name))
            .then_some(Form::WebApp)
    }
}

fn shows_page(title: &str) -> bool {
    title.match_indices(PAGE).any(|(at, _)| {
        let rest = &title[at + PAGE.len()..];
        rest.is_empty() || AFTER_PAGE.iter().any(|next| rest.starts_with(next))
    })
}

fn teams_window(id: WindowId, classes: &[&str], title: &str, minimised: bool) -> Option<Window> {
    let form = classes
        .iter()
        .filter_map(|class| form_of_class(class))
        .min()
        .or_else(|| shows_page(title).then_some(Form::Browser))?;
    Some(Window {
        id,
        class: classes
            .iter()
            .find(|class| !class.is_empty())
            .map(|class| (*class).to_owned())
            .unwrap_or_default(),
        form,
        title: title.to_owned(),
        minimised,
    })
}

pub(super) fn unread(windows: &[Window]) -> Option<Unread> {
    windows
        .iter()
        .filter(|window| !window.title.trim().is_empty())
        .map(|window| Unread::in_title(&window.title))
        .max_by_key(|unread| unread.count())
}

#[derive(Default)]
pub(super) struct Desktop {
    x11: Option<X11>,
}

impl Desktop {
    pub fn teams(&mut self) -> Option<Vec<Window>> {
        if x11_session() {
            if self.x11.is_none() {
                self.x11 = X11::open();
            }
            let windows = self.x11.as_ref()?.teams();
            if windows.is_none() {
                self.x11 = None;
            }
            return windows;
        }
        let windows = compositor()?.windows().ok()?;
        Some(
            windows
                .iter()
                .filter(|window| !window.nimble)
                .filter_map(|window| {
                    teams_window(
                        window.id,
                        &[&window.app_id, &window.wm_class],
                        &window.title,
                        window.minimised,
                    )
                })
                .collect(),
        )
    }

    pub fn focus(&self, window: &Window) -> Result<(), String> {
        if let Some(x11) = &self.x11 {
            return x11.focus(window.id);
        }
        let compositor = compositor().ok_or("Could not reach your desktop to show Teams.")?;
        if window.minimised {
            compositor.set_minimised(window.id, false)?;
        }
        compositor.focus(window.id)
    }
}

x11rb::atom_manager! {
    Atoms: AtomCookies {
        _NET_ACTIVE_WINDOW,
        _NET_CLIENT_LIST,
        _NET_WM_NAME,
        UTF8_STRING,
    }
}

const PAGER: u32 = 2;

struct X11 {
    conn: RustConnection,
    root: u32,
    atoms: Atoms,
}

impl X11 {
    fn open() -> Option<Self> {
        let (conn, root, _) = connect()?;
        let atoms = Atoms::new(&conn).ok()?.reply().ok()?;
        Some(Self { conn, root, atoms })
    }

    fn teams(&self) -> Option<Vec<Window>> {
        let clients = self
            .conn
            .get_property(
                false,
                self.root,
                self.atoms._NET_CLIENT_LIST,
                AtomEnum::WINDOW,
                0,
                65_536,
            )
            .ok()?
            .reply()
            .ok()?;
        let property = |window: u32, name: Atom, kind: Atom| {
            self.conn
                .get_property(false, window, name, kind, 0, 1024)
                .ok()
        };
        let pending: Vec<_> = clients
            .value32()
            .into_iter()
            .flatten()
            .map(|window| {
                (
                    window,
                    property(window, AtomEnum::WM_CLASS.into(), AtomEnum::STRING.into()),
                    property(window, self.atoms._NET_WM_NAME, self.atoms.UTF8_STRING),
                )
            })
            .collect();
        let windows = pending
            .into_iter()
            .filter_map(|(window, class, title)| {
                let class = class.and_then(|cookie| cookie.reply().ok())?.value;
                let title = title
                    .and_then(|cookie| cookie.reply().ok())
                    .map(|reply| String::from_utf8_lossy(&reply.value).into_owned())
                    .unwrap_or_default();
                let class = String::from_utf8_lossy(&class);
                let mut parts = class.split('\0');
                let instance = parts.next().unwrap_or_default();
                let class = parts.next().unwrap_or_default();
                teams_window(WindowId::from(window), &[class, instance], &title, false)
            })
            .collect();
        Some(windows)
    }

    fn focus(&self, id: WindowId) -> Result<(), String> {
        let error = |_| "Could not show the Teams window.".to_owned();
        let window = u32::try_from(id).map_err(error)?;
        let message = ClientMessageEvent::new(
            32,
            window,
            self.atoms._NET_ACTIVE_WINDOW,
            [PAGER, x11rb::CURRENT_TIME, 0, 0, 0],
        );
        self.conn
            .send_event(
                false,
                self.root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                message,
            )
            .and_then(|_| self.conn.flush())
            .map_err(|_| "Could not show the Teams window.".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form(class: &str, title: &str) -> Option<Form> {
        teams_window(1, &[class], title, false).map(|window| window.form)
    }

    #[test]
    fn finds_teams_as_an_app_a_web_app_and_a_browser_tab() {
        let pwa = "msedge-_cifhbcnohmdccbgoicgdjpfamggdegmo-Default";
        assert_eq!(form("teams-for-linux", ""), Some(Form::App));
        assert_eq!(
            form("com.github.IsmaelMartinez.teams_for_linux", ""),
            Some(Form::App)
        );
        assert_eq!(form(pwa, "Calendar"), Some(Form::WebApp));
        assert_eq!(
            form("chrome-teams.microsoft.com__-Default", ""),
            Some(Form::WebApp)
        );
        for title in [
            "(2) Chat | Microsoft Teams",
            "Chat | Microsoft Teams - Google Chrome",
            "Chat | Microsoft Teams — Mozilla Firefox",
            "Chat | Microsoft Teams and 3 more pages - Microsoft Edge",
        ] {
            assert_eq!(form("browser", title), Some(Form::Browser), "{title}");
        }
        for title in [
            "Microsoft Teams - Wikipedia",
            "Guide | Microsoft Teams help",
            "",
        ] {
            assert_eq!(form("browser", title), None, "{title}");
        }
    }

    #[test]
    fn unread_comes_from_the_window_that_shows_the_most() {
        let window = |title| teams_window(1, &["teams-for-linux"], title, false).unwrap();
        let (chat, meeting) = (
            window("(4) Chat | Microsoft Teams"),
            window("Standup | Microsoft Teams"),
        );
        assert_eq!(unread(&[meeting.clone(), chat]), Some(Unread::items(4)));
        assert_eq!(unread(&[meeting]), Some(Unread::NONE));
        assert_eq!(unread(&[window("")]), None, "a title it cannot read");
        assert_eq!(unread(&[]), None, "only a tray icon is left");
    }
}
