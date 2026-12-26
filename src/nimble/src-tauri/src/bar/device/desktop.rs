use std::{
    convert::Infallible,
    sync::{
        Mutex,
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use super::{
    awake::{Awake, AwakeError},
    history::{BatteryHistory, BatterySample},
    native::{self, DisplayAssertion, Output},
    reading::{self, Changes, DeviceError, Reader as _, require_output},
    reading_types::{Audio, Battery, Clock, DisplayAwake, Snapshot},
};

const BAR_LABEL: &str = "bar-";
const SETTLE: Duration = Duration::from_millis(30);
const LONGEST_WAIT: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Event {
    Battery,
    Audio,
    Outputs,
    Stop,
}

#[derive(Default)]
struct State(Mutex<DeviceState>);

#[derive(Default)]
struct DeviceState {
    reading: Snapshot,
    awake: Awake<DisplayAssertion>,
    history: BatteryHistory,
    watcher: Option<Sender<Event>>,
}

impl DeviceState {
    fn sample(&self) -> Option<BatterySample> {
        let battery = self.reading.sample.battery.as_ref()?;
        Some(BatterySample::new(since_epoch().as_secs() as i64, battery))
    }

    fn record_battery(&mut self) {
        if let Some(sample) = self.sample() {
            self.history.record(sample);
        }
    }
}

pub(in crate::bar) fn prepare<R: tauri::Runtime>(app: &AppHandle<R>) {
    app.manage(State::default());
}

/// Stops watching the device once no bar shows. Readings start again on
/// demand when a bar asks for one.
pub(in crate::bar) fn set_visible(app: &AppHandle, visible: bool) {
    if visible {
        start_watcher(app, true);
        return;
    }
    let watcher = app.state::<State>().0.lock().unwrap().watcher.take();
    if let Some(watcher) = watcher {
        let _ = watcher.send(Event::Stop);
    }
}

fn start_watcher(app: &AppHandle, initial_refresh: bool) -> bool {
    let events = {
        let state = app.state::<State>();
        let mut state = state.0.lock().unwrap();
        if state.watcher.is_some() {
            return false;
        }
        let (sender, events) = mpsc::channel();
        state.watcher = Some(sender.clone());
        (sender, events)
    };
    let app = app.clone();
    thread::spawn(move || watch(&app, events.0, &events.1, initial_refresh));
    true
}

pub(super) fn with_bar<T>(
    window: &WebviewWindow,
    task: impl FnOnce(&AppHandle) -> Result<T, String>,
) -> Result<T, String> {
    if !window.label().starts_with(BAR_LABEL) {
        return Err("This window has no Workspace bar.".into());
    }
    task(window.app_handle())
}

pub(in crate::bar) fn send_current(app: &AppHandle, label: &str) {
    let reading = app.state::<State>().0.lock().unwrap().reading.clone();
    send(app, label, &reading);
}

fn send(app: &AppHandle, label: &str, reading: &Snapshot) {
    let _ = app.emit_to(label, &format!("bar://device-reading/{label}"), reading);
}

pub(super) fn current(app: &AppHandle) -> Snapshot {
    let needs_watch = super::super::registry::has_visible_device_widget(app);
    let snapshot = {
        let state = app.state::<State>();
        let state = state.0.lock().unwrap();
        if !needs_watch || (state.watcher.is_some() && state.reading.sample.clock.is_some()) {
            return state.reading.clone();
        }
        state.reading.clone()
    };
    let started = start_watcher(app, false);
    if started || snapshot.sample.clock.is_none() {
        return refresh_parts(app, true, true, true);
    }
    snapshot
}

fn watch(app: &AppHandle, sender: Sender<Event>, events: &Receiver<Event>, initial_refresh: bool) {
    if initial_refresh {
        refresh_parts(app, true, true, true);
    }
    let mut native = native::Watch::start(sender);
    refresh_parts(app, true, true, true);
    let mut minute = since_epoch().as_secs() / 60;
    while let Some(pending) = next_events(events, until_next_minute(since_epoch())) {
        let now = since_epoch().as_secs() / 60;
        let rolled = now != minute;
        if pending.audio {
            native.follow_output();
        }
        if rolled || pending.battery || pending.audio {
            refresh_parts(app, rolled, pending.battery || rolled, pending.audio);
        }
        if pending.outputs {
            super::announce_outputs(app);
        }
        minute = now;
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Pending {
    battery: bool,
    audio: bool,
    outputs: bool,
}

fn next_events(events: &Receiver<Event>, wait: Duration) -> Option<Pending> {
    let mut pending = Pending::default();
    let mut next = match events.recv_timeout(wait) {
        Ok(event) => event,
        Err(RecvTimeoutError::Timeout) => return Some(pending),
        Err(RecvTimeoutError::Disconnected) => return None,
    };
    thread::sleep(SETTLE);
    loop {
        match next {
            Event::Battery => pending.battery = true,
            Event::Audio => pending.audio = true,
            Event::Outputs => pending.outputs = true,
            Event::Stop => return None,
        }
        match events.try_recv() {
            Ok(event) => next = event,
            Err(_) => return Some(pending),
        }
    }
}

fn until_next_minute(now: Duration) -> Duration {
    (Duration::from_secs((now.as_secs() / 60 + 1) * 60) - now).min(LONGEST_WAIT)
}

fn since_epoch() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

fn now_ms() -> u64 {
    since_epoch().as_millis().try_into().unwrap_or(u64::MAX)
}

#[cfg_attr(target_os = "windows", allow(dead_code))]
pub(super) fn toggle_display_awake(app: &AppHandle) -> Result<bool, AwakeError> {
    change_display_awake(app, |awake| {
        awake.toggle(now_ms(), DisplayAssertion::acquire)
    })
}

pub(super) fn restore_display_awake(app: &AppHandle) -> Result<bool, AwakeError> {
    change_display_awake(app, |awake| {
        awake.restore(now_ms(), DisplayAssertion::acquire)
    })
}

pub(super) fn stop_display_awake(app: &AppHandle) -> Result<bool, AwakeError> {
    change_display_awake(app, Awake::stop)
}

pub(super) fn shutdown(app: &AppHandle) {
    if let Err(error) = change_display_awake(app, Awake::shutdown) {
        eprintln!("{error}");
    }
}

/// Changes the state and says whether the display is now kept awake.
fn change_display_awake(
    app: &AppHandle,
    change: impl FnOnce(&mut Awake<DisplayAssertion>) -> Result<(), AwakeError>,
) -> Result<bool, AwakeError> {
    update(app, |state| {
        change(&mut state.awake)?;
        let awake = state.awake.since_ms().map(|since_ms| DisplayAwake {
            since_ms,
            stop_chord: None,
        });
        Ok(state.reading.set_display_awake(awake))
    })
    .map(|reading| reading.sample.display_awake.is_some())
}

pub(super) async fn change_audio(
    window: &WebviewWindow,
    output_id: u32,
    change: impl FnOnce(&Reader) -> Result<(), DeviceError> + Send + 'static,
) -> Result<Snapshot, String> {
    let app = with_bar(window, |app| Ok(app.clone()))?;
    tauri::async_runtime::spawn_blocking(move || {
        change_output(Output::current(), output_id, change).map_err(|error| error.to_string())?;
        Ok(refresh_parts(&app, false, false, true))
    })
    .await
    .map_err(|error| error.to_string())?
}

pub(super) fn change_output(
    current: Option<Output>,
    output_id: u32,
    change: impl FnOnce(&Reader) -> Result<(), DeviceError>,
) -> Result<(), DeviceError> {
    let output = current.ok_or(DeviceError::NoOutput)?;
    require_output(output.id(), output_id)?;
    change(&Reader(Some(output)))
}

fn refresh_parts(app: &AppHandle, clock: bool, battery: bool, audio: bool) -> Snapshot {
    let reader = Reader(None);
    let clock = clock.then(|| reader.clock());
    let battery = battery.then(|| reader.battery());
    let audio = audio.then(|| reader.audio());
    let Ok(reading) =
        update::<Infallible>(app, |state| Ok(state.reading.apply(clock, battery, audio)));
    reading
}

fn update<E>(
    app: &AppHandle,
    change: impl FnOnce(&mut DeviceState) -> Result<Changes, E>,
) -> Result<Snapshot, E> {
    let (changes, reading) = {
        let state = app.state::<State>();
        let mut state = state.0.lock().unwrap();
        let changes = change(&mut state)?;
        state.record_battery();
        (changes, state.reading.clone())
    };
    if changes.any() {
        for label in super::super::registry::device_reading_targets(app, &changes) {
            send(app, &label, &reading);
        }
    }
    Ok(reading)
}

pub(super) fn battery_history(app: &AppHandle) -> Vec<BatterySample> {
    let state = app.state::<State>();
    let mut state = state.0.lock().unwrap();
    state.record_battery();
    state.history.with_current(state.sample())
}

pub(super) struct Reader(pub Option<Output>);

impl Reader {
    fn output(&self) -> Result<&Output, DeviceError> {
        self.0.as_ref().ok_or(DeviceError::NoOutput)
    }
}

impl reading::Reader for Reader {
    fn clock(&self) -> Option<Clock> {
        native::clock((since_epoch().as_secs() / 60 * 60) as i64)
    }

    fn battery(&self) -> Option<Battery> {
        native::battery()
    }

    fn audio(&self) -> Option<Audio> {
        match &self.0 {
            Some(output) => Some(output.read()),
            None => Some(Output::current()?.read()),
        }
    }

    fn write_volume(&self, scalar: f32) -> Result<(), DeviceError> {
        self.output()?.set_volume(scalar)
    }

    fn set_muted(&self, muted: bool) -> Result<(), DeviceError> {
        self.output()?.set_muted(muted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_burst_of_system_events_becomes_one_refresh_of_each_kind() {
        let (sender, events) = mpsc::channel();
        for event in [Event::Audio, Event::Outputs, Event::Battery, Event::Audio] {
            sender.send(event).unwrap();
        }
        assert_eq!(
            next_events(&events, Duration::ZERO),
            Some(Pending {
                battery: true,
                audio: true,
                outputs: true
            })
        );
        assert_eq!(
            next_events(&events, Duration::ZERO),
            Some(Pending::default())
        );
    }

    #[test]
    fn closing_the_last_bar_ends_the_watch_even_behind_other_events() {
        let (sender, events) = mpsc::channel();
        sender.send(Event::Audio).unwrap();
        sender.send(Event::Stop).unwrap();
        assert_eq!(next_events(&events, Duration::ZERO), None);
        drop(sender);
        assert_eq!(next_events(&events, Duration::ZERO), None);
    }

    #[test]
    fn wakes_on_the_minute_and_soon_after_sleep() {
        assert_eq!(
            until_next_minute(Duration::from_millis(119_250)),
            Duration::from_millis(750)
        );
        assert_eq!(until_next_minute(Duration::from_secs(60)), LONGEST_WAIT);
    }

    #[test]
    fn a_missing_output_refuses_every_change() {
        assert_eq!(
            change_output(None, 1, |_| unreachable!()),
            Err(DeviceError::NoOutput)
        );
        let reader = Reader(None);
        assert_eq!(reading::set_volume(&reader, 10), Err(DeviceError::NoOutput));
        assert_eq!(
            reading::Reader::set_muted(&reader, true),
            Err(DeviceError::NoOutput)
        );
    }
}
