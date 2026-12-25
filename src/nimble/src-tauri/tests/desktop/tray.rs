use std::sync::{Arc, Mutex};

use crate::session::wait_until;

const NAME: &str = "org.kde.StatusNotifierWatcher";
const PATH: &str = "/StatusNotifierWatcher";

type Icons = Arc<Mutex<Vec<String>>>;

struct Watcher(Icons);

#[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
impl Watcher {
    fn register_status_notifier_item(&self, service: String) {
        self.0.lock().unwrap().push(service);
    }

    fn register_status_notifier_host(&self, _service: String) {}

    #[zbus(property)]
    fn registered_status_notifier_items(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }

    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn protocol_version(&self) -> i32 {
        0
    }
}

pub struct Tray {
    icons: Icons,
    _connection: zbus::blocking::Connection,
}

impl Tray {
    pub fn start() -> Result<Self, String> {
        let icons = Icons::default();
        let connection = zbus::blocking::connection::Builder::session()
            .and_then(|builder| builder.serve_at(PATH, Watcher(icons.clone())))
            .and_then(|builder| builder.name(NAME))
            .and_then(zbus::blocking::connection::Builder::build)
            .map_err(|error| format!("The stand-in tray did not start. {error}"))?;
        Ok(Self {
            icons,
            _connection: connection,
        })
    }

    pub fn has_an_icon(&self) -> Result<(), String> {
        wait_until("Nimble's icon is in the tray", || {
            Ok(!self.icons.lock().unwrap().is_empty())
        })
    }
}
