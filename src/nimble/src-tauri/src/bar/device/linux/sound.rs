use std::{
    io,
    net::Shutdown,
    os::unix::net::UnixStream,
    path::PathBuf,
    sync::{Arc, Mutex, mpsc::Sender},
    thread,
    time::Duration,
};

use super::{
    super::{
        desktop::Event,
        reading::DeviceError,
        reading_types::{Audio, OutputChoice},
    },
    pulse::{self, Client, Sink},
};

const FULL_VOLUME: f64 = 65_536.0;
const PLACEHOLDER: &str = "auto_null";
const RECONNECT: Duration = Duration::from_secs(5);

pub(in crate::bar::device) struct Output {
    sink: Sink,
    paths: Vec<PathBuf>,
}

impl Output {
    pub(in crate::bar::device) fn current() -> Option<Self> {
        Self::current_at(pulse::socket_paths())
    }

    fn current_at(paths: Vec<PathBuf>) -> Option<Self> {
        let mut client = Client::connect(&paths).ok()?;
        let name = client.default_sink().ok()??;
        let sink = real_sinks(&mut client)
            .ok()?
            .into_iter()
            .find(|sink| sink.name == name)?;
        Some(Self { sink, paths })
    }

    pub(in crate::bar::device) fn id(&self) -> u32 {
        self.sink.index
    }

    pub(in crate::bar::device) fn read(&self) -> Audio {
        let volume = self
            .sink
            .volumes
            .iter()
            .max()
            .map(|&volume| (100.0 * f64::from(volume) / FULL_VOLUME).round().min(100.0) as u8);
        Audio {
            output_id: self.sink.index,
            name: Some(self.sink.description.clone()),
            volume,
            volume_settable: volume.is_some(),
            muted: Some(self.sink.muted),
            mute_settable: true,
        }
    }

    pub(in crate::bar::device) fn set_volume(&self, scalar: f32) -> Result<(), DeviceError> {
        if self.sink.volumes.is_empty() {
            return Err(DeviceError::NoControl("volume"));
        }
        let volumes = balanced(&self.sink.volumes, scalar);
        self.write("volume", |client| {
            client.set_volumes(self.sink.index, volumes)
        })
    }

    pub(in crate::bar::device) fn set_muted(&self, muted: bool) -> Result<(), DeviceError> {
        self.write("mute", |client| client.set_muted(self.sink.index, muted))
    }

    fn write(
        &self,
        control: &'static str,
        change: impl FnOnce(&mut Client) -> io::Result<()>,
    ) -> Result<(), DeviceError> {
        Client::connect(&self.paths)
            .and_then(|mut client| change(&mut client))
            .map_err(|_| DeviceError::WriteFailed(control))
    }
}

fn balanced(volumes: &[u32], scalar: f32) -> Vec<u32> {
    let target = f64::from(scalar.clamp(0.0, 1.0)) * FULL_VOLUME;
    let loudest = f64::from(volumes.iter().copied().max().unwrap_or(0));
    volumes
        .iter()
        .map(|&volume| {
            let share = if loudest > 0.0 {
                f64::from(volume) / loudest
            } else {
                1.0
            };
            (target * share).round() as u32
        })
        .collect()
}

fn real_sinks(client: &mut Client) -> io::Result<Vec<Sink>> {
    let mut sinks = client.sinks()?;
    sinks.retain(|sink| sink.name != PLACEHOLDER);
    Ok(sinks)
}

pub(in crate::bar::device) fn outputs() -> Vec<OutputChoice> {
    outputs_at(&pulse::socket_paths())
}

fn outputs_at(paths: &[PathBuf]) -> Vec<OutputChoice> {
    Client::connect(paths)
        .and_then(|mut client| real_sinks(&mut client))
        .unwrap_or_default()
        .into_iter()
        .map(|sink| OutputChoice {
            id: sink.index,
            name: sink.description,
        })
        .collect()
}

pub(in crate::bar::device) fn choose_output(id: u32) -> Result<(), DeviceError> {
    choose_output_at(&pulse::socket_paths(), id)
}

fn choose_output_at(paths: &[PathBuf], id: u32) -> Result<(), DeviceError> {
    let mut client = Client::connect(paths).map_err(|_| DeviceError::NoOutput)?;
    let sink = real_sinks(&mut client)
        .unwrap_or_default()
        .into_iter()
        .find(|sink| sink.index == id)
        .ok_or(DeviceError::OutputGone)?;
    client
        .set_default_sink(&sink.name)
        .map_err(|_| DeviceError::WriteFailed("output"))
}

#[derive(Default)]
struct Subscription {
    stream: Option<UnixStream>,
    stopped: bool,
}

pub(super) struct Watch(Arc<Mutex<Subscription>>);

impl Watch {
    pub(super) fn start(paths: Vec<PathBuf>, events: Sender<Event>) -> Self {
        let subscription = Arc::new(Mutex::new(Subscription::default()));
        let shared = subscription.clone();
        thread::spawn(move || {
            loop {
                if follow(&paths, &shared, &events).is_ok() {
                    let _ = events.send(Event::Audio);
                }
                if shared.lock().unwrap().stopped {
                    return;
                }
                thread::sleep(RECONNECT);
            }
        });
        Self(subscription)
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        let mut subscription = self.0.lock().unwrap();
        subscription.stopped = true;
        if let Some(stream) = subscription.stream.take() {
            let _ = stream.shutdown(Shutdown::Both);
        }
    }
}

fn follow(
    paths: &[PathBuf],
    subscription: &Mutex<Subscription>,
    events: &Sender<Event>,
) -> io::Result<()> {
    let mut stream = Client::connect(paths)?.subscribe()?;
    {
        let mut subscription = subscription.lock().unwrap();
        if subscription.stopped {
            return Ok(());
        }
        subscription.stream = Some(stream.try_clone()?);
    }
    while events.send(Event::Audio).is_ok()
        && let Ok(packet) = pulse::read_packet(&mut stream)
    {
        if pulse::sinks_differ(&packet) {
            let _ = events.send(Event::Outputs);
        }
    }
    subscription.lock().unwrap().stream = None;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{os::unix::net::UnixListener, sync::mpsc};

    use super::super::super::{
        desktop::change_output,
        reading::{self, Reader as _},
    };
    use pulse::{Value, command};

    const WAIT: Duration = Duration::from_secs(10);

    struct Service {
        sinks: Vec<Sink>,
        default: String,
        subscriber: Option<UnixStream>,
    }

    struct FakeSound {
        folder: tempfile::TempDir,
        service: Arc<Mutex<Service>>,
    }

    fn sink(index: u32, name: &str, volumes: &[u32]) -> Sink {
        Sink {
            index,
            name: name.into(),
            description: format!("{name} output"),
            volumes: volumes.into(),
            muted: false,
        }
    }

    impl FakeSound {
        fn start(sinks: Vec<Sink>) -> Self {
            let folder = tempfile::tempdir().unwrap();
            let listener = UnixListener::bind(folder.path().join("native")).unwrap();
            let service = Arc::new(Mutex::new(Service {
                default: sinks[0].name.clone(),
                sinks,
                subscriber: None,
            }));
            let shared = service.clone();
            thread::spawn(move || {
                for stream in listener.incoming().flatten() {
                    let service = shared.clone();
                    thread::spawn(move || serve(stream, &service));
                }
            });
            Self { folder, service }
        }

        fn paths(&self) -> Vec<PathBuf> {
            vec![self.folder.path().join("native")]
        }

        fn output(&self) -> Option<Output> {
            Output::current_at(self.paths())
        }
    }

    fn serve(mut stream: UnixStream, service: &Mutex<Service>) {
        while let Ok(request) = pulse::read_packet(&mut stream) {
            let (Value::Number(command), tag) = (&request[0], &request[1]) else {
                panic!("{request:?}");
            };
            let mut service = service.lock().unwrap();
            let mut reply = vec![Value::Number(command::REPLY), tag.clone()];
            match (*command, &request[2..]) {
                (command::AUTH, _) => reply.push(Value::Number(35)),
                (command::SET_CLIENT_NAME, _) => reply.push(Value::Number(1)),
                (command::SUBSCRIBE, _) => service.subscriber = stream.try_clone().ok(),
                (command::GET_SERVER_INFO, _) => {
                    reply.extend(vec![Value::Skipped; 5]);
                    reply.push(Value::Text(Some(service.default.clone())));
                }
                (command::GET_SINK_INFO_LIST, _) => {
                    for sink in &service.sinks {
                        reply.extend([
                            Value::Number(sink.index),
                            Value::Text(Some(sink.name.clone())),
                            Value::Text(Some(sink.description.clone())),
                            Value::Skipped,
                            Value::Skipped,
                            Value::Skipped,
                            Value::Volumes(sink.volumes.clone()),
                            Value::Flag(sink.muted),
                        ]);
                        reply.extend(vec![Value::Skipped; 7]);
                    }
                }
                (
                    command::SET_SINK_VOLUME,
                    [Value::Number(id), Value::Text(None), Value::Volumes(next)],
                ) => service.sink(*id).volumes = next.clone(),
                (
                    command::SET_SINK_MUTE,
                    [Value::Number(id), Value::Text(None), Value::Flag(next)],
                ) => service.sink(*id).muted = *next,
                (command::SET_DEFAULT_SINK, [Value::Text(Some(name))]) => {
                    service.default = name.clone();
                }
                other => panic!("{other:?}"),
            }
            if pulse::write_packet(&mut stream, &reply).is_err() {
                return;
            }
        }
    }

    impl Service {
        fn sink(&mut self, id: u32) -> &mut Sink {
            self.sinks.iter_mut().find(|sink| sink.index == id).unwrap()
        }
    }

    #[test]
    fn a_computer_without_a_sound_service_reports_none() {
        let folder = tempfile::tempdir().unwrap();
        let paths = vec![folder.path().join("native")];
        assert!(Output::current_at(paths.clone()).is_none());
        assert!(outputs_at(&paths).is_empty());
        assert_eq!(choose_output_at(&paths, 1), Err(DeviceError::NoOutput));
        assert!(Output::current_at(Vec::new()).is_none());
    }

    #[test]
    fn the_placeholder_for_no_hardware_is_not_an_output() {
        let sound = FakeSound::start(vec![sink(1, PLACEHOLDER, &[65_536])]);
        assert!(sound.output().is_none());
        assert!(outputs_at(&sound.paths()).is_empty());
    }

    #[test]
    fn changes_volume_and_mute_and_keeps_the_balance() {
        let sound = FakeSound::start(vec![sink(4, "speakers", &[65_536, 32_768])]);
        assert_eq!(
            sound.output().unwrap().read(),
            Audio {
                output_id: 4,
                name: Some("speakers output".into()),
                volume: Some(100),
                volume_settable: true,
                muted: Some(false),
                mute_settable: true,
            }
        );
        change_output(sound.output(), 4, |reader| reading::set_volume(reader, 50)).unwrap();
        assert_eq!(
            sound.service.lock().unwrap().sinks[0].volumes,
            [32_768, 16_384]
        );
        change_output(sound.output(), 4, |reader| reader.set_muted(true)).unwrap();
        let audio = sound.output().unwrap().read();
        assert_eq!((audio.volume, audio.muted), (Some(50), Some(true)));
        assert_eq!(balanced(&[0, 0], 0.25), [16_384, 16_384]);
    }

    #[test]
    fn a_changed_output_refuses_the_old_slider() {
        let sound = FakeSound::start(vec![
            sink(1, "speakers", &[65_536]),
            sink(2, "headphones", &[6_554]),
        ]);
        assert_eq!(
            outputs_at(&sound.paths())
                .iter()
                .map(|output| output.id)
                .collect::<Vec<_>>(),
            [1, 2]
        );
        choose_output_at(&sound.paths(), 2).unwrap();
        assert_eq!(sound.output().unwrap().id(), 2);
        assert_eq!(
            change_output(sound.output(), 1, |_| unreachable!()),
            Err(DeviceError::OutputChanged)
        );
        assert_eq!(
            choose_output_at(&sound.paths(), 9),
            Err(DeviceError::OutputGone)
        );
    }

    #[test]
    fn reports_changes_made_elsewhere_until_the_watch_ends() {
        let sound = FakeSound::start(vec![sink(1, "speakers", &[65_536])]);
        let (sender, events) = mpsc::channel();
        let watch = Watch::start(sound.paths(), sender);
        assert_eq!(events.recv_timeout(WAIT), Ok(Event::Audio));
        let mut subscriber = sound.service.lock().unwrap().subscriber.take().unwrap();
        pulse::write_packet(
            &mut subscriber,
            &[Value::Number(66), Value::Number(u32::MAX)],
        )
        .unwrap();
        assert_eq!(events.recv_timeout(WAIT), Ok(Event::Audio));
        let mut announce = |event| {
            let values = [66, u32::MAX, event, 2].map(Value::Number);
            pulse::write_packet(&mut subscriber, &values).unwrap();
        };
        let (added, changed, removed) = (0x00, 0x10, 0x20);
        for event in [added, removed] {
            announce(event);
            assert_eq!(events.recv_timeout(WAIT), Ok(Event::Outputs));
            assert_eq!(events.recv_timeout(WAIT), Ok(Event::Audio));
        }
        announce(changed);
        assert_eq!(events.recv_timeout(WAIT), Ok(Event::Audio));
        drop(watch);
        assert_eq!(events.recv_timeout(WAIT), Ok(Event::Audio));
        assert_eq!(
            events.recv_timeout(WAIT),
            Err(mpsc::RecvTimeoutError::Disconnected)
        );
    }
}
