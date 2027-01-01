use std::{
    fs::{DirBuilder, File, OpenOptions},
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::PathBuf,
    sync::Arc,
    time::Duration,
};

use serde::{Serialize, de::DeserializeOwned};
use zbus::Connection;

use super::{Inbox, KWin, Message};
use crate::wayland::runtime::wait;

const NAME: &str = "org.kde.KWin";
const SCRIPTING: &str = "/Scripting";
pub(super) const PATH: &str = "/com/kerwincarpede/nimble/KWin";
pub(super) const INTERFACE: &str = "com.kerwincarpede.nimble.KWin";
const CALL_TIMEOUT: Duration = Duration::from_secs(3);

struct Listener {
    inbox: Arc<Inbox>,
}

impl Listener {
    fn take(&self, header: &zbus::message::Header<'_>, message: Message, token: &str, json: &str) {
        if let Some(sender) = header.sender() {
            self.inbox.receive(sender.as_str(), message, token, json);
        }
    }
}

#[zbus::interface(name = "com.kerwincarpede.nimble.KWin", spawn = false)]
impl Listener {
    fn snapshot(&self, #[zbus(header)] header: zbus::message::Header<'_>, token: &str, json: &str) {
        self.take(&header, Message::Snapshot, token, json);
    }

    fn moved(&self, #[zbus(header)] header: zbus::message::Header<'_>, token: &str, json: &str) {
        self.take(&header, Message::Moved, token, json);
    }

    fn resized(&self, #[zbus(header)] header: zbus::message::Header<'_>, token: &str, json: &str) {
        self.take(&header, Message::Resized, token, json);
    }

    fn done(&self, #[zbus(header)] header: zbus::message::Header<'_>, token: &str, json: &str) {
        self.take(&header, Message::Done, token, json);
    }
}

pub(super) struct SessionBus {
    connection: Connection,
    folder: PathBuf,
}

impl SessionBus {
    pub(super) fn open(inbox: Arc<Inbox>) -> Result<Self, String> {
        let connection = wait(async {
            zbus::connection::Builder::session()?
                .method_timeout(CALL_TIMEOUT)
                .serve_at(PATH, Listener { inbox })?
                .build()
                .await
        })
        .map_err(|error| format!("Could not reach the session bus. {error}"))?;
        let runtime = std::env::var_os("XDG_RUNTIME_DIR")
            .filter(|path| !path.is_empty())
            .ok_or("XDG_RUNTIME_DIR is not set.")?;
        Ok(Self {
            connection,
            folder: PathBuf::from(runtime).join("nimble-kwin-scripts"),
        })
    }

    fn call<B, R>(&self, path: &str, interface: &str, method: &str, body: &B) -> Result<R, String>
    where
        B: Serialize + zbus::zvariant::DynamicType + Sync,
        R: DeserializeOwned + zbus::zvariant::Type,
    {
        let reply =
            wait(
                self.connection
                    .call_method(Some(NAME), path, Some(interface), method, body),
            )
            .map_err(|error| format!("KWin did not answer {method}. {error}"))?;
        reply
            .body()
            .deserialize()
            .map_err(|error| format!("KWin sent an unreadable {method} reply. {error}"))
    }

    fn scripting<B, R>(&self, method: &str, body: &B) -> Result<R, String>
    where
        B: Serialize + zbus::zvariant::DynamicType + Sync,
        R: DeserializeOwned + zbus::zvariant::Type,
    {
        self.call(SCRIPTING, "org.kde.kwin.Scripting", method, body)
    }

    fn write(&self, script: &str, source: &str) -> std::io::Result<PathBuf> {
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&self.folder)?;
        let path = self.folder.join(format!("{script}.js"));
        let _ = std::fs::remove_file(&path);
        let mut file: File = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)?;
        file.write_all(source.as_bytes())?;
        Ok(path)
    }
}

impl KWin for SessionBus {
    fn name(&self) -> String {
        self.connection
            .unique_name()
            .map(ToString::to_string)
            .unwrap_or_default()
    }

    fn owner(&self) -> Option<(String, i32)> {
        wait(async {
            let bus = zbus::fdo::DBusProxy::new(&self.connection).await.ok()?;
            let owner = bus.get_name_owner(NAME.try_into().ok()?).await.ok()?;
            let pid = bus
                .get_connection_unix_process_id(owner.inner().clone().into())
                .await
                .ok()?;
            Some((owner.to_string(), i32::try_from(pid).ok()?))
        })
    }

    fn about(&self) -> Result<String, String> {
        self.call("/KWin", NAME, "supportInformation", &())
    }

    fn run(&self, script: &str, source: &str) -> Result<(), String> {
        self.unload(script);
        let path = self
            .write(script, source)
            .map_err(|error| format!("Could not write a script for KWin. {error}"))?;
        let id: i32 = self.scripting("loadScript", &(path.to_string_lossy().as_ref(), script))?;
        if id < 0 {
            return Err("KWin did not load Nimble's script.".into());
        }
        self.scripting("start", &())
    }

    fn unload(&self, script: &str) {
        let _ = self.scripting::<_, bool>("unloadScript", &(script,));
        let _ = std::fs::remove_file(self.folder.join(format!("{script}.js")));
    }

    fn loaded(&self, script: &str) -> bool {
        self.scripting("isScriptLoaded", &(script,))
            .unwrap_or(false)
    }
}
