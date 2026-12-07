mod awake;
mod clock;
mod power;
mod sound;

use std::sync::mpsc::Sender;

use super::desktop::Event;

pub(super) use awake::DisplayAssertion;
pub(super) use clock::read as clock;
pub(super) use power::{battery, battery_health};
pub(super) use sound::{Output, choose_output, outputs};

pub(super) struct Watch {
    sound: Option<sound::Watch>,
    _power: power::Watch,
}

impl Watch {
    pub(super) fn start(events: Sender<Event>) -> Self {
        Self {
            _power: power::Watch::start(events.clone()),
            sound: sound::Watch::start(events),
        }
    }

    pub(super) fn follow_output(&mut self) {
        if let Some(sound) = &mut self.sound {
            sound.follow_output();
        }
    }
}
