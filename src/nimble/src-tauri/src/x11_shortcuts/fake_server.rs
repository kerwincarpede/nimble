use std::{
    io::{Read, Write},
    os::unix::net::UnixStream,
    sync::{Arc, Mutex},
    time::Duration,
};

use x11rb::{
    protocol::xproto::{
        KEY_PRESS_EVENT, KEY_RELEASE_EVENT, KeyPressEvent, MAPPING_NOTIFY_EVENT, Mapping,
        MappingNotifyEvent, Screen, Setup,
    },
    rust_connection::{DefaultStream, RustConnection},
};

pub const ROOT: u32 = 1;
const FIRST_KEYCODE: u8 = 8;
const GRAB_KEY: u8 = 33;
const UNGRAB_KEY: u8 = 34;
const GET_INPUT_FOCUS: u8 = 43;
const GET_KEYBOARD_MAPPING: u8 = 101;
const ACCESS: u8 = 10;
const SLOW_UNGRAB: Duration = Duration::from_millis(5);

struct Client {
    stream: UnixStream,
    handled: u16,
}

pub struct FakeServer {
    client: Arc<Mutex<Client>>,
    grabbed: Arc<Mutex<Vec<(u8, u16)>>>,
    symbols: Arc<Mutex<&'static [u32]>>,
}

impl FakeServer {
    pub fn start(symbols: &'static [u32], taken: Vec<(u8, u16)>) -> (Self, RustConnection) {
        let (ours, theirs) = UnixStream::pair().unwrap();
        let setup = Setup {
            resource_id_base: 0x0020_0000,
            resource_id_mask: 0x001f_ffff,
            maximum_request_length: u16::MAX,
            min_keycode: FIRST_KEYCODE,
            max_keycode: FIRST_KEYCODE + symbols.len() as u8 - 1,
            roots: vec![Screen {
                root: ROOT,
                ..Screen::default()
            }],
            ..Setup::default()
        };
        let (stream, _) = DefaultStream::from_unix_stream(theirs).unwrap();
        let connection = RustConnection::for_connected_stream(stream, setup).unwrap();
        let server = Self {
            client: Arc::new(Mutex::new(Client {
                stream: ours.try_clone().unwrap(),
                handled: 0,
            })),
            grabbed: Arc::default(),
            symbols: Arc::new(Mutex::new(symbols)),
        };
        let (client, grabbed) = (server.client.clone(), server.grabbed.clone());
        let symbols = server.symbols.clone();
        std::thread::spawn(move || serve(ours, &client, &grabbed, &symbols, &taken));
        (server, connection)
    }

    pub fn keycode(&self, symbol: u32) -> u8 {
        let symbols = *self.symbols.lock().unwrap();
        let index = symbols.iter().position(|&one| one == symbol).unwrap();
        FIRST_KEYCODE + index as u8
    }

    pub fn grabbed(&self) -> Vec<(u8, u16)> {
        let mut grabbed = self.grabbed.lock().unwrap().clone();
        grabbed.sort_unstable();
        grabbed
    }

    pub fn remap(&self, symbols: &'static [u32]) {
        *self.symbols.lock().unwrap() = symbols;
        let mut client = self.client.lock().unwrap();
        let event = MappingNotifyEvent {
            response_type: MAPPING_NOTIFY_EVENT,
            sequence: client.handled,
            request: Mapping::KEYBOARD,
            first_keycode: FIRST_KEYCODE,
            count: symbols.len() as u8,
        };
        client.stream.write_all(&<[u8; 32]>::from(event)).unwrap();
    }

    pub fn key(&self, keycode: u8, state: u16, down: bool) {
        let mut client = self.client.lock().unwrap();
        let event = KeyPressEvent {
            response_type: if down {
                KEY_PRESS_EVENT
            } else {
                KEY_RELEASE_EVENT
            },
            detail: keycode,
            sequence: client.handled,
            time: 0,
            root: ROOT,
            event: ROOT,
            child: 0,
            root_x: 0,
            root_y: 0,
            event_x: 0,
            event_y: 0,
            state: state.into(),
            same_screen: true,
        };
        client.stream.write_all(&<[u8; 32]>::from(event)).unwrap();
    }
}

fn serve(
    mut requests: UnixStream,
    client: &Mutex<Client>,
    grabbed: &Mutex<Vec<(u8, u16)>>,
    symbols: &Mutex<&'static [u32]>,
    taken: &[(u8, u16)],
) {
    let mut header = [0; 4];
    while requests.read_exact(&mut header).is_ok() {
        let words = usize::from(u16::from_ne_bytes([header[2], header[3]]));
        let mut body = vec![0; words * 4 - 4];
        requests.read_exact(&mut body).unwrap();
        let mut client = client.lock().unwrap();
        client.handled = client.handled.wrapping_add(1);
        let mut reply = vec![0; 32];
        reply[2..4].copy_from_slice(&client.handled.to_ne_bytes());
        match header[0] {
            GET_KEYBOARD_MAPPING => {
                let symbols = *symbols.lock().unwrap();
                reply[0] = 1;
                reply[1] = 1;
                reply[4..8].copy_from_slice(&(symbols.len() as u32).to_ne_bytes());
                reply.extend(symbols.iter().flat_map(|symbol| symbol.to_ne_bytes()));
            }
            GET_INPUT_FOCUS => reply[0] = 1,
            GRAB_KEY => {
                let grab = (body[6], u16::from_ne_bytes([body[4], body[5]]));
                if !taken.contains(&grab) {
                    grabbed.lock().unwrap().push(grab);
                    continue;
                }
                reply[1] = ACCESS;
                reply[10] = GRAB_KEY;
            }
            UNGRAB_KEY => {
                std::thread::sleep(SLOW_UNGRAB);
                let grab = (header[1], u16::from_ne_bytes([body[4], body[5]]));
                grabbed.lock().unwrap().retain(|one| *one != grab);
                continue;
            }
            request => panic!("the fake X server cannot answer request {request}"),
        }
        client.stream.write_all(&reply).unwrap();
    }
}
