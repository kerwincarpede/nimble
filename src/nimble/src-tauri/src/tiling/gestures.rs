//! Wheel and mouse-button bindings under `[tiling.gestures]`, such as
//! `"Alt+WheelDown" = "next"`. The system's pointer source asks
//! [`Gestures::command`] about each wheel notch or button press while a
//! modifier is held, and swallows only the ones that run a command.

use std::{
    collections::BTreeMap,
    sync::Arc,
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
    Swipe3Left,
    Swipe3Right,
    Swipe3Up,
    Swipe3Down,
    Swipe4Left,
    Swipe4Right,
    Swipe4Up,
    Swipe4Down,
}

impl Trigger {
    const ALL: [(&'static str, Self); 15] = [
        ("WheelUp", Self::WheelUp),
        ("WheelDown", Self::WheelDown),
        ("WheelLeft", Self::WheelLeft),
        ("WheelRight", Self::WheelRight),
        ("MiddleClick", Self::MiddleClick),
        ("Button4", Self::Button4),
        ("Button5", Self::Button5),
        ("Swipe3Left", Self::Swipe3Left),
        ("Swipe3Right", Self::Swipe3Right),
        ("Swipe3Up", Self::Swipe3Up),
        ("Swipe3Down", Self::Swipe3Down),
        ("Swipe4Left", Self::Swipe4Left),
        ("Swipe4Right", Self::Swipe4Right),
        ("Swipe4Up", Self::Swipe4Up),
        ("Swipe4Down", Self::Swipe4Down),
    ];

    fn parse(text: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(text))
            .map(|&(_, trigger)| trigger)
    }

    pub(crate) fn name(self) -> Option<&'static str> {
        Self::ALL
            .iter()
            .find(|(_, trigger)| *trigger == self)
            .map(|&(name, _)| name)
    }

    #[must_use]
    pub const fn wheel(self) -> bool {
        matches!(
            self,
            Self::WheelUp | Self::WheelDown | Self::WheelLeft | Self::WheelRight
        )
    }

    /// Whether it is a three- or four-finger swipe, which takes no held key.
    #[must_use]
    pub const fn swipe(self) -> bool {
        matches!(
            self,
            Self::Swipe3Left
                | Self::Swipe3Right
                | Self::Swipe3Up
                | Self::Swipe3Down
                | Self::Swipe4Left
                | Self::Swipe4Right
                | Self::Swipe4Up
                | Self::Swipe4Down
        )
    }

    /// Whether a swipe down, which runs a `bar-panel` command only to close
    /// its open panel, so it never opens one.
    #[must_use]
    pub const fn closes(self) -> bool {
        matches!(self, Self::Swipe3Down | Self::Swipe4Down)
    }

    /// What a swipe may do with a bar panel: down only closes one, and any
    /// other way only opens one.
    #[must_use]
    pub const fn panel_way(self) -> PanelWay {
        if self.closes() {
            PanelWay::Close
        } else {
            PanelWay::Open
        }
    }

    /// The swipe of this many fingers this way, if Nimble reads it.
    #[must_use]
    pub const fn of_swipe(fingers: usize, toward: Toward) -> Option<Self> {
        Some(match (fingers, toward) {
            (3, Toward::Left) => Self::Swipe3Left,
            (3, Toward::Right) => Self::Swipe3Right,
            (3, Toward::Up) => Self::Swipe3Up,
            (3, Toward::Down) => Self::Swipe3Down,
            (4, Toward::Left) => Self::Swipe4Left,
            (4, Toward::Right) => Self::Swipe4Right,
            (4, Toward::Up) => Self::Swipe4Up,
            (4, Toward::Down) => Self::Swipe4Down,
            _ => return None,
        })
    }
}

/// Whether a swipe's `bar-panel` command may only open its panel or only
/// close it, as running it toggles the panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelWay {
    Open,
    Close,
}

/// The way the fingers move in a swipe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toward {
    Left,
    Right,
    Up,
    Down,
}

impl Toward {
    const fn along(vertical: bool, toward_end: bool) -> Self {
        match (vertical, toward_end) {
            (false, false) => Self::Left,
            (false, true) => Self::Right,
            (true, false) => Self::Up,
            (true, true) => Self::Down,
        }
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
                            "{text}: name the wheel, a button or a swipe: WheelUp, WheelDown, WheelLeft, WheelRight, MiddleClick, Button4, Button5, or Swipe3 or Swipe4 with Left, Right, Up or Down."
                        )
                    })?);
                }
                _ => return Err(format!("{text}: use one wheel direction or button.")),
            }
        }
        let trigger = trigger.ok_or_else(|| format!("{text}: name the wheel or a button."))?;
        if trigger.swipe() {
            return if keys == Modifiers::default() {
                Ok(Self { keys, trigger })
            } else {
                Err(format!("{text}: a swipe takes no held key."))
            };
        }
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

impl Run {
    /// Whether it opens or closes a bar panel, such as `bar-panel overview`,
    /// which a swipe runs at most once.
    #[must_use]
    pub fn toggles_panel(&self) -> bool {
        matches!(self, Self::Command(text) if text.starts_with("bar-panel "))
    }
}

/// The bindings Nimble sets up for you: on a Mac, `⌃ ⌥` with the wheel
/// steps through windows, like the move key it shares. Swipes, used only
/// while `[tiling.pointer] swipes` is on, follow the fingers: three
/// sideways step windows, four sideways step Workspaces, and four up and
/// down open and close the overview where the bar can take the keyboard.
#[must_use]
pub const fn defaults(platform: Platform) -> &'static [(&'static str, &'static str)] {
    match platform {
        Platform::Macos => &[
            ("Control+Alt+WheelUp", "previous"),
            ("Control+Alt+WheelDown", "next"),
            ("Swipe3Left", "next"),
            ("Swipe3Right", "previous"),
            ("Swipe4Left", "workspace-next"),
            ("Swipe4Right", "workspace-previous"),
            ("Swipe4Up", OVERVIEW),
            ("Swipe4Down", OVERVIEW),
        ],
        Platform::Linux => &[
            ("Swipe3Left", "next"),
            ("Swipe3Right", "previous"),
            ("Swipe4Left", "workspace-next"),
            ("Swipe4Right", "workspace-previous"),
            ("Swipe4Up", OVERVIEW),
            ("Swipe4Down", OVERVIEW),
        ],
        // The bar can't take the keyboard on Windows, so the overview waits.
        Platform::Windows => &[
            ("Swipe3Left", "next"),
            ("Swipe3Right", "previous"),
            ("Swipe4Left", "workspace-next"),
            ("Swipe4Right", "workspace-previous"),
        ],
    }
}

const OVERVIEW: &str = "bar-panel overview";

/// The bindings one system acts on, read from `[tiling.gestures]` with the
/// defaults it leaves alone.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Gestures {
    bound: Arc<[(Chord, Run)]>,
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
        Self {
            bound: bound.into(),
        }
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

    /// The command a swipe runs, if any.
    #[must_use]
    pub fn swipe(&self, trigger: Trigger) -> Option<&Run> {
        self.bound
            .iter()
            .find(|(chord, _)| chord.trigger == trigger && chord.keys == Modifiers::default())
            .map(|(_, run)| run)
    }

    #[must_use]
    pub fn swipes_along(&self, fingers: usize, vertical: bool) -> bool {
        [false, true]
            .into_iter()
            .filter_map(|toward_end| {
                Trigger::of_swipe(fingers, Toward::along(vertical, toward_end))
            })
            .any(|trigger| self.swipe(trigger).is_some())
    }

    /// Every bound wheel and button chord, so a grab can take it.
    pub fn chords(&self) -> impl Iterator<Item = Chord> + '_ {
        self.bound
            .iter()
            .map(|(chord, _)| *chord)
            .filter(|chord| !chord.trigger.swipe())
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

/// How far the fingers travel along a swipe, in steps, before it picks
/// sideways or up and down.
const SWIPE_AXIS: f64 = 0.25;

const FLICK: f64 = 0.4;

/// Turns three- and four-finger touch frames into swipe steps. A source
/// reports where the fingers' middle is, in steps of its set distance with
/// y growing downward. A long swipe takes one step per distance travelled.
/// Fewer than three fingers are ignored; a swipe is cancelled when the
/// finger count changes after it has started moving or a button goes down,
/// and stays cancelled until the fingers lift.
#[derive(Debug, Default)]
pub struct SwipeSteps {
    fingers: usize,
    start: (f64, f64),
    vertical: Option<bool>,
    along: f64,
    taken: i64,
    stepped: bool,
    cancelled: bool,
}

impl SwipeSteps {
    /// One touch frame. Returns the swipe to run and how many steps.
    pub fn frame(
        &mut self,
        fingers: usize,
        at: (f64, f64),
        button: bool,
    ) -> Option<(Trigger, u32)> {
        if fingers < 3 {
            let flick = self.flick();
            *self = Self::default();
            return flick;
        }
        if button {
            self.cancelled = true;
        }
        if self.cancelled {
            return None;
        }
        if fingers != self.fingers {
            if self.vertical.is_some() {
                let flick = (fingers < self.fingers).then(|| self.flick()).flatten();
                self.cancelled = true;
                return flick;
            }
            // Fingers rarely land at once: start over until it moves.
            self.fingers = fingers;
            self.start = at;
            return None;
        }
        let moved = (at.0 - self.start.0, at.1 - self.start.1);
        let vertical = match self.vertical {
            Some(vertical) => vertical,
            None if moved.0.abs().max(moved.1.abs()) >= SWIPE_AXIS => {
                let vertical = moved.1.abs() > moved.0.abs();
                self.vertical = Some(vertical);
                vertical
            }
            None => return None,
        };
        let along = if vertical { moved.1 } else { moved.0 };
        self.along = along;
        let reached = along.trunc() as i64;
        let steps = reached - self.taken;
        if steps == 0 {
            return None;
        }
        self.taken = reached;
        self.stepped = true;
        let trigger = Trigger::of_swipe(fingers, Toward::along(vertical, steps > 0))?;
        Some((
            trigger,
            u32::try_from(steps.unsigned_abs()).unwrap_or(u32::MAX),
        ))
    }

    fn flick(&self) -> Option<(Trigger, u32)> {
        if self.cancelled || self.stepped || self.along.abs() < FLICK {
            return None;
        }
        let toward = Toward::along(self.vertical?, self.along > 0.0);
        Some((Trigger::of_swipe(self.fingers, toward)?, 1))
    }

    /// Cancels the swipe under way, as a button went down, until the
    /// fingers lift.
    pub fn cancel(&mut self) {
        if self.touching() {
            self.cancelled = true;
        }
    }

    #[must_use]
    pub fn axis(&self) -> Option<(usize, bool)> {
        Some((self.fingers, self.vertical?))
    }

    /// Whether a swipe of three or more fingers is under way.
    #[must_use]
    pub const fn touching(&self) -> bool {
        self.fingers >= 3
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
            let gestures = Gestures::new(&BTreeMap::new(), platform);
            assert_eq!(gestures.chords().count(), 0);
            assert_eq!(gestures.command(CONTROL_ALT, Trigger::WheelDown), None);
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

    #[test]
    fn swipes_follow_the_fingers_and_four_up_opens_the_overview_where_the_bar_takes_keys() {
        for platform in [Platform::Macos, Platform::Linux, Platform::Windows] {
            let gestures = Gestures::new(&BTreeMap::new(), platform);
            assert_eq!(
                gestures.swipe(Trigger::Swipe3Left),
                Some(&Run::Command("next".into()))
            );
            assert_eq!(
                gestures.swipe(Trigger::Swipe4Right),
                Some(&Run::Command("workspace-previous".into()))
            );
            let overview = gestures.swipe(Trigger::Swipe4Up);
            assert_eq!(overview.is_some(), platform != Platform::Windows);
            assert_eq!(gestures.swipe(Trigger::Swipe4Down), overview);
            assert_eq!(gestures.swipe(Trigger::Swipe3Up), None);
        }
        assert!(Trigger::Swipe4Down.closes() && !Trigger::Swipe4Up.closes());
    }

    #[test]
    fn a_swipe_takes_no_held_key_and_can_be_changed_or_turned_off() {
        assert!(Chord::parse("Alt+Swipe3Left").is_err());
        assert!(Chord::parse("WheelDown").is_err());
        let changed = Gestures::new(
            &table(&[
                ("swipe3up", "toggle-float".into()),
                ("Swipe3Left", OFF.into()),
            ]),
            Platform::Linux,
        );
        assert_eq!(
            changed.swipe(Trigger::Swipe3Up),
            Some(&Run::Command("toggle-float".into()))
        );
        assert_eq!(changed.swipe(Trigger::Swipe3Left), None);
        assert_eq!(changed.command(ALT, Trigger::Swipe3Up), None);
        assert!(problems(&table(&[("Swipe3Up", "next".into())])).is_empty());
    }

    #[test]
    fn a_swipe_steps_once_per_distance_and_a_long_one_takes_more() {
        let mut swipe = SwipeSteps::default();
        assert_eq!(swipe.frame(3, (0.0, 0.0), false), None);
        assert_eq!(swipe.frame(3, (-0.6, 0.1), false), None);
        assert_eq!(
            swipe.frame(3, (-1.1, 0.2), false),
            Some((Trigger::Swipe3Left, 1))
        );
        assert_eq!(swipe.frame(3, (-1.9, 0.9), false), None, "keeps its axis");
        assert_eq!(
            swipe.frame(3, (-4.2, 0.9), false),
            Some((Trigger::Swipe3Left, 3))
        );
        assert_eq!(
            swipe.frame(3, (-2.5, 0.9), false),
            Some((Trigger::Swipe3Right, 2)),
            "coming back steps back"
        );
        assert_eq!(swipe.frame(0, (0.0, 0.0), false), None);
        assert_eq!(swipe.frame(4, (0.0, 0.0), false), None);
        assert_eq!(
            swipe.frame(4, (0.1, -1.0), false),
            Some((Trigger::Swipe4Up, 1))
        );
    }

    #[test]
    fn fewer_than_three_fingers_are_ignored_and_a_fourth_may_land_late() {
        let mut swipe = SwipeSteps::default();
        assert_eq!(swipe.frame(2, (0.0, 0.0), false), None);
        assert_eq!(swipe.frame(2, (3.0, 0.0), false), None);
        assert!(!swipe.touching());
        assert_eq!(swipe.frame(3, (0.0, 0.0), false), None);
        assert_eq!(swipe.frame(4, (0.1, 0.0), false), None);
        assert_eq!(
            swipe.frame(4, (1.2, 0.0), false),
            Some((Trigger::Swipe4Right, 1))
        );
    }

    #[test]
    fn a_finger_change_or_a_button_cancels_the_swipe_until_the_fingers_lift() {
        let mut swipe = SwipeSteps::default();
        swipe.frame(3, (0.0, 0.0), false);
        swipe.frame(3, (0.5, 0.0), false);
        assert_eq!(swipe.frame(4, (1.5, 0.0), false), None);
        assert_eq!(swipe.frame(4, (3.5, 0.0), false), None);
        assert_eq!(swipe.frame(3, (5.5, 0.0), false), None);
        swipe.frame(1, (0.0, 0.0), false);
        swipe.frame(3, (0.0, 0.0), false);
        assert_eq!(swipe.frame(3, (0.0, 0.3), true), None);
        assert_eq!(swipe.frame(3, (0.0, 2.0), false), None);
        swipe.frame(0, (0.0, 0.0), false);
        swipe.frame(3, (0.0, 0.0), false);
        assert_eq!(
            swipe.frame(3, (0.0, 1.0), false),
            Some((Trigger::Swipe3Down, 1))
        );
    }

    #[test]
    fn a_short_flick_takes_one_step_when_the_first_finger_lifts() {
        let mut swipe = SwipeSteps::default();
        swipe.frame(4, (0.0, 0.0), false);
        assert_eq!(swipe.frame(4, (0.7, 0.1), false), None);
        assert_eq!(
            swipe.frame(3, (0.2, 0.0), false),
            Some((Trigger::Swipe4Right, 1))
        );
        assert_eq!(swipe.frame(3, (2.2, 0.0), false), None);
        assert_eq!(swipe.frame(0, (0.0, 0.0), false), None);
        swipe.frame(3, (0.0, 0.0), false);
        swipe.frame(3, (0.0, -0.5), false);
        assert_eq!(
            swipe.frame(0, (0.0, 0.0), false),
            Some((Trigger::Swipe3Up, 1))
        );
    }

    #[test]
    fn a_nudge_a_finished_step_or_a_cancelled_swipe_takes_no_step_on_lifting() {
        let mut swipe = SwipeSteps::default();
        swipe.frame(3, (0.0, 0.0), false);
        swipe.frame(3, (0.3, 0.0), false);
        assert_eq!(swipe.frame(0, (0.0, 0.0), false), None, "a nudge");
        swipe.frame(3, (0.0, 0.0), false);
        swipe.frame(3, (1.8, 0.0), false);
        assert_eq!(swipe.frame(0, (0.0, 0.0), false), None, "already stepped");
        swipe.frame(3, (0.0, 0.0), false);
        swipe.frame(3, (1.2, 0.0), false);
        swipe.frame(3, (0.8, 0.0), false);
        assert_eq!(swipe.frame(0, (0.0, 0.0), false), None, "came back");
        swipe.frame(3, (0.0, 0.0), false);
        swipe.frame(3, (0.7, 0.0), false);
        swipe.cancel();
        assert_eq!(swipe.frame(0, (0.0, 0.0), false), None, "cancelled");
    }

    #[test]
    fn five_fingers_run_nothing() {
        let mut swipe = SwipeSteps::default();
        swipe.frame(5, (0.0, 0.0), false);
        assert_eq!(swipe.frame(5, (2.0, 0.0), false), None);
    }
}
