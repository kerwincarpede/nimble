use std::{
    thread,
    time::{Duration, Instant},
};

use super::{
    awake::Assertion,
    desktop::{Reader, change_output},
    native::{self, DisplayAssertion, Output},
    reading::{self, Reader as _},
    reading_types::Audio,
};

const SETTLE: Duration = Duration::from_secs(5);
const PAUSE_VARIABLE: &str = "NIMBLE_LIVE_TEST_PAUSE";

fn pause() {
    let seconds = std::env::var(PAUSE_VARIABLE)
        .ok()
        .and_then(|seconds| seconds.parse().ok())
        .unwrap_or(0);
    thread::sleep(Duration::from_secs(seconds));
}

fn sound() -> Option<Audio> {
    Reader(None).audio()
}

fn wait_for(change: &str, matches: impl Fn(&Audio) -> bool) {
    let start = Instant::now();
    loop {
        let audio = sound();
        if audio.as_ref().is_some_and(&matches) {
            println!("{change}: {audio:?}");
            return;
        }
        assert!(
            start.elapsed() < SETTLE,
            "{change} did not happen: {audio:?}"
        );
        thread::sleep(Duration::from_millis(50));
    }
}

fn set_volume(output: u32, percent: u8) {
    change_output(Output::current(), output, |reader| {
        reading::set_volume(reader, percent)
    })
    .unwrap();
    wait_for("Volume", |audio| audio.volume == Some(percent));
}

fn set_muted(output: u32, muted: bool) {
    change_output(Output::current(), output, |reader| reader.set_muted(muted)).unwrap();
    wait_for("Mute", |audio| audio.muted == Some(muted));
}

struct Restore(Audio);

impl Drop for Restore {
    fn drop(&mut self) {
        let Audio {
            output_id,
            volume,
            muted,
            ..
        } = self.0;
        if sound().is_none_or(|audio| audio.output_id != output_id) {
            let _ = native::choose_output(output_id);
            let start = Instant::now();
            while start.elapsed() < SETTLE
                && sound().is_none_or(|audio| audio.output_id != output_id)
            {
                thread::sleep(Duration::from_millis(50));
            }
        }
        let _ = change_output(Output::current(), output_id, |reader| {
            if let Some(volume) = volume {
                reading::set_volume(reader, volume)?;
            }
            muted.map_or(Ok(()), |muted| reader.set_muted(muted))
        });
    }
}

#[test]
#[ignore = "Reads this computer's devices, and changes and restores its sound"]
fn device_readings_live() {
    let reader = Reader(None);
    println!("Clock: {:?}", reader.clock());
    println!("Battery: {:?}", reader.battery());
    println!("Battery health: {:?}", native::battery_health());
    let outputs = native::outputs();
    println!("Outputs: {outputs:?}");
    match DisplayAssertion::acquire() {
        Ok(mut held) => {
            println!("Keep awake: on");
            pause();
            held.release().unwrap();
            println!("Keep awake: off");
        }
        Err(error) => println!("Keep awake: {error}"),
    }

    let Some(before) = sound() else {
        println!("Sound: none");
        return;
    };
    println!("Sound: {before:?}");
    let output = before.output_id;
    let restore = Restore(before.clone());
    if let Some(volume) = before.volume {
        set_volume(
            output,
            if volume >= 50 {
                volume - 20
            } else {
                volume + 20
            },
        );
        pause();
        set_volume(output, volume);
    }
    if let Some(muted) = before.muted {
        set_muted(output, !muted);
        pause();
        set_muted(output, muted);
    }
    if let Some(other) = outputs.iter().find(|choice| choice.id != output) {
        native::choose_output(other.id).unwrap();
        wait_for("Output", |audio| audio.output_id == other.id);
        pause();
        native::choose_output(output).unwrap();
        wait_for("Output", |audio| audio.output_id == output);
    } else {
        println!("Output: only one, so it was not changed");
    }
    drop(restore);
    wait_for("Restored", |audio| *audio == before);
}
