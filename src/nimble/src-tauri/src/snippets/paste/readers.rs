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

    fn limit(self) -> Duration {
        match self {
            Self::NotKnown => NOT_KNOWN,
            Self::Nobody => AT_ONCE,
            Self::After(usual) => (usual + NOT_KNOWN).min(LONGEST),
        }
    }

    pub(super) fn let_read(self, system: &mut impl Watched) -> Self {
        let limit = self.limit();
        let mut asked = system.asked();
        let mut first = (asked.times > 0).then_some(asked.since_offer);
        let mut last = first;
        loop {
            let done = match last {
                Some(last) => asked.since_offer.saturating_sub(last) >= QUIET,
                None => asked.since_offer >= limit,
            };
            if done || asked.since_offer >= LONGEST {
                break;
            }
            system.pump(STEP);
            let now = system.asked();
            if now.times > asked.times {
                first.get_or_insert(now.since_offer);
                last = Some(now.since_offer);
            }
            asked = now;
        }
        first.map_or(Self::Nobody, Self::After)
    }

    pub(super) fn of_the_clipboard_given_back(system: &mut impl Watched) -> Option<Self> {
        loop {
            let asked = system.asked();
            if asked.times > 0 {
                return Some(Self::After(asked.since_offer));
            }
            if asked.since_offer >= WATCHED {
                return None;
            }
            system.pump(STEP);
        }
    }
}
