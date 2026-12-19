//! Wheel and mouse-button bindings under `[tiling.gestures]`, such as
//! `"Alt+WheelDown" = "next"`. The system's pointer source asks
//! [`Gestures::command`] about each wheel notch or button press while a
//! modifier is held, and swallows only the ones that run a command.

use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

use super::{
    rules::{RunCommand, ShortcutValue},
    zones::Modifiers,
};
use crate::runtime::action::Platform;

/// A value that turns a binding Nimble sets up for you off.
pub const OFF: &str = "off";

/// How far smooth scrolling travels, in the units of a wheel notch, before it
/// takes one step.
pub const SMOOTH_STEP: f64 = 1.0;

/// How long the wheel rests before a partial smooth scroll is forgotten.
const REST: Duration = Duration::from_millis(400);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Trigger {
    WheelUp,
    WheelDown,
    WheelLeft,
    WheelRight,
    MiddleClick,
    Button4,
    Button5,
}

impl Trigger {
    const ALL: [(&'static str, Self); 7] = [
        ("WheelUp", Self::WheelUp),
        ("WheelDown", Self::WheelDown),
        ("WheelLeft", Self::WheelLeft),
        ("WheelRight", Self::WheelRight),
        ("MiddleClick", Self::MiddleClick),
        ("Button4", Self::Button4),
        ("Button5", Self::Button5),
    ];

    fn parse(text: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(text))
            .map(|&(_, trigger)| trigger)
    }

    #[must_use]
    pub const fn wheel(self) -> bool {
        matches!(
            self,
            Self::WheelUp | Self::WheelDown | Self::WheelLeft | Self::WheelRight
        )
    }
}

/// The bindings as the pointer source reads them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lookup {
    /// Nimble isn't arranging windows: nothing is bound.
    Off,
    /// The manager is busy; the last bindings still hold.
    Busy,
    Bound(Gestures),
}

/// A held key with a wheel direction or a button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    pub keys: Modifiers,
    pub trigger: Trigger,
}

impl Chord {
    /// Reads a chord written like `"Alt+WheelDown"`. Each needs a modifier,
    /// so a plain scroll or click is never taken from the app under it.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut keys = Modifiers::default();
        let mut trigger = None;
        for part in text.split('+').map(str::trim) {
            match part.to_ascii_lowercase().as_str() {
                "alt" | "option" => keys.alt = true,
                "shift" => keys.shift = true,
                "control" | "ctrl" => keys.control = true,
                "super" | "command" | "cmd" => keys.command = true,
                "hyper" => {
                    keys = Modifiers {
                        shift: true,
                        control: true,
                        alt: true,
                        command: true,
                    };
                }
                _ if trigger.is_none() => {
                    trigger = Some(Trigger::parse(part).ok_or_else(|| {
                        format!(
                            "{text}: name the wheel or a button: WheelUp, WheelDown, WheelLeft, WheelRight, MiddleClick, Button4 or Button5."
                        )
                    })?);
                }
                _ => return Err(format!("{text}: use one wheel direction or button.")),
            }
        }
        let trigger = trigger.ok_or_else(|| format!("{text}: name the wheel or a button."))?;
        if keys == Modifiers::default() {
            return Err(format!("{text} needs a modifier, such as Alt."));
        }
        Ok(Self { keys, trigger })
    }
}

/// What a binding runs: a command in Keys, or a shell command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Run {
    Command(String),
    Shell(String),
}

/// The bindings Nimble sets up for you: on a Mac, `⌃ ⌥` with the wheel
/// steps through windows, like the move key it shares.
#[must_use]
pub const fn defaults(platform: Platform) -> &'static [(&'static str, &'static str)] {
    match platform {
        Platform::Macos => &[
            ("Control+Alt+WheelUp", "previous"),
            ("Control+Alt+WheelDown", "next"),
        ],
        Platform::Windows | Platform::Linux => &[],
    }
}

/// The bindings one system acts on, read from `[tiling.gestures]` with the
/// defaults it leaves alone.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Gestures {
    bound: Vec<(Chord, Run)>,
}

impl Gestures {
    /// Reads the bindings, skipping the ones it can't read, which
    /// [`problems`] names.
    #[must_use]
    pub fn new(config: &BTreeMap<String, ShortcutValue>, platform: Platform) -> Self {
        let mut bound: Vec<(Chord, Run)> = Vec::new();
        let mut add = |chord: Chord, run: Option<Run>| {
            if bound.iter().any(|(held, _)| *held == chord) {
                return;
            }
            if let Some(run) = run {
                bound.push((chord, run));
            } else {
                // `"off"` holds the chord so a default can't take it.
                bound.push((chord, Run::Command(String::new())));
            }
        };
        for (text, value) in config {
            let Ok(chord) = Chord::parse(text) else {
                continue;
            };
            add(chord, run_of(value).ok().flatten());
        }
        for (text, command) in defaults(platform) {
            if let Ok(chord) = Chord::parse(text) {
                add(chord, Some(Run::Command((*command).into())));
            }
        }
        bound.retain(|(_, run)| !matches!(run, Run::Command(text) if text.is_empty()));
        Self { bound }
    }

    /// The command a held key with this trigger runs, if any. Called for
    /// every wheel event, so it returns at once when no modifier is held.
    #[must_use]
    pub fn command(&self, keys: Modifiers, trigger: Trigger) -> Option<&Run> {
        if keys == Modifiers::default() {
            return None;
        }
        self.bound
            .iter()
            .find(|(chord, _)| chord.keys == keys && chord.trigger == trigger)
            .map(|(_, run)| run)
    }

    /// Every bound chord, so a grab can take it.
    pub fn chords(&self) -> impl Iterator<Item = Chord> + '_ {
        self.bound.iter().map(|(chord, _)| *chord)
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.bound.is_empty()
    }
}

/// Whether a command key could run this, as `manager::shortcuts` reads it.
fn known(text: &str) -> bool {
    use super::actions::{Action, DeskCommand};
    text == "pause"
        || Action::parse(text).is_some()
        || DeskCommand::parse(text).is_some()
        || text
            .strip_suffix(" --stay")
            .and_then(|text| Action::parse(text.trim_end()))
            .is_some_and(|action| action.repeats())
}

fn run_of(value: &ShortcutValue) -> Result<Option<Run>, String> {
    match value {
        ShortcutValue::Command(text) if text.trim() == OFF => Ok(None),
        ShortcutValue::Command(text) if text.trim().is_empty() => {
            Err("needs a command to run".into())
        }
        ShortcutValue::Command(text) if !known(text.trim()) => Err(format!(
            "runs {}, which isn't a Nimble command",
            text.trim()
        )),
        ShortcutValue::Command(text) => Ok(Some(Run::Command(text.trim().into()))),
        ShortcutValue::Run(RunCommand { run }) if run.trim().is_empty() => {
            Err("needs a command to run".into())
        }
        ShortcutValue::Run(RunCommand { run }) => Ok(Some(Run::Shell(run.clone()))),
    }
}

/// What's wrong with each binding Nimble can't read.
#[must_use]
pub fn problems(config: &BTreeMap<String, ShortcutValue>) -> Vec<String> {
    let mut seen = Vec::new();
    let mut out = Vec::new();
    for (text, value) in config {
        match Chord::parse(text) {
            Ok(chord) if seen.contains(&chord) => {
                out.push(format!(
                    "[tiling.gestures] {text}: another binding already uses it."
                ));
            }
            Ok(chord) => seen.push(chord),
            Err(error) => out.push(format!("[tiling.gestures] {error}")),
        }
        if let Err(error) = run_of(value) {
            out.push(format!("[tiling.gestures] {text} {error}."));
        }
    }
    out
}

/// Turns wheel movement into steps: one per notch, or one per
/// [`SMOOTH_STEP`] of smooth scrolling from a trackpad or a free-spinning
/// wheel. A change of direction or a rest starts over.
#[derive(Debug, Default)]
pub struct WheelSteps {
    travelled: f64,
    last: Option<Instant>,
}

impl WheelSteps {
    /// Adds a notch (`smooth` false) or smooth movement in notches, and
    /// returns how many steps to take; negative is up or left.
    pub fn add(&mut self, by: f64, smooth: bool, now: Instant) -> i32 {
        let rested = self
            .last
            .is_none_or(|last| now.saturating_duration_since(last) > REST);
        self.last = Some(now);
        if rested || self.travelled.signum() != by.signum() {
            self.travelled = 0.0;
        }
        if !smooth {
            self.travelled = 0.0;
            return if by > 0.0 {
                1
            } else if by < 0.0 {
                -1
            } else {
                0
            };
        }
        self.travelled += by;
        let steps = (self.travelled / SMOOTH_STEP).trunc();
        self.travelled -= steps * SMOOTH_STEP;
        steps as i32
    }
}

/// One wheel event: the command it runs and how many times, or `None` to
/// leave it to the app under the pointer. `by` is in notches, positive down
/// or right. Smooth movement under one step still returns the command with
/// no steps, so the event is swallowed rather than scrolling the app by half.
pub fn wheel_event<'a>(
    gestures: &'a Gestures,
    steps: &mut WheelSteps,
    held: Modifiers,
    (vertical, by): (bool, f64),
    smooth: bool,
    now: Instant,
) -> Option<(&'a Run, u32)> {
    if held == Modifiers::default() || by == 0.0 {
        return None;
    }
    let run = gestures.command(held, wheel_trigger(vertical, by > 0.0))?;
    Some((run, steps.add(by, smooth, now).unsigned_abs()))
}

/// The trigger for a step down or right (positive) or up or left.
#[must_use]
pub const fn wheel_trigger(vertical: bool, toward_end: bool) -> Trigger {
    match (vertical, toward_end) {
        (true, true) => Trigger::WheelDown,
        (true, false) => Trigger::WheelUp,
        (false, true) => Trigger::WheelRight,
        (false, false) => Trigger::WheelLeft,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONTROL_ALT: Modifiers = Modifiers {
        shift: false,
        control: true,
        alt: true,
        command: false,
    };
    const ALT: Modifiers = Modifiers {
        shift: false,
        control: false,
        alt: true,
        command: false,
    };

    fn table(entries: &[(&str, ShortcutValue)]) -> BTreeMap<String, ShortcutValue> {
        entries
            .iter()
            .map(|(key, value)| ((*key).to_owned(), value.clone()))
            .collect()
    }

    #[test]
    fn a_mac_steps_windows_with_control_option_and_the_wheel_until_you_change_it() {
        let mac = Gestures::new(&BTreeMap::new(), Platform::Macos);
        assert_eq!(
            mac.command(CONTROL_ALT, Trigger::WheelDown),
            Some(&Run::Command("next".into()))
        );
        assert_eq!(
            mac.command(CONTROL_ALT, Trigger::WheelUp),
            Some(&Run::Command("previous".into()))
        );
        for platform in [Platform::Windows, Platform::Linux] {
            assert!(Gestures::new(&BTreeMap::new(), platform).is_empty());
        }
        let changed = Gestures::new(
            &table(&[
                ("Ctrl+Option+WheelDown", "workspace-next".into()),
                ("Control+Alt+WheelUp", OFF.into()),
            ]),
            Platform::Macos,
        );
        assert_eq!(
            changed.command(CONTROL_ALT, Trigger::WheelDown),
            Some(&Run::Command("workspace-next".into()))
        );
        assert_eq!(changed.command(CONTROL_ALT, Trigger::WheelUp), None);
    }

    #[test]
    fn toml_binds_buttons_and_shell_commands_with_the_exact_keys_held() {
        let config: super::super::TilingConfig = serde_json::from_value(serde_json::json!({
            "gestures": {
                "Alt+MiddleClick": "toggle-float",
                "Alt+Button4": { "run": "echo back" },
                "Alt+Shift+WheelRight": "workspace-next",
            }
        }))
        .unwrap();
        let gestures = Gestures::new(&config.gestures, Platform::Linux);
        assert_eq!(
            gestures.command(ALT, Trigger::MiddleClick),
            Some(&Run::Command("toggle-float".into()))
        );
        assert_eq!(
            gestures.command(ALT, Trigger::Button4),
            Some(&Run::Shell("echo back".into()))
        );
        assert_eq!(gestures.command(ALT, Trigger::WheelRight), None);
        let alt_shift = Modifiers { shift: true, ..ALT };
        assert!(gestures.command(alt_shift, Trigger::WheelRight).is_some());
        assert_eq!(
            gestures.command(Modifiers::default(), Trigger::Button4),
            None
        );
    }

    #[test]
    fn a_binding_nimble_cannot_read_is_named_and_the_rest_still_work() {
        let config = table(&[
            ("Alt+Button4", "fly-away".into()),
            ("WheelDown", "next".into()),
            ("Alt+Wheel", "next".into()),
            ("Alt+WheelUp+WheelDown", "next".into()),
            ("Alt+Button5", "".into()),
            ("Alt+WheelUp", "previous".into()),
        ]);
        let problems = problems(&config);
        assert_eq!(problems.len(), 5, "{problems:?}");
        assert!(problems.iter().any(|p| p.contains("needs a modifier")));
        assert!(
            problems
                .iter()
                .any(|p| p.contains("fly-away, which isn't a Nimble command"))
        );
        let gestures = Gestures::new(&config, Platform::Windows);
        assert_eq!(gestures.chords().count(), 1);
        assert!(gestures.command(ALT, Trigger::WheelUp).is_some());
    }

    #[test]
    fn a_rule_problem_is_reported_with_the_tiling_settings() {
        let config = super::super::TilingConfig::from_namespace(Some(&serde_json::json!({
            "gestures": { "Alt+Button9": "next" }
        })))
        .unwrap();
        assert!(
            config
                .rule_problems()
                .iter()
                .any(|problem| problem.contains("Button9"))
        );
    }

    #[test]
    fn each_notch_is_one_step() {
        let mut steps = WheelSteps::default();
        let now = Instant::now();
        assert_eq!(steps.add(1.0, false, now), 1);
        assert_eq!(steps.add(3.0, false, now), 1);
        assert_eq!(steps.add(-1.0, false, now), -1);
    }

    #[test]
    fn smooth_scrolling_steps_once_per_distance_and_starts_over_on_a_turn_or_rest() {
        let mut steps = WheelSteps::default();
        let now = Instant::now();
        let later = |ms| now + Duration::from_millis(ms);
        assert_eq!(steps.add(0.4, true, now), 0);
        assert_eq!(steps.add(0.4, true, later(10)), 0);
        assert_eq!(steps.add(0.4, true, later(20)), 1);
        assert_eq!(steps.add(2.3, true, later(30)), 2);
        assert_eq!(steps.add(-0.6, true, later(40)), 0);
        assert_eq!(steps.add(-0.6, true, later(50)), -1);
        assert_eq!(steps.add(-0.9, true, later(1000)), 0);
    }

    #[test]
    fn the_wheel_direction_names_its_trigger() {
        assert_eq!(wheel_trigger(true, true), Trigger::WheelDown);
        assert_eq!(wheel_trigger(false, false), Trigger::WheelLeft);
        assert!(Trigger::WheelLeft.wheel());
        assert!(!Trigger::MiddleClick.wheel());
    }
}
