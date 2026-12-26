use std::{
    env, fs,
    io::{self, Read, Write},
    os::{fd::AsRawFd, unix::net::UnixStream},
    path::PathBuf,
    time::Duration,
};

const VERSION: u32 = 13;
const VERSION_MASK: u32 = 0xffff;
const NO_INDEX: u32 = u32::MAX;
const COOKIE_LENGTH: usize = 256;
const LARGEST_PACKET: usize = 16 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(2);
const SINK_FIELDS: usize = 15;
const SOURCE_OUTPUT_FIELDS: usize = 12;
const DEFAULT_SINK_FIELD: usize = 5;
const SINK_AND_SERVER_EVENTS: u32 = 0x81;
const EVENT_SOURCE: u32 = 0x0f;
const SINK_EVENT: u32 = 0;
const EVENT_KIND: u32 = 0x30;
const CHANGED: u32 = 0x10;

pub(super) mod command {
    pub const REPLY: u32 = 2;
    pub const AUTH: u32 = 8;
    pub const SET_CLIENT_NAME: u32 = 9;
    pub const GET_SERVER_INFO: u32 = 20;
    pub const GET_SINK_INFO_LIST: u32 = 22;
    pub const GET_SOURCE_OUTPUT_INFO_LIST: u32 = 32;
    pub const SUBSCRIBE: u32 = 35;
    pub const SUBSCRIBE_EVENT: u32 = 66;
    pub const SET_SINK_VOLUME: u32 = 36;
    pub const SET_SINK_MUTE: u32 = 39;
    pub const SET_DEFAULT_SINK: u32 = 44;
}

type Properties = Vec<(String, String)>;

pub(in crate::bar) fn recordings() -> Option<Vec<Properties>> {
    Client::connect(&socket_paths()).ok()?.recordings().ok()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Value {
    Text(Option<String>),
    Number(u32),
    Flag(bool),
    Volumes(Vec<u32>),
    Bytes(Vec<u8>),
    Properties(Properties),
    Skipped,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Sink {
    pub index: u32,
    pub name: String,
    pub description: String,
    pub volumes: Vec<u32>,
    pub muted: bool,
}

pub(super) fn socket_paths() -> Vec<PathBuf> {
    paths_from(|name| env::var(name).ok().filter(|value| !value.is_empty()))
}

fn paths_from(variable: impl Fn(&str) -> Option<String>) -> Vec<PathBuf> {
    if let Some(servers) = variable("PULSE_SERVER") {
        return servers
            .split_whitespace()
            .map(|server| {
                server
                    .rsplit_once('}')
                    .map_or(server, |(_, address)| address)
            })
            .map(|server| server.strip_prefix("unix:").unwrap_or(server))
            .filter(|path| path.starts_with('/'))
            .map(PathBuf::from)
            .collect();
    }
    let runtime = variable("PULSE_RUNTIME_PATH").map(PathBuf::from);
    let session = variable("XDG_RUNTIME_DIR").map(|folder| PathBuf::from(folder).join("pulse"));
    runtime
        .into_iter()
        .chain(session)
        .map(|folder| folder.join("native"))
        .collect()
}

fn cookie() -> Vec<u8> {
    let home = env::var_os("HOME").map(PathBuf::from);
    let config = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(home.as_ref()?.join(".config")));
    [
        env::var_os("PULSE_COOKIE").map(PathBuf::from),
        config.map(|folder| folder.join("pulse/cookie")),
        home.map(|folder| folder.join(".pulse-cookie")),
    ]
    .into_iter()
    .flatten()
    .filter_map(|path| fs::read(path).ok())
    .find(|cookie| cookie.len() == COOKIE_LENGTH)
    .unwrap_or_else(|| vec![0; COOKIE_LENGTH])
}

fn attach_credentials(stream: &UnixStream) -> io::Result<()> {
    let enabled: libc::c_int = 1;
    let status = unsafe {
        libc::setsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PASSCRED,
            (&raw const enabled).cast(),
            size_of_val(&enabled) as libc::socklen_t,
        )
    };
    if status == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

pub(super) struct Client {
    stream: UnixStream,
    tag: u32,
}

impl Client {
    pub(super) fn connect(paths: &[PathBuf]) -> io::Result<Self> {
        let stream = paths
            .iter()
            .find_map(|path| UnixStream::connect(path).ok())
            .ok_or(io::ErrorKind::NotFound)?;
        Self::sign_in(stream)
    }

    fn sign_in(stream: UnixStream) -> io::Result<Self> {
        stream.set_read_timeout(Some(TIMEOUT))?;
        stream.set_write_timeout(Some(TIMEOUT))?;
        attach_credentials(&stream)?;
        let mut client = Self { stream, tag: 0 };
        let reply = client.call(
            command::AUTH,
            &[Value::Number(VERSION), Value::Bytes(cookie())],
        )?;
        if !matches!(reply.first(), Some(Value::Number(version)) if version & VERSION_MASK >= VERSION)
        {
            return Err(io::ErrorKind::Unsupported.into());
        }
        let name = ("application.name".into(), "Nimble".into());
        client.call(command::SET_CLIENT_NAME, &[Value::Properties(vec![name])])?;
        Ok(client)
    }

    fn call(&mut self, command: u32, arguments: &[Value]) -> io::Result<Vec<Value>> {
        self.tag += 1;
        let mut values = vec![Value::Number(command), Value::Number(self.tag)];
        values.extend_from_slice(arguments);
        write_packet(&mut self.stream, &values)?;
        loop {
            let mut reply = read_packet(&mut self.stream)?;
            if reply.get(1) != Some(&Value::Number(self.tag)) {
                continue;
            }
            return if reply[0] == Value::Number(command::REPLY) {
                Ok(reply.split_off(2))
            } else {
                Err(io::Error::other("The sound service refused the request."))
            };
        }
    }

    pub(super) fn sinks(&mut self) -> io::Result<Vec<Sink>> {
        let reply = self.call(command::GET_SINK_INFO_LIST, &[])?;
        reply
            .chunks(SINK_FIELDS)
            .map(|fields| sink(fields).ok_or_else(malformed))
            .collect()
    }

    fn recordings(&mut self) -> io::Result<Vec<Properties>> {
        let reply = self.call(command::GET_SOURCE_OUTPUT_INFO_LIST, &[])?;
        reply
            .chunks(SOURCE_OUTPUT_FIELDS)
            .map(|fields| match fields.get(SOURCE_OUTPUT_FIELDS - 1) {
                Some(Value::Properties(properties)) => Ok(properties.clone()),
                _ => Err(malformed()),
            })
            .collect()
    }

    pub(super) fn default_sink(&mut self) -> io::Result<Option<String>> {
        match self
            .call(command::GET_SERVER_INFO, &[])?
            .get(DEFAULT_SINK_FIELD)
        {
            Some(Value::Text(name)) => Ok(name.clone()),
            _ => Err(malformed()),
        }
    }

    pub(super) fn set_volumes(&mut self, sink: u32, volumes: Vec<u32>) -> io::Result<()> {
        let target = [
            Value::Number(sink),
            Value::Text(None),
            Value::Volumes(volumes),
        ];
        self.call(command::SET_SINK_VOLUME, &target).map(drop)
    }

    pub(super) fn set_muted(&mut self, sink: u32, muted: bool) -> io::Result<()> {
        let target = [Value::Number(sink), Value::Text(None), Value::Flag(muted)];
        self.call(command::SET_SINK_MUTE, &target).map(drop)
    }

    pub(super) fn set_default_sink(&mut self, name: &str) -> io::Result<()> {
        self.call(
            command::SET_DEFAULT_SINK,
            &[Value::Text(Some(name.to_owned()))],
        )
        .map(drop)
    }

    pub(super) fn subscribe(mut self) -> io::Result<UnixStream> {
        self.call(command::SUBSCRIBE, &[Value::Number(SINK_AND_SERVER_EVENTS)])?;
        self.stream.set_read_timeout(None)?;
        Ok(self.stream)
    }
}

pub(super) fn sinks_differ(packet: &[Value]) -> bool {
    matches!(
        packet,
        [Value::Number(command::SUBSCRIBE_EVENT), _, Value::Number(event), ..]
            if event & EVENT_SOURCE == SINK_EVENT && event & EVENT_KIND != CHANGED
    )
}

fn sink(fields: &[Value]) -> Option<Sink> {
    let [
        Value::Number(index),
        Value::Text(Some(name)),
        Value::Text(description),
        _,
        _,
        _,
        Value::Volumes(volumes),
        Value::Flag(muted),
        ..,
    ] = fields
    else {
        return None;
    };
    (fields.len() == SINK_FIELDS).then(|| Sink {
        index: *index,
        name: name.clone(),
        description: description.clone().unwrap_or_else(|| name.clone()),
        volumes: volumes.clone(),
        muted: *muted,
    })
}

fn malformed() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

pub(super) fn write_packet(stream: &mut impl Write, values: &[Value]) -> io::Result<()> {
    let mut body = Vec::new();
    for value in values {
        encode(value, &mut body);
    }
    let mut packet = Vec::new();
    for field in [body.len() as u32, NO_INDEX, 0, 0, 0] {
        packet.extend(field.to_be_bytes());
    }
    packet.extend(body);
    stream.write_all(&packet)
}

pub(super) fn read_packet(stream: &mut impl Read) -> io::Result<Vec<Value>> {
    let mut header = [0; 20];
    stream.read_exact(&mut header)?;
    let length = u32::from_be_bytes([header[0], header[1], header[2], header[3]]) as usize;
    if length > LARGEST_PACKET {
        return Err(malformed());
    }
    let mut body = vec![0; length];
    stream.read_exact(&mut body)?;
    let mut rest = body.as_slice();
    let mut values = Vec::new();
    while !rest.is_empty() {
        values.push(decode(&mut rest).ok_or_else(malformed)?);
    }
    Ok(values)
}

fn encode(value: &Value, body: &mut Vec<u8>) {
    match value {
        Value::Text(None) => body.push(b'N'),
        Value::Text(Some(text)) => {
            body.push(b't');
            body.extend(text.bytes());
            body.push(0);
        }
        Value::Number(number) => {
            body.push(b'L');
            body.extend(number.to_be_bytes());
        }
        Value::Flag(flag) => body.push(if *flag { b'1' } else { b'0' }),
        Value::Volumes(volumes) => {
            body.extend([b'v', volumes.len() as u8]);
            for volume in volumes {
                body.extend(volume.to_be_bytes());
            }
        }
        Value::Bytes(bytes) => {
            body.push(b'x');
            body.extend((bytes.len() as u32).to_be_bytes());
            body.extend(bytes);
        }
        Value::Properties(properties) => {
            body.push(b'P');
            for (key, text) in properties {
                let bytes = [text.as_bytes(), &[0]].concat();
                encode(&Value::Text(Some(key.clone())), body);
                encode(&Value::Number(bytes.len() as u32), body);
                encode(&Value::Bytes(bytes), body);
            }
            body.push(b'N');
        }
        Value::Skipped => body.extend([b'U', 0, 0, 0, 0, 0, 0, 0, 0]),
    }
}

fn take<'a>(rest: &mut &'a [u8], length: usize) -> Option<&'a [u8]> {
    let (taken, left) = rest.split_at_checked(length)?;
    *rest = left;
    Some(taken)
}

fn number(rest: &mut &[u8]) -> Option<u32> {
    Some(u32::from_be_bytes(take(rest, 4)?.try_into().ok()?))
}

fn decode(rest: &mut &[u8]) -> Option<Value> {
    let skip = |rest: &mut &[u8], length| take(rest, length).map(|_| Value::Skipped);
    match take(rest, 1)?[0] {
        b'N' => Some(Value::Text(None)),
        b't' => {
            let length = rest.iter().position(|&byte| byte == 0)?;
            let text = String::from_utf8_lossy(take(rest, length)?).into_owned();
            take(rest, 1)?;
            Some(Value::Text(Some(text)))
        }
        b'L' | b'V' => number(rest).map(Value::Number),
        b'1' => Some(Value::Flag(true)),
        b'0' => Some(Value::Flag(false)),
        b'v' => {
            let channels = take(rest, 1)?[0];
            (0..channels)
                .map(|_| number(rest))
                .collect::<Option<_>>()
                .map(Value::Volumes)
        }
        b'x' => {
            let length = number(rest)? as usize;
            Some(Value::Bytes(take(rest, length)?.to_vec()))
        }
        b'P' => {
            let mut properties = Vec::new();
            while let Value::Text(Some(key)) = decode(rest)? {
                decode(rest)?;
                let Value::Bytes(bytes) = decode(rest)? else {
                    return None;
                };
                let text = String::from_utf8_lossy(&bytes);
                properties.push((key, text.trim_end_matches('\0').to_owned()));
            }
            Some(Value::Properties(properties))
        }
        b'm' => {
            let channels = take(rest, 1)?[0];
            skip(rest, channels.into())
        }
        b'B' => skip(rest, 1),
        b'a' => skip(rest, 6),
        b'U' | b'R' | b'r' | b'T' => skip(rest, 8),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_back_every_value_it_writes() {
        let values = vec![
            Value::Number(7),
            Value::Text(None),
            Value::Text(Some("Speakers".into())),
            Value::Flag(true),
            Value::Flag(false),
            Value::Volumes(vec![1, 65_536]),
            Value::Bytes(vec![1, 2, 3]),
            Value::Properties(vec![("application.name".into(), "Nimble".into())]),
            Value::Skipped,
        ];
        let mut packet = Vec::new();
        write_packet(&mut packet, &values).unwrap();
        assert_eq!(read_packet(&mut packet.as_slice()).unwrap(), values);
        packet.pop();
        assert!(read_packet(&mut packet.as_slice()).is_err());
    }

    const SERVER_INFO_REPLY: &[u8] = b"L\0\0\0\x02L\0\0\0\x01\
        tpulseaudio\0t17.0\0tuser\0thost\0a\x03\x02\0\0\xacD\
        theadphones\0theadphones.monitor\0L\x07\xbb\xde\x29";

    const SINK_LIST_REPLY: &[u8] = b"L\0\0\0\x02L\0\0\0\x01\
        L\0\0\0\x04tspeakers\0tBuilt-in Audio\0a\x03\x02\0\0\xacDm\x02\x01\x02\
        L\0\0\0\x07v\x02\0\x01\0\0\0\0\x80\x00\x30\
        L\0\0\0\x05tspeakers.monitor\0U\0\0\0\0\0\x07\x92\xb8tmodule-alsa-card.c\0L\0\0\x01\xa2\
        Ptdevice.class\0L\0\0\0\x06x\0\0\0\x06sound\0\
        tdevice.icon_name\0L\0\0\0\x0bx\0\0\0\x0baudio-card\0N\
        U\0\0\0\0\0\x1e\x84\x80\
        L\0\0\0\x09theadphones\0tUSB Headphones\0a\x03\x01\0\0\xbb\x80m\x01\0\
        L\xff\xff\xff\xffv\x01\0\0\x40\x00\x31\
        L\0\0\0\x0atheadphones.monitor\0U\0\0\0\0\0\0\0\0tmodule-null-sink.c\0L\0\0\x01\xa2\
        Ptdevice.class\0L\0\0\0\x09x\0\0\0\x09abstract\0N\
        U\0\0\0\0\0\x1e\x84\x80";

    const SOURCE_OUTPUT_LIST_REPLY: &[u8] = b"L\0\0\0\x02L\0\0\0\x01\
        L\0\0\0\x07tRecordStream\0L\xff\xff\xff\xffL\0\0\0\x03L\0\0\0\x01\
        a\x03\x01\0\0\xbb\x80m\x01\0U\0\0\0\0\0\0\0\0U\0\0\0\0\0\0\0\0\
        tcopy\0tprotocol-native.c\0\
        Ptapplication.process.binary\0L\0\0\0\x10x\0\0\0\x10teams-for-linux\0N";

    #[test]
    fn lists_who_is_recording_in_the_format_pulseaudio_sends() {
        let (mut client, _server) = client_receiving(SOURCE_OUTPUT_LIST_REPLY);
        assert_eq!(
            client.recordings().unwrap(),
            [[(
                "application.process.binary".to_owned(),
                "teams-for-linux".to_owned()
            )]]
        );
        let (mut client, _server) = client_receiving(b"L\0\0\0\x02L\0\0\0\x01");
        assert!(client.recordings().unwrap().is_empty());
        let (mut client, _server) = client_receiving(SINK_LIST_REPLY);
        assert!(client.recordings().is_err());
    }

    fn client_receiving(reply: &[u8]) -> (Client, UnixStream) {
        let (stream, mut server) = UnixStream::pair().unwrap();
        stream.set_read_timeout(Some(TIMEOUT)).unwrap();
        let length = (reply.len() as u32).to_be_bytes();
        server.write_all(&length).unwrap();
        server
            .write_all(b"\xff\xff\xff\xff\0\0\0\0\0\0\0\0\0\0\0\0")
            .unwrap();
        server.write_all(reply).unwrap();
        (Client { stream, tag: 0 }, server)
    }

    #[test]
    fn reads_replies_in_the_format_pulseaudio_sends() {
        let (mut client, _server) = client_receiving(SERVER_INFO_REPLY);
        assert_eq!(client.default_sink().unwrap(), Some("headphones".into()));
        let (mut client, _server) = client_receiving(SINK_LIST_REPLY);
        assert_eq!(
            client.sinks().unwrap(),
            [
                Sink {
                    index: 4,
                    name: "speakers".into(),
                    description: "Built-in Audio".into(),
                    volumes: vec![65_536, 32_768],
                    muted: false,
                },
                Sink {
                    index: 9,
                    name: "headphones".into(),
                    description: "USB Headphones".into(),
                    volumes: vec![16_384],
                    muted: true,
                },
            ]
        );
    }

    fn received_uid(server: &UnixStream) -> Option<libc::uid_t> {
        let mut bytes = [0_u8; 1024];
        let mut control = [0_usize; 16];
        let mut part = libc::iovec {
            iov_base: bytes.as_mut_ptr().cast(),
            iov_len: bytes.len(),
        };
        unsafe {
            let mut message: libc::msghdr = std::mem::zeroed();
            message.msg_iov = &mut part;
            message.msg_iovlen = 1;
            message.msg_control = control.as_mut_ptr().cast();
            message.msg_controllen = size_of_val(&control) as _;
            assert!(libc::recvmsg(server.as_raw_fd(), &mut message, 0) > 0);
            let header = libc::CMSG_FIRSTHDR(&message).as_ref()?;
            assert_eq!(header.cmsg_type, libc::SCM_CREDENTIALS);
            let credentials = libc::CMSG_DATA(header).cast::<libc::ucred>();
            Some(credentials.read_unaligned().uid)
        }
    }

    #[test]
    fn signs_in_with_credentials_even_before_the_server_asks_for_them() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("native");
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        let stream = UnixStream::connect(&path).unwrap();
        let (server, _) = listener.accept().unwrap();
        server.set_read_timeout(Some(TIMEOUT)).unwrap();
        let client = std::thread::spawn(move || Client::sign_in(stream).is_ok());
        let mut first = 0_u8;
        let queued = unsafe {
            libc::recv(
                server.as_raw_fd(),
                (&raw mut first).cast(),
                1,
                libc::MSG_PEEK,
            )
        };
        assert_eq!(queued, 1);
        attach_credentials(&server).unwrap();
        assert_eq!(received_uid(&server), Some(unsafe { libc::getuid() }));
        drop(server);
        assert!(!client.join().unwrap());
    }

    #[test]
    fn steps_over_values_by_their_wire_size() {
        for (body, expected) in [
            (&b"B\x05N"[..], Value::Skipped),
            (b"V\0\x01\0\0N", Value::Number(65_536)),
            (b"a\x03\x02\0\0\xacDN", Value::Skipped),
            (b"m\x02\x01\x02N", Value::Skipped),
            (b"T\0\0\0\0\0\0\0\0N", Value::Skipped),
        ] {
            let mut rest = body;
            assert_eq!(decode(&mut rest), Some(expected), "{body:?}");
            assert_eq!(rest, b"N", "{body:?}");
        }
    }

    #[test]
    fn rejects_values_that_run_past_the_packet() {
        for body in [
            &b"L\0"[..],
            b"tabc",
            b"v\x02\0\0\0\0",
            b"x\xff\xff\xff\xff",
            b"?",
        ] {
            assert_eq!(decode(&mut &*body), None, "{body:?}");
        }
    }

    #[test]
    fn uses_only_sound_services_on_this_computer() {
        let paths = |values: &'static [(&'static str, &'static str)]| {
            paths_from(move |name| {
                values
                    .iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| (*value).to_owned())
            })
        };
        assert_eq!(
            paths(&[("XDG_RUNTIME_DIR", "/run/user/1000")]),
            [PathBuf::from("/run/user/1000/pulse/native")]
        );
        assert_eq!(
            paths(&[
                (
                    "PULSE_SERVER",
                    "tcp:example.com {abc}unix:/tmp/a /tmp/b example.com"
                ),
                ("XDG_RUNTIME_DIR", "/run/user/1000"),
            ]),
            [PathBuf::from("/tmp/a"), PathBuf::from("/tmp/b")]
        );
        assert!(paths(&[]).is_empty());
    }
}
