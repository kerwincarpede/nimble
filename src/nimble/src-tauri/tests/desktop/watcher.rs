use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::os::fd::AsFd;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use wayland_client::backend::ObjectId;
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_registry::WlRegistry, wl_seat::WlSeat};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, delegate_noop, event_created_child,
};
use wayland_protocols_wlr::data_control::v1::client::{
    zwlr_data_control_device_v1::{self as device, ZwlrDataControlDeviceV1 as Device},
    zwlr_data_control_manager_v1::ZwlrDataControlManagerV1 as Manager,
    zwlr_data_control_offer_v1::{self as offer, ZwlrDataControlOfferV1 as Offer},
};

const STARTS_A_PROGRAM: Duration = Duration::from_millis(40);
const LOOKS_EVERY: Duration = Duration::from_millis(5);

pub struct ClipboardManager {
    kept: Arc<Mutex<Vec<String>>>,
    stop: Arc<AtomicBool>,
}

impl ClipboardManager {
    pub fn start() -> Result<Self, String> {
        let conn = Connection::connect_to_env().map_err(|error| error.to_string())?;
        let (globals, mut queue) =
            registry_queue_init::<Watch>(&conn).map_err(|error| error.to_string())?;
        let handle = queue.handle();
        let seat: WlSeat = globals
            .bind(&handle, 1..=1, ())
            .map_err(|error| error.to_string())?;
        let manager: Manager = globals
            .bind(&handle, 1..=1, ())
            .map_err(|error| error.to_string())?;
        let device = manager.get_data_device(&seat, &handle, ());
        let manager = Self {
            kept: Arc::default(),
            stop: Arc::default(),
        };
        let (kept, stop) = (manager.kept.clone(), manager.stop.clone());
        let mut watch = Watch::default();
        queue
            .roundtrip(&mut watch)
            .map_err(|error| error.to_string())?;
        std::thread::spawn(move || {
            while !stop.load(SeqCst) && queue.roundtrip(&mut watch).is_ok() {
                if let Some(text) = watch.new.take().and_then(|new| watch.read(&conn, &new)) {
                    kept.lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push(text);
                }
                std::thread::sleep(LOOKS_EVERY);
            }
            device.destroy();
            let _ = conn.flush();
        });
        Ok(manager)
    }

    pub fn times_kept(&self, text: &str) -> usize {
        self.kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|kept| *kept == text)
            .count()
    }
}

impl Drop for ClipboardManager {
    fn drop(&mut self) {
        self.stop.store(true, SeqCst);
    }
}

#[derive(Default)]
struct Watch {
    texts: HashMap<ObjectId, String>,
    new: Option<Offer>,
}

impl Watch {
    fn read(&mut self, conn: &Connection, new: &Offer) -> Option<String> {
        let mime = self.texts.remove(&new.id())?;
        std::thread::sleep(STARTS_A_PROGRAM);
        let (from, into) = std::io::pipe().ok()?;
        new.receive(mime, into.as_fd());
        conn.flush().ok()?;
        drop(into);
        let mut text = String::new();
        File::from(std::os::fd::OwnedFd::from(from))
            .read_to_string(&mut text)
            .ok()?;
        new.destroy();
        Some(text)
    }
}

delegate_noop!(Watch: ignore WlSeat);
delegate_noop!(Watch: ignore Manager);

impl Dispatch<WlRegistry, GlobalListContents> for Watch {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<Device, ()> for Watch {
    fn event(
        watch: &mut Self,
        _: &Device,
        event: device::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let device::Event::Selection { id } = event {
            watch.new = id;
        }
    }

    event_created_child!(Watch, Device, [device::EVT_DATA_OFFER_OPCODE => (Offer, ())]);
}

impl Dispatch<Offer, ()> for Watch {
    fn event(
        watch: &mut Self,
        offer: &Offer,
        event: offer::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let offer::Event::Offer { mime_type } = event
            && mime_type.starts_with("text/plain")
        {
            watch.texts.insert(offer.id(), mime_type);
        }
    }
}
