mod awake;
mod clock;
pub(in crate::bar) mod dbus;
mod power;
mod pulse;
mod sound;

use std::sync::mpsc::Sender;

use super::desktop::Event;

pub(super) use awake::DisplayAssertion;
pub(super) use clock::read as clock;
pub(super) use power::{battery, battery_health};
pub(in crate::bar) use pulse::recordings;
pub(super) use sound::{Output, choose_output, outputs};

pub(super) struct Watch {
    _sound: sound::Watch,
    _power: Option<power::Watch>,
}

impl Watch {
    pub(super) fn start(events: Sender<Event>) -> Self {
        Self {
            _power: power::Watch::start(events.clone()),
            _sound: sound::Watch::start(pulse::socket_paths(), events),
        }
    }

    pub(super) fn follow_output(&mut self) {}
}
