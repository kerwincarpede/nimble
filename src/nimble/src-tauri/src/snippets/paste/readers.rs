#[cfg(target_os = "linux")]
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use super::System;

const STEP: Duration = Duration::from_millis(5);
const AT_ONCE: Duration = Duration::from_millis(20);
const NOT_KNOWN: Duration = Duration::from_millis(100);
const QUIET: Duration = Duration::from_millis(20);
const LONGEST: Duration = Duration::from_millis(600);
const WATCHED: Duration = Duration::from_millis(250);

pub(super) trait Watched: System {
    fn asked(&self) -> Asked;
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Asked {
    pub since_offer: Duration,
    pub times: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Readers {
    NotKnown,
    Nobody,
    After(Duration),
}

#[cfg(target_os = "linux")]
static HERE: Mutex<Readers> = Mutex::new(Readers::NotKnown);

impl Readers {
    #[cfg(target_os = "linux")]
    pub(super) fn here() -> Self {
        *HERE.lock().unwrap_or_else(PoisonError::into_inner)
    }

    #[cfg(target_os = "linux")]
    pub(super) fn remember(self) {
        *HERE.lock().unwrap_or_else(PoisonError::into_inner) = self;
    }

    fn limits(self) -> (Duration, Duration) {
        match self {
            Self::NotKnown => (NOT_KNOWN, NOT_KNOWN),
            Self::Nobody => (AT_ONCE, AT_ONCE),
            Self::After(usual) => (usual + QUIET, usual + NOT_KNOWN),
        }
    }

    pub(super) fn let_read(self, system: &mut impl Watched) -> Self {
        let (at_least, limit) = self.limits();
        let mut asked = system.asked();
        let mut last = (asked.times > 0).then_some(asked.since_offer);
        loop {
            let quiet = match last {
                Some(last) => asked.since_offer.saturating_sub(last) >= QUIET,
                None => asked.since_offer >= limit,
            };
            if quiet && asked.since_offer >= at_least || asked.since_offer >= LONGEST {
                break;
            }
            system.pump(STEP);
            let now = system.asked();
            if now.times > asked.times {
                last = Some(now.since_offer);
            }
            asked = now;
        }
        last.map_or(Self::Nobody, Self::After)
    }

    pub(super) fn or_later(self, seen: Duration) -> Self {
        match self {
            Self::After(usual) => Self::After(usual.max(seen)),
            Self::NotKnown | Self::Nobody => Self::After(seen),
        }
    }
}

pub(super) fn last_read_of_the_clipboard_given_back(system: &mut impl Watched) -> Option<Duration> {
    let mut asked = system.asked();
    let mut last = (asked.times > 0).then_some(asked.since_offer);
    while asked.since_offer < WATCHED {
        system.pump(STEP);
        let now = system.asked();
        if now.times > asked.times {
            last = Some(now.since_offer);
        }
        asked = now;
    }
    last
}

#[derive(Debug, Default)]
pub(super) struct Reads {
    app: Option<(u32, u32)>,
    known: bool,
    pub times: usize,
    pub pasted: usize,
    by_app: usize,
    by_app_before_keys: usize,
    pasted_by_app: usize,
}

impl Reads {
    pub(super) fn of(app: Option<(u32, u32)>, known: bool) -> Self {
        Self {
            app,
            known: known && app.is_some(),
            ..Self::default()
        }
    }

    pub(super) fn is_app(&self, window: u32) -> bool {
        self.app
            .is_some_and(|(app, client)| app & client == window & client)
    }

    pub(super) fn known(&self) -> bool {
        self.known
    }

    pub(super) fn offered(&mut self) {
        self.times = 0;
        self.by_app = 0;
    }

    pub(super) fn asked(&mut self, by: u32) {
        self.times += 1;
        self.by_app += usize::from(self.is_app(by));
    }

    pub(super) fn got_the_text(&mut self, by: u32) {
        let app = self.is_app(by);
        self.pasted += usize::from(app || !self.known);
        self.pasted_by_app += usize::from(app);
    }

    pub(super) fn keys_pressed(&mut self) {
        self.by_app_before_keys = self.by_app;
        self.pasted_by_app = 0;
    }

    pub(super) fn only_pastes(&self) -> bool {
        self.pasted_by_app > 0 && self.by_app_before_keys == 0 && self.by_app == 0
    }
}
