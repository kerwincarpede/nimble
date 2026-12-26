use super::Event;
use crate::{
    leader::shortcut::parse,
    runtime::action::Platform,
    tiling::{
        actions::{Action, DeskCommand},
        rules::{ShortcutConfig, ShortcutValue},
    },
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::mpsc::Sender,
    time::{Duration, Instant},
};
use tauri_plugin_global_shortcut::{Code, Modifiers, Shortcut};
#[cfg(not(target_os = "linux"))]
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) enum Binding {
    Window(Action),
    Desk(DeskCommand),
    Run(String),
    Pause,
    Stay(Action),
    WorkspaceLayer { key: String, shortcut: Shortcut },
    Escape,
}
type Bindings = BTreeMap<u32, (Shortcut, Binding)>;

fn command(text: &str) -> Result<Binding, String> {
    if text.trim() == "pause" {
        return Ok(Binding::Pause);
    }
    if let Some(action) = text
        .strip_suffix(" --stay")
        .and_then(|text| Action::parse(text.trim_end()))
        .filter(|action| action.repeats())
    {
        return Ok(Binding::Stay(action));
    }
    if let Some(action) = Action::parse(text) {
        return Ok(Binding::Window(action));
    }
    DeskCommand::parse(text)
        .map(Binding::Desk)
        .ok_or_else(|| format!("Unknown window command: {text}"))
}

/// What a wheel or button binding runs, or `None` for a command Nimble
/// doesn't know, which the configuration reports.
pub(super) fn gesture_binding(run: &crate::tiling::gestures::Run) -> Option<Binding> {
    match run {
        crate::tiling::gestures::Run::Command(text) => command(text).ok(),
        crate::tiling::gestures::Run::Shell(script) => Some(Binding::Run(script.clone())),
    }
}

pub(crate) const DEFAULT_TOGGLE_NIMBLE: Option<&str> = if cfg!(target_os = "macos") {
    Some("Alt+Backquote")
} else {
    None
};

fn default_toggle(
    config: &ShortcutConfig,
    taken: impl Fn(u32) -> bool,
) -> Option<(Shortcut, Binding)> {
    let named = |text: &str| Action::parse(text.trim()) == Some(Action::ToggleNimble);
    let configured = config.direct.values().any(|value| match value {
        ShortcutValue::Command(text) => named(text),
        ShortcutValue::Run(_) => false,
    }) || config.service.values().any(|text| named(text));
    let key = parse(DEFAULT_TOGGLE_NIMBLE?).ok()?;
    (!configured && !taken(key.id())).then_some((key, Binding::Window(Action::ToggleNimble)))
}

fn add_workspace_layer(out: &mut Bindings, config: &ShortcutConfig) {
    let layer = &config.workspace_layer;
    if !layer.enabled {
        return;
    }
    for item in &layer.items {
        if let Ok(key) = layer.shortcut(item.key()) {
            out.entry(key.id()).or_insert_with(|| {
                (
                    key,
                    Binding::WorkspaceLayer {
                        key: item.key().into(),
                        shortcut: key,
                    },
                )
            });
        }
    }
}

fn names_cycle_layout(config: &ShortcutConfig) -> bool {
    let named = |text: &str| Action::parse(text.trim()) == Some(Action::CycleLayout);
    config
        .direct
        .values()
        .any(|value| matches!(value, ShortcutValue::Command(text) if named(text)))
        || config.service.values().any(|text| named(text))
}

pub(super) fn matching(config: &ShortcutConfig) -> Result<impl FnMut() -> usize + use<>, String> {
    let mut keys = Shortcuts {
        registered: bindings(config, false)?,
        ..Shortcuts::default()
    };
    let ids: Vec<u32> = keys.registered.keys().copied().collect();
    let now = Instant::now();
    Ok(move || {
        ids.iter()
            .filter(|id| {
                let found = keys.key(**id, true, now).is_some();
                keys.key(**id, false, now);
                found
            })
            .count()
    })
}

fn suppressed(config: &ShortcutConfig, key: Shortcut, binding: &Binding) -> bool {
    !config.workspace_layer.enabled
        && config.workspace_layer.owns(key)
        && matches!(binding, Binding::Desk(_))
}

fn bindings(config: &ShortcutConfig, service: bool) -> Result<Bindings, String> {
    let cycle_key = if !service && cfg!(target_os = "macos") {
        Some(parse("Alt+T")?)
    } else {
        None
    };
    let cycles = cycle_key.is_some() && names_cycle_layout(config);
    let mut out = Bindings::new();
    if service {
        let escape = parse("Escape")?;
        out.insert(escape.id(), (escape, Binding::Escape));
    }
    let entries: Vec<(&String, Result<Binding, String>)> = if service {
        config
            .service
            .iter()
            .map(|(chord, text)| (chord, command(text)))
            .collect()
    } else {
        config
            .direct
            .iter()
            .map(|(chord, value)| {
                let binding = match value {
                    ShortcutValue::Command(text) => command(text),
                    ShortcutValue::Run(run) if run.run.trim().is_empty() => {
                        Err(format!("Shortcut {chord} needs a command to run."))
                    }
                    ShortcutValue::Run(run) => Ok(Binding::Run(run.run.clone())),
                };
                (chord, binding)
            })
            .collect()
    };
    for (chord, binding) in entries {
        let key = parse(chord)?;
        if !service && key.mods.is_empty() {
            return Err(format!("Direct shortcut {chord} needs a modifier."));
        }
        let mut binding = binding?;
        if cycle_key == Some(key)
            && !cycles
            && matches!(
                binding,
                Binding::Window(Action::Layout | Action::ChooseLayout)
            )
        {
            binding = Binding::Window(Action::CycleLayout);
        }
        if !service && suppressed(config, key, &binding) {
            continue;
        }
        if service && binding == Binding::Window(Action::Service) {
            return Err("Service shortcuts must select an action.".into());
        }
        if out.insert(key.id(), (key, binding)).is_some() {
            return Err(format!("Another shortcut already uses {chord}."));
        }
    }
    if !service {
        if let Some((key, binding)) = default_toggle(config, |id| out.contains_key(&id)) {
            out.insert(key.id(), (key, binding));
        }
        add_workspace_layer(&mut out, config);
        if let Some(key) = cycle_key
            && !out
                .values()
                .any(|(_, binding)| *binding == Binding::Window(Action::CycleLayout))
            && !config
                .service
                .values()
                .any(|command| Action::parse(command.trim()) == Some(Action::CycleLayout))
        {
            out.entry(key.id())
                .or_insert((key, Binding::Window(Action::CycleLayout)));
        }
    }
    Ok(out)
}

pub(super) fn configured_keys(config: &ShortcutConfig) -> BTreeSet<u32> {
    [false, true]
        .into_iter()
        .filter_map(|service| bindings(config, service).ok())
        .flat_map(Bindings::into_values)
        .map(|(key, _)| key)
        .filter(|key| !reserved(Platform::current(), *key))
        .map(|key| key.id())
        .collect()
}

/// The direct key that really runs Choose Workspace layout, as written in the
/// configuration, or nothing when none does (a key the system keeps, or one
/// turned into Cycle layout on macOS, does not count).
pub(super) fn choose_layout_chord(config: &ShortcutConfig) -> Option<String> {
    let active = bindings(config, false).ok()?;
    config.direct.iter().find_map(|(chord, value)| {
        let ShortcutValue::Command(text) = value else {
            return None;
        };
        if Action::parse(text.trim()) != Some(Action::ChooseLayout) {
            return None;
        }
        let key = parse(chord).ok()?;
        if reserved(Platform::current(), key) {
            return None;
        }
        matches!(
            active.get(&key.id()),
            Some((_, Binding::Window(Action::ChooseLayout)))
        )
        .then(|| chord.clone())
    })
}

fn standing(config: &ShortcutConfig) -> Bindings {
    let mut out = Bindings::new();
    let mut taken = BTreeSet::new();
    for (chord, value) in &config.direct {
        let Ok(key) = parse(chord) else { continue };
        taken.insert(key.id());
        if let ShortcutValue::Command(text) = value
            && !key.mods.is_empty()
            && let Some(action) = Action::parse(text.trim()).filter(|action| action.standing())
        {
            out.insert(key.id(), (key, Binding::Window(action)));
        }
    }
    if let Some((key, binding)) = default_toggle(config, |id| taken.contains(&id)) {
        out.insert(key.id(), (key, binding));
    }
    add_workspace_layer(&mut out, config);
    out
}

/// Keys the system keeps for itself. Nimble never takes Alt+Tab, Alt+F4 or
/// Alt+Space off macOS, nor Windows-key shortcuts on Windows. A shared
/// configuration may still hold them for a Mac, so they are skipped and
/// reported rather than refusing the whole configuration.
pub(super) fn reserved(platform: Platform, key: Shortcut) -> bool {
    match platform {
        Platform::Macos => false,
        Platform::Windows | Platform::Linux => {
            (key.mods.contains(Modifiers::ALT) && matches!(key.key, Code::Tab | Code::F4))
                || (key.mods == Modifiers::ALT && key.key == Code::Space)
                || (platform == Platform::Windows && key.mods.contains(Modifiers::SUPER))
        }
    }
}

fn system_name(platform: Platform) -> &'static str {
    match platform {
        Platform::Macos => "macOS",
        Platform::Windows => "Windows",
        Platform::Linux => "Your desktop",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Scope {
    Off,
    Nimble,
    All,
}

const RETRY_REFUSED: Duration = Duration::from_secs(10);

pub(super) trait Registrar {
    fn register(&self, key: Shortcut, tx: &Sender<Event>) -> Result<(), String>;
    fn unregister(&self, key: Shortcut) -> Result<(), String>;
    /// Whether keys go through the desktop's shortcuts portal, which binds a
    /// whole set at once and may ask the user each time it changes.
    fn portal(&self) -> bool {
        false
    }
    /// Hands the portal every key the configuration binds, and the ones that
    /// act now. Holding keys for recording or pausing changes only `active`.
    fn bind_portal(&self, _bound: &[Shortcut], _active: &BTreeSet<u32>, _tx: &Sender<Event>) {}
    /// Keys the portal didn't bind, or why it can't.
    fn portal_problem(&self) -> Option<String> {
        None
    }
}

/// Keys bound through the desktop's shortcuts portal on Wayland, where the
/// global shortcut plugin can't see keys. Only `active` keys act.
#[derive(Default)]
struct PortalKeys {
    active: BTreeSet<u32>,
    tx: Option<Sender<Event>>,
}

impl PortalKeys {
    fn press(&self, id: u32) -> bool {
        let Some(tx) = self.tx.as_ref().filter(|_| self.active.contains(&id)) else {
            return false;
        };
        // The portal reports an activation, not a key held down.
        tx.send(Event::Key(id, true)).is_ok() && tx.send(Event::Key(id, false)).is_ok()
    }
}

static PORTAL: std::sync::Mutex<Option<PortalKeys>> = std::sync::Mutex::new(None);

fn portal_keys<T>(change: impl FnOnce(&mut PortalKeys) -> T) -> T {
    let mut guard = PORTAL.lock().unwrap_or_else(|p| p.into_inner());
    change(guard.get_or_insert_with(PortalKeys::default))
}

/// Runs a Workspace or window key the portal reported.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(super) fn portal_key(id: u32) {
    portal_keys(|keys| keys.press(id));
}

fn on_wayland() -> bool {
    crate::leader::input::session() == crate::leader::input::Session::Wayland
}

impl Registrar for tauri::AppHandle {
    #[cfg(target_os = "linux")]
    fn register(&self, key: Shortcut, tx: &Sender<Event>) -> Result<(), String> {
        use crate::x11_shortcuts::{Refusal, shortcuts};
        if on_wayland() {
            return Ok(());
        }
        let sender = tx.clone();
        shortcuts()
            .register(key, move |pressed| {
                let _ = sender.send(Event::Key(key.id(), pressed));
            })
            .map_err(|refusal| match refusal {
                Refusal::InNimble(_) => "already registered in Nimble".to_owned(),
                refusal => refusal.to_string(),
            })
    }
    #[cfg(not(target_os = "linux"))]
    fn register(&self, key: Shortcut, tx: &Sender<Event>) -> Result<(), String> {
        let plugin = self.global_shortcut();
        if plugin.is_registered(key) {
            return Err("already registered in Nimble".to_owned());
        }
        let sender = tx.clone();
        plugin
            .on_shortcut(key, move |_, key, event| {
                let _ = sender.send(Event::Key(
                    key.id(),
                    event.state() == ShortcutState::Pressed,
                ));
            })
            .map_err(|e| e.to_string())?;
        #[cfg(target_os = "macos")]
        {
            let sender = tx.clone();
            let press = move || {
                let _ = sender.send(Event::Key(key.id(), true));
                let _ = sender.send(Event::Key(key.id(), false));
            };
            crate::leader::shortcut::set_secure_window_key(
                self,
                key,
                Some(std::sync::Arc::new(press)),
            );
        }
        Ok(())
    }
    #[cfg(target_os = "linux")]
    fn unregister(&self, key: Shortcut) -> Result<(), String> {
        if on_wayland() {
            return Ok(());
        }
        crate::x11_shortcuts::shortcuts().unregister(key)
    }
    #[cfg(not(target_os = "linux"))]
    fn unregister(&self, key: Shortcut) -> Result<(), String> {
        self.global_shortcut()
            .unregister(key)
            .map_err(|e| e.to_string())?;
        #[cfg(target_os = "macos")]
        crate::leader::shortcut::set_secure_window_key(self, key, None);
        Ok(())
    }
    fn portal(&self) -> bool {
        on_wayland()
    }
    fn bind_portal(&self, bound: &[Shortcut], active: &BTreeSet<u32>, tx: &Sender<Event>) {
        portal_keys(|keys| {
            keys.active.clone_from(active);
            keys.tx = Some(tx.clone());
        });
        let chords: Vec<_> = bound
            .iter()
            .map(|key| (key.id(), key.to_string()))
            .collect();
        crate::leader::portal::workspace_keys(self, &chords);
    }
    fn portal_problem(&self) -> Option<String> {
        crate::leader::portal::workspace_problem()
    }
}

struct DesiredCache {
    config: ShortcutConfig,
    scope: Scope,
    service: bool,
    error: Option<String>,
}

#[derive(Default)]
pub(super) struct Shortcuts {
    registered: Bindings,
    wanted: Bindings,
    cached: Option<DesiredCache>,
    refused: Option<String>,
    retry_at: Option<Instant>,
    service: bool,
    held: BTreeSet<u32>,
    repeat: Option<(u32, Action, Instant)>,
    /// The system whose reserved keys are skipped. `None` skips none.
    system: Option<Platform>,
    /// The configuration and keys last handed to the shortcuts portal.
    portal_bound: Option<(ShortcutConfig, Vec<Shortcut>)>,
    portal_active: Option<BTreeSet<u32>>,
    #[cfg(test)]
    rebuilds: usize,
}
impl Shortcuts {
    pub(super) fn system() -> Self {
        Self {
            system: Some(Platform::current()),
            ..Self::default()
        }
    }

    pub(super) fn has_registered(&self) -> bool {
        !self.registered.is_empty()
    }

    #[cfg(any(test, target_os = "macos"))]
    pub(super) fn direct_chord(&self, action: Action) -> Option<Shortcut> {
        if self.service {
            return None;
        }
        self.registered
            .values()
            .find_map(|(key, binding)| (*binding == Binding::Window(action)).then_some(*key))
    }

    pub fn service(&mut self) {
        self.service = true;
        self.repeat = None;
    }
    pub fn in_service(&self) -> bool {
        self.service
    }
    pub fn cancel(&mut self) {
        self.service = false;
        self.repeat = None;
        self.held.clear();
    }
    pub fn sync(
        &mut self,
        keys: &impl Registrar,
        tx: &Sender<Event>,
        config: &ShortcutConfig,
        scope: Scope,
        now: Instant,
    ) -> Result<Option<String>, String> {
        let result = self.sync_keys(keys, tx, config, now, scope);
        if !keys.portal() {
            return result;
        }
        self.settle_portal(keys, tx, config);
        match (result, keys.portal_problem()) {
            (Ok(None), problem) => Ok(problem),
            (Ok(Some(refused)), Some(problem)) => Ok(Some(format!("{refused} {problem}"))),
            (result, _) => result,
        }
    }

    /// Binds the configured keys through the portal once, and only binds
    /// again when the configuration changes. Holding keys for recording,
    /// pausing or service mode changes only which bound keys act.
    fn settle_portal(
        &mut self,
        keys: &impl Registrar,
        tx: &Sender<Event>,
        config: &ShortcutConfig,
    ) {
        let active: BTreeSet<u32> = self.registered.keys().copied().collect();
        if active.is_empty() && self.portal_bound.is_none() {
            return;
        }
        let stale = self
            .portal_bound
            .as_ref()
            .is_none_or(|(bound_for, _)| bound_for != config);
        if stale {
            let bound = match bindings(config, false) {
                Ok(all) => all
                    .values()
                    .map(|(key, _)| *key)
                    .filter(|key| !self.system.is_some_and(|system| reserved(system, *key)))
                    .collect(),
                Err(_) => match self.portal_bound.take() {
                    Some((_, bound)) => bound,
                    None => self.registered.values().map(|(key, _)| *key).collect(),
                },
            };
            self.portal_bound = Some((config.clone(), bound));
        }
        if stale || self.portal_active.as_ref() != Some(&active) {
            let bound = self
                .portal_bound
                .as_ref()
                .map_or(&[][..], |(_, bound)| bound);
            keys.bind_portal(bound, &active, tx);
            self.portal_active = Some(active);
        }
    }

    fn sync_keys(
        &mut self,
        keys: &impl Registrar,
        tx: &Sender<Event>,
        config: &ShortcutConfig,
        now: Instant,
        scope: Scope,
    ) -> Result<Option<String>, String> {
        if scope != Scope::All {
            self.cancel();
        }
        let retry = self.retry_at.is_some_and(|at| now >= at);
        let cache_hit = self.cached.as_ref().is_some_and(|cached| {
            cached.scope == scope && cached.service == self.service && cached.config == *config
        });
        let rebuilt = if cache_hit {
            if let Some(error) = self.cached.as_ref().and_then(|cached| cached.error.clone()) {
                return Err(error);
            }
            if !retry {
                return Ok(self.refused.clone());
            }
            None
        } else {
            #[cfg(test)]
            {
                self.rebuilds += 1;
            }
            let built = match scope {
                Scope::All => bindings(config, self.service),
                Scope::Nimble => Ok(standing(config)),
                Scope::Off => Ok(Bindings::new()),
            };
            let next = match built {
                Ok(next) => next,
                Err(error) => {
                    self.cached = Some(DesiredCache {
                        config: config.clone(),
                        scope,
                        service: self.service,
                        error: Some(error.clone()),
                    });
                    return Err(error);
                }
            };
            if self.wanted == next && !retry {
                self.cached = Some(DesiredCache {
                    config: config.clone(),
                    scope,
                    service: self.service,
                    error: None,
                });
                return Ok(self.refused.clone());
            }
            Some(next)
        };
        if rebuilt.is_some() {
            self.cached = None;
        }
        let next = rebuilt.as_ref().unwrap_or(&self.wanted);
        let mut changed = false;
        let obsolete: Vec<_> = self
            .registered
            .iter()
            .filter(|(id, _)| !next.contains_key(*id))
            .map(|(&id, (key, _))| (id, *key))
            .collect();
        for (id, key) in obsolete {
            keys.unregister(key)
                .map_err(|e| format!("Cannot release {key}: {e}"))?;
            self.registered.remove(&id);
            changed = true;
        }
        let mut refused = Vec::new();
        let mut skipped = Vec::new();
        let mut reason = String::new();
        for (&id, (key, binding)) in next {
            if let Some((_, old)) = self.registered.get_mut(&id) {
                *old = binding.clone();
                continue;
            }
            if self.system.is_some_and(|system| reserved(system, *key)) {
                skipped.push(key.to_string());
                continue;
            }
            match keys.register(*key, tx) {
                Ok(()) => {
                    self.registered.insert(id, (*key, binding.clone()));
                    changed = true;
                }
                Err(e) => {
                    if refused.is_empty() {
                        reason = e;
                    }
                    refused.push(key.to_string());
                }
            }
        }
        if changed {
            self.held.clear();
            self.repeat = None;
        }
        if let Some(next) = rebuilt {
            self.wanted = next;
        }
        self.cached = Some(DesiredCache {
            config: config.clone(),
            scope,
            service: self.service,
            error: None,
        });
        let skipped = (!skipped.is_empty()).then(|| {
            format!(
                "Skipped {}: {} keeps {} for itself.",
                skipped.join(", "),
                system_name(self.system.unwrap_or(Platform::current())),
                if skipped.len() == 1 { "it" } else { "them" }
            )
        });
        if refused.is_empty() {
            self.refused = skipped;
            self.retry_at = None;
            return Ok(self.refused.clone());
        }
        let mut message = format!("Cannot register {}: {reason}", refused.join(", "));
        if let Some(skipped) = skipped {
            message = format!("{message}. {skipped}");
        }
        if self.service {
            self.retry_at = Some(now);
            return Err(message);
        }
        self.refused = Some(message);
        self.retry_at = Some(now + RETRY_REFUSED);
        Ok(self.refused.clone())
    }
    pub fn key(&mut self, id: u32, pressed: bool, now: Instant) -> Option<Binding> {
        if !pressed {
            self.held.remove(&id);
            if self.repeat.is_some_and(|(held, _, _)| held == id) {
                self.repeat = None;
            }
            return None;
        }
        let (_, binding) = self.registered.get(&id)?.clone();
        if !self.held.insert(id) {
            return None;
        }
        let one_shot = self.service && !matches!(binding, Binding::Stay(_));
        if one_shot {
            self.service = false;
        }
        if binding == Binding::Escape {
            return None;
        }
        if let Binding::Window(action) | Binding::Stay(action) = binding
            && action.repeats()
            && !one_shot
        {
            self.repeat = Some((id, action, now + Duration::from_millis(350)));
        }
        Some(binding)
    }
    pub fn repeat_at(&self) -> Option<Instant> {
        self.repeat.map(|(_, _, at)| at)
    }
    pub fn repeat(&mut self, now: Instant) -> Option<Action> {
        let (_, action, at) = self.repeat.as_mut()?;
        if now < *at {
            return None;
        }
        *at = now + Duration::from_millis(90);
        Some(*action)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, sync::mpsc};

    #[derive(Default)]
    struct Fake {
        refused: RefCell<BTreeSet<String>>,
        live: RefCell<BTreeSet<String>>,
    }
    impl Registrar for Fake {
        fn register(&self, key: Shortcut, _: &Sender<Event>) -> Result<(), String> {
            if self.refused.borrow().contains(&key.to_string()) {
                return Err("HotKey already registered".into());
            }
            self.live.borrow_mut().insert(key.to_string());
            Ok(())
        }
        fn unregister(&self, key: Shortcut) -> Result<(), String> {
            self.live.borrow_mut().remove(&key.to_string());
            Ok(())
        }
    }

    #[test]
    fn workspace_layer_switch_leaves_other_direct_and_service_keys_alone() {
        let config = direct(serde_json::json!({
            "Option+1": "workspace-switch Code", "Option+Shift+1": "workspace-send-and-follow Code",
            "Control+1": "desk-switch Mail", "Alt+H": "focus left"
        }));
        let mut config = config;
        config
            .service
            .insert("2".into(), "workspace-switch Mail".into());
        config.workspace_layer.enabled = false;
        let active = bindings(&config, false).unwrap();
        let id = |chord| parse(chord).unwrap().id();
        assert!(!active.contains_key(&id("Alt+1")));
        assert!(!active.contains_key(&id("Alt+Shift+1")));
        assert!(active.contains_key(&id("Control+1")));
        assert!(active.contains_key(&id("Alt+H")));
        assert!(bindings(&config, true).unwrap().contains_key(&id("2")));
        config.workspace_layer.enabled = true;
        assert!(
            bindings(&config, false)
                .unwrap()
                .contains_key(&id("Alt+Shift+1"))
        );
    }

    #[test]
    fn custom_workspace_layer_actions_stand_when_management_is_off_on_every_system() {
        let mut config = crate::tiling::TilingConfig::from_namespace(Some(&serde_json::json!({
            "shortcuts": {
                "direct": {"Control+1": "workspace-switch Code"},
                "workspaceLayer": {"modifier": "Control", "items": [{"type":"submenu", "label":"Tools", "key":"t", "items":[]}]}
            }
        }))).unwrap().shortcuts;
        let key = parse("Control+T").unwrap();
        let idle = standing(&config);
        assert!(!idle.contains_key(&parse("Control+1").unwrap().id()));
        assert_eq!(
            idle.get(&key.id()),
            Some(&(
                key,
                Binding::WorkspaceLayer {
                    key: "t".into(),
                    shortcut: key
                }
            ))
        );
        config.workspace_layer.enabled = false;
        assert!(!standing(&config).contains_key(&key.id()));
    }

    #[test]
    fn a_portal_activation_presses_and_releases_only_an_active_key() {
        let (tx, rx) = mpsc::channel();
        let key = parse("Alt+1").unwrap();
        let mut keys = PortalKeys::default();
        assert!(!keys.press(key.id()));
        keys.active.insert(key.id());
        keys.tx = Some(tx);
        assert!(keys.press(key.id()));
        assert!(!keys.press(parse("Alt+2").unwrap().id()));
        let events: Vec<_> = rx.try_iter().collect();
        assert!(matches!(
            events.as_slice(),
            [Event::Key(a, true), Event::Key(b, false)] if *a == key.id() && *b == key.id()
        ));
    }

    #[derive(Default)]
    struct FakePortal {
        binds: RefCell<Vec<(Vec<String>, BTreeSet<u32>)>>,
        problem: RefCell<Option<String>>,
    }
    impl Registrar for FakePortal {
        fn register(&self, _: Shortcut, _: &Sender<Event>) -> Result<(), String> {
            Ok(())
        }
        fn unregister(&self, _: Shortcut) -> Result<(), String> {
            Ok(())
        }
        fn portal(&self) -> bool {
            true
        }
        fn bind_portal(&self, bound: &[Shortcut], active: &BTreeSet<u32>, _: &Sender<Event>) {
            let bound = bound.iter().map(ToString::to_string).collect();
            self.binds.borrow_mut().push((bound, active.clone()));
        }
        fn portal_problem(&self) -> Option<String> {
            self.problem.borrow().clone()
        }
    }

    #[test]
    fn the_portal_binds_once_across_recording_pausing_and_resuming() {
        let (tx, _rx) = mpsc::channel();
        let portal = FakePortal::default();
        let mut keys = Shortcuts {
            system: Some(Platform::Linux),
            ..Default::default()
        };
        let tab = parse("Alt+Tab").unwrap().to_string();
        let now = Instant::now();
        let cfg = config();
        assert_eq!(
            keys.sync(&portal, &tx, &cfg, Scope::Off, now).unwrap(),
            None
        );
        assert!(
            portal.binds.borrow().is_empty(),
            "nothing is asked before keys act"
        );
        for scope in [
            Scope::All,
            Scope::Off,
            Scope::All,
            Scope::Nimble,
            Scope::All,
            Scope::All,
        ] {
            keys.sync(&portal, &tx, &cfg, scope, now).unwrap();
        }
        let binds = portal.binds.borrow().clone();
        let sets: BTreeSet<_> = binds.iter().map(|(bound, _)| bound.clone()).collect();
        assert_eq!(sets.len(), 1, "the bound set never changes");
        assert_eq!(binds.len(), 5, "only the active keys change: {binds:?}");
        assert!(binds[1].1.is_empty());
        assert_eq!(binds[0].1, binds[2].1);
        assert_eq!(binds[0].0.len(), bindings(&cfg, false).unwrap().len() - 1);
        assert!(
            binds.iter().all(|(bound, _)| !bound.contains(&tab)),
            "a reserved key never reaches the portal"
        );

        let mut changed = cfg.clone();
        changed.direct.remove("Alt+J");
        keys.sync(&portal, &tx, &changed, Scope::All, now).unwrap();
        assert_eq!(
            portal.binds.borrow().last().unwrap().0.len(),
            binds[0].0.len() - 1
        );

        *portal.problem.borrow_mut() = Some("Your desktop didn't approve ALT+1.".into());
        assert_eq!(
            keys.sync(&portal, &tx, &changed, Scope::All, now)
                .unwrap()
                .as_deref(),
            Some(
                format!("Skipped {tab}: Your desktop keeps it for itself. Your desktop didn't approve ALT+1.")
                    .as_str()
            )
        );
    }

    #[test]
    fn each_system_keeps_its_own_keys() {
        let key = |chord| parse(chord).unwrap();
        for system in [Platform::Windows, Platform::Linux] {
            for chord in ["Alt+Tab", "Alt+Shift+Tab", "Alt+F4", "Alt+Space"] {
                assert!(reserved(system, key(chord)), "{chord}");
            }
            for chord in ["Alt+1", "Alt+Shift+1", "Alt+J", "Control+Tab"] {
                assert!(!reserved(system, key(chord)), "{chord}");
            }
        }
        assert!(reserved(Platform::Windows, key("Super+E")));
        assert!(!reserved(Platform::Linux, key("Super+E")));
        for chord in ["Alt+Tab", "Alt+F4", "Alt+Space", "Super+E"] {
            assert!(!reserved(Platform::Macos, key(chord)), "{chord}");
        }
    }

    #[test]
    fn every_key_style_binds_only_keys_the_system_leaves_free() {
        type Scopes = BTreeMap<String, String>;
        let styles: BTreeMap<String, BTreeMap<String, Scopes>> =
            serde_json::from_str(include_str!("../../../src/test/styleChords.json")).unwrap();
        for (system, name) in [
            (Platform::Macos, "macos"),
            (Platform::Windows, "windows"),
            (Platform::Linux, "linux"),
        ] {
            assert!(!styles[name].is_empty(), "{name}");
            for (style, scopes) in &styles[name] {
                for (scope, chords) in scopes {
                    let mut seen = BTreeSet::new();
                    for chord in chords.split_whitespace() {
                        let key = parse(chord).unwrap_or_else(|error| panic!("{style}: {error}"));
                        assert!(!reserved(system, key), "{name} {style}: {chord}");
                        assert!(seen.insert(key.id()), "{name} {style} twice: {chord}");
                        assert!(
                            scope == "service" || !key.mods.is_empty(),
                            "{name} {style} without a modifier: {chord}"
                        );
                    }
                    assert!(
                        scope == "service" || seen.len() > 15,
                        "{name} {style}: {}",
                        seen.len()
                    );
                }
            }
        }
    }

    #[test]
    fn reserved_keys_are_skipped_and_reported_without_stopping_the_rest() {
        let (tx, _rx) = mpsc::channel();
        let fake = Fake::default();
        let now = Instant::now();
        let mut keys = Shortcuts {
            system: Some(Platform::Windows),
            ..Default::default()
        };
        let tab = parse("Alt+Tab").unwrap();
        let skipped = format!("Skipped {tab}: Windows keeps it for itself.");
        let report = keys.sync(&fake, &tx, &config(), Scope::All, now).unwrap();
        assert_eq!(report.as_deref(), Some(skipped.as_str()));
        assert!(!fake.live.borrow().contains(&tab.to_string()));
        assert_eq!(
            fake.live.borrow().len(),
            bindings(&config(), false).unwrap().len() - 1
        );
        assert_eq!(keys.key(tab.id(), true, now), None);
        assert_eq!(
            keys.sync(&fake, &tx, &config(), Scope::All, now + RETRY_REFUSED)
                .unwrap()
                .as_deref(),
            Some(skipped.as_str())
        );
        let taken = parse("Alt+1").unwrap();
        fake.refused.borrow_mut().insert(taken.to_string());
        let mut keys = Shortcuts {
            system: Some(Platform::Linux),
            ..Default::default()
        };
        assert_eq!(
            keys.sync(&fake, &tx, &config(), Scope::All, now)
                .unwrap()
                .as_deref(),
            Some(
                format!(
                    "Cannot register {taken}: HotKey already registered. \
                     Skipped {tab}: Your desktop keeps it for itself."
                )
                .as_str()
            )
        );
        let mut mac = Shortcuts {
            system: Some(Platform::Macos),
            ..Default::default()
        };
        let fake = Fake::default();
        assert_eq!(
            mac.sync(&fake, &tx, &config(), Scope::All, now).unwrap(),
            None
        );
        assert!(fake.live.borrow().contains(&tab.to_string()));
    }

    #[test]
    fn a_refused_chord_leaves_the_other_keys_working_and_is_retried() {
        let (tx, _rx) = mpsc::channel();
        let fake = Fake::default();
        let taken = parse("Alt+1").unwrap();
        fake.refused.borrow_mut().insert(taken.to_string());
        let mut keys = Shortcuts::default();
        let now = Instant::now();
        let refused = keys.sync(&fake, &tx, &config(), Scope::All, now).unwrap();
        assert_eq!(
            refused.as_deref(),
            Some(format!("Cannot register {taken}: HotKey already registered").as_str())
        );
        assert_eq!(
            fake.live.borrow().len(),
            bindings(&config(), false).unwrap().len() - 1
        );
        let tab = parse("Alt+Tab").unwrap();
        assert_eq!(
            keys.key(tab.id(), true, now),
            Some(Binding::Desk(DeskCommand::parse("desk-back").unwrap()))
        );
        assert_eq!(keys.key(taken.id(), true, now), None);
        fake.refused.borrow_mut().clear();
        assert!(
            keys.sync(&fake, &tx, &config(), Scope::All, now)
                .unwrap()
                .is_some()
        );
        assert!(!fake.live.borrow().contains(&taken.to_string()));
        let later = now + RETRY_REFUSED;
        assert_eq!(
            keys.sync(&fake, &tx, &config(), Scope::All, later).unwrap(),
            None
        );
        assert!(fake.live.borrow().contains(&taken.to_string()));
        assert_eq!(
            keys.sync(&fake, &tx, &config(), Scope::Off, later).unwrap(),
            None
        );
        assert!(fake.live.borrow().is_empty());
    }

    #[test]
    fn reports_only_a_registered_direct_key_for_display_awake() {
        let (tx, _rx) = mpsc::channel();
        let fake = Fake::default();
        let config = serde_json::from_value(serde_json::json!({
            "direct": { "Alt+C": "toggle-display-awake" },
            "service": { "C": "toggle-display-awake" },
        }))
        .unwrap();
        let mut keys = Shortcuts::default();
        let now = Instant::now();
        let action = Action::ToggleDisplayAwake;
        let chord = parse("Alt+C").unwrap();
        fake.refused.borrow_mut().insert(chord.to_string());
        keys.sync(&fake, &tx, &config, Scope::All, now).unwrap();
        assert_eq!(keys.direct_chord(action), None);

        fake.refused.borrow_mut().clear();
        let later = now + RETRY_REFUSED;
        keys.sync(&fake, &tx, &config, Scope::All, later).unwrap();
        assert_eq!(keys.direct_chord(action), Some(chord));
        assert_eq!(
            keys.key(chord.id(), true, later),
            Some(Binding::Window(action))
        );
        assert_eq!(keys.key(chord.id(), true, later), None);

        keys.service();
        keys.sync(&fake, &tx, &config, Scope::All, later).unwrap();
        assert_eq!(keys.direct_chord(action), None);
        keys.sync(&fake, &tx, &config, Scope::Off, later).unwrap();
        assert_eq!(keys.direct_chord(action), None);
    }

    #[test]
    fn a_refused_service_key_is_an_error() {
        let (tx, _rx) = mpsc::channel();
        let fake = Fake::default();
        fake.refused
            .borrow_mut()
            .insert(parse("J").unwrap().to_string());
        let mut keys = Shortcuts::default();
        keys.service();
        let error = keys
            .sync(&fake, &tx, &config(), Scope::All, Instant::now())
            .unwrap_err();
        assert!(error.starts_with("Cannot register "), "{error}");
    }
    fn config() -> ShortcutConfig {
        serde_json::from_value(serde_json::json!({
            "direct":{"Alt+Equal":"resize grow","Alt+Semicolon":"service","Alt+J":"focus left",
                "Alt+1":"desk-switch 1","Alt+Shift+1":"desk-send 1","Alt+Tab":"desk-back",
                "Alt+Comma":"desk-previous","Alt+Period":"desk-next","Alt+Enter":{"run":"open -a Terminal"},
                "Alt+C":{"run":"open -a Calendar"},"Alt+Shift+N":"toggle-nimble"},
            "service":{"J":"join left"}
        }))
        .unwrap()
    }
    #[test]
    fn configured_keys_are_the_direct_and_service_keys_nimble_can_take() {
        let keys = configured_keys(&config());
        let has = |chord: &str| keys.contains(&parse(chord).unwrap().id());
        assert!(has("Alt+J") && has("Alt+C") && has("J"));
        assert!(!has("Control+Alt+J"));
        assert_eq!(has("Alt+Tab"), cfg!(target_os = "macos"));
    }

    #[test]
    fn resize_repeats_only_while_pressed() {
        let mut keys = Shortcuts {
            registered: bindings(&config(), false).unwrap(),
            ..Default::default()
        };
        let id = parse("Alt+Equal").unwrap().id();
        let now = Instant::now();
        assert_eq!(keys.key(id, true, now), Some(Binding::Window(Action::Grow)));
        assert_eq!(keys.key(id, true, now), None);
        assert_eq!(keys.repeat(now), None);
        assert_eq!(
            keys.repeat(now + Duration::from_secs(1)),
            Some(Action::Grow)
        );
        keys.key(id, false, now);
        assert_eq!(keys.repeat(now + Duration::from_secs(2)), None);
        let focus = parse("Alt+J").unwrap().id();
        assert_eq!(
            keys.key(focus, true, now),
            Action::parse("focus left").map(Binding::Window)
        );
        assert_eq!(keys.repeat_at(), None);
    }
    #[test]
    fn service_exits_after_one_action_or_escape() {
        let cfg = config();
        let mut keys = Shortcuts {
            registered: bindings(&cfg, false).unwrap(),
            ..Default::default()
        };
        let now = Instant::now();
        let j = parse("J").unwrap().id();
        assert_eq!(keys.key(j, true, now), None);
        assert_eq!(
            keys.key(parse("Alt+Semicolon").unwrap().id(), true, now),
            Some(Binding::Window(Action::Service))
        );
        keys.service();
        keys.registered = bindings(&cfg, true).unwrap();
        assert_eq!(
            keys.key(j, true, now),
            Action::parse("join left").map(Binding::Window)
        );
        assert!(!keys.service);
        keys.service();
        assert_eq!(keys.key(parse("Escape").unwrap().id(), true, now), None);
        assert!(!keys.service);
        keys.cancel();
        assert!(keys.held.is_empty());
        assert_eq!(keys.repeat_at(), None);
    }
    #[test]
    fn desk_and_command_keys_run_once_per_press() {
        let mut keys = Shortcuts {
            registered: bindings(&config(), false).unwrap(),
            ..Default::default()
        };
        let now = Instant::now();
        let one = parse("Alt+1").unwrap().id();
        assert_eq!(
            keys.key(one, true, now),
            DeskCommand::parse("desk-switch 1").map(Binding::Desk)
        );
        assert_eq!(keys.key(one, true, now), None);
        assert_eq!(keys.repeat_at(), None);
        keys.key(one, false, now);
        assert!(keys.key(one, true, now).is_some());
        let back = parse("Alt+Tab").unwrap().id();
        assert_eq!(
            keys.key(back, true, now),
            DeskCommand::parse("desk-back").map(Binding::Desk)
        );
        for (chord, command) in [
            ("Alt+Shift+1", "desk-send 1"),
            ("Alt+Comma", "desk-previous"),
            ("Alt+Period", "desk-next"),
        ] {
            assert_eq!(
                keys.key(parse(chord).unwrap().id(), true, now),
                DeskCommand::parse(command).map(Binding::Desk)
            );
        }
        let mut bounded = config();
        bounded
            .direct
            .insert("Alt+Comma".into(), "workspace-previous --no-wrap".into());
        bounded
            .direct
            .insert("Alt+Period".into(), "workspace-next --no-wrap".into());
        bounded
            .direct
            .insert("Alt+Shift+Comma".into(), "desk-previous --no-wrap".into());
        bounded
            .direct
            .insert("Alt+Shift+Period".into(), "desk-next --no-wrap".into());
        let mut bounded_keys = Shortcuts {
            registered: bindings(&bounded, false).unwrap(),
            ..Default::default()
        };
        for (chord, command) in [
            ("Alt+Comma", "workspace-previous --no-wrap"),
            ("Alt+Period", "workspace-next --no-wrap"),
            ("Alt+Shift+Comma", "desk-previous --no-wrap"),
            ("Alt+Shift+Period", "desk-next --no-wrap"),
        ] {
            assert_eq!(
                bounded_keys.key(parse(chord).unwrap().id(), true, now),
                DeskCommand::parse(command).map(Binding::Desk)
            );
        }
        let run = parse("Alt+C").unwrap().id();
        assert_eq!(
            keys.key(run, true, now),
            Some(Binding::Run("open -a Calendar".into()))
        );
        assert_eq!(keys.key(run, true, now), None);
        assert_eq!(keys.repeat(now + Duration::from_secs(1)), None);
    }

    #[test]
    fn aliases_reserved_keys_and_unknown_commands_have_diagnostics() {
        let mut cfg = config();
        cfg.direct.insert("Option+KeyJ".into(), "next".into());
        cfg.direct.remove("Alt+C");
        assert_eq!(
            bindings(&cfg, false).unwrap_err(),
            "Another shortcut already uses Option+KeyJ."
        );
        cfg.service.insert("Escape".into(), "next".into());
        assert!(
            bindings(&cfg, true)
                .unwrap_err()
                .starts_with("Another shortcut already uses ")
        );
        cfg.direct.clear();
        cfg.direct.insert("Alt+J".into(), "resize forever".into());
        assert!(
            bindings(&cfg, false)
                .unwrap_err()
                .contains("resize forever")
        );
        cfg.direct = [("J".into(), "next".into())].into();
        assert!(bindings(&cfg, false).unwrap_err().contains("modifier"));
        for bad in [
            "desk-switch",
            "workspace-switch",
            "desk-next 2",
            "workspace-next 2",
            "desk-next --wrap",
            "workspace-next --wrap",
            "desk-previous --no-wrap 1",
            "workspace-previous --no-wrap 1",
            "desk-next --no-wrap --no-wrap",
            "workspace-next --no-wrap --no-wrap",
            "desk-back --no-wrap",
            "workspace-back --no-wrap",
            "desk-jump 1",
        ] {
            cfg.direct = [("Alt+J".into(), bad.into())].into();
            assert!(bindings(&cfg, false).unwrap_err().contains(bad), "{bad}");
        }
        cfg.direct = [(
            "Alt+J".into(),
            ShortcutValue::Run(crate::tiling::rules::RunCommand { run: " ".into() }),
        )]
        .into();
        assert!(
            bindings(&cfg, false)
                .unwrap_err()
                .contains("needs a command")
        );
        cfg.service = [
            ("D".into(), "workspace-next".into()),
            ("E".into(), "workspace-previous --no-wrap".into()),
            ("F".into(), "desk-next --no-wrap".into()),
        ]
        .into();
        assert!(bindings(&cfg, true).is_ok());
    }

    fn direct(value: serde_json::Value) -> ShortcutConfig {
        serde_json::from_value(serde_json::json!({ "direct": value })).unwrap()
    }

    #[test]
    fn the_layout_hint_names_only_a_key_that_runs_choose_layout() {
        let config = direct(serde_json::json!({"Alt+Shift+T": "choose-layout"}));
        assert_eq!(choose_layout_chord(&config).as_deref(), Some("Alt+Shift+T"));
        assert_eq!(choose_layout_chord(&direct(serde_json::json!({}))), None);
        let alt_t = direct(serde_json::json!({"Alt+T": "choose-layout"}));
        let expected = (!cfg!(target_os = "macos")).then_some("Alt+T");
        assert_eq!(choose_layout_chord(&alt_t).as_deref(), expected);
        let cycled = direct(serde_json::json!({
            "Alt+T": "choose-layout", "Alt+Shift+L": "cycle-layout"
        }));
        assert_eq!(choose_layout_chord(&cycled).as_deref(), Some("Alt+T"));
    }

    fn toggles(keys: &Bindings) -> Vec<String> {
        keys.values()
            .filter(|(_, binding)| *binding == Binding::Window(Action::ToggleNimble))
            .map(|(key, _)| key.to_string())
            .collect()
    }

    #[test]
    fn toggle_nimble_has_a_default_key_on_macos_only() {
        let keys = bindings(&ShortcutConfig::default(), false).unwrap();
        let expected: Vec<String> = DEFAULT_TOGGLE_NIMBLE
            .map(|chord| parse(chord).unwrap().to_string())
            .into_iter()
            .collect();
        assert_eq!(toggles(&keys), expected);
        assert_eq!(cfg!(target_os = "macos"), DEFAULT_TOGGLE_NIMBLE.is_some());
        assert!(toggles(&bindings(&ShortcutConfig::default(), true).unwrap()).is_empty());
    }

    #[test]
    fn a_configured_toggle_key_or_chord_replaces_the_default() {
        let moved = bindings(
            &direct(serde_json::json!({"Alt+N": "toggle-nimble"})),
            false,
        )
        .unwrap();
        assert_eq!(toggles(&moved), vec![parse("Alt+N").unwrap().to_string()]);

        let service: ShortcutConfig =
            serde_json::from_value(serde_json::json!({"service": {"N": "toggle-nimble"}})).unwrap();
        assert!(toggles(&bindings(&service, false).unwrap()).is_empty());

        let taken = bindings(&direct(serde_json::json!({"Alt+Backquote": "next"})), false).unwrap();
        assert!(toggles(&taken).is_empty());
        assert_eq!(
            taken[&parse("Alt+Backquote").unwrap().id()].1,
            Binding::Window(Action::Next)
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn option_t_cycles_once_per_press_and_keeps_unrelated_bindings() {
        let key = parse("Alt+T").unwrap();
        let cycle = Binding::Window(Action::CycleLayout);
        let config =
            direct(serde_json::json!({"Option+T": "toggle-layout", "Alt+Y": "toggle-layout"}));
        let active = bindings(&config, false).unwrap();
        assert_eq!(active[&key.id()].1, cycle);
        assert_eq!(
            active[&parse("Alt+Y").unwrap().id()].1,
            Binding::Window(Action::Layout)
        );
        assert_eq!(
            bindings(&ShortcutConfig::default(), false).unwrap()[&key.id()].1,
            cycle
        );
        assert!(!standing(&config).contains_key(&key.id()));

        let taken = direct(serde_json::json!({"Alt+T": "next"}));
        assert_eq!(
            bindings(&taken, false).unwrap()[&key.id()].1,
            Binding::Window(Action::Next)
        );
        let moved = direct(serde_json::json!({"Alt+Y": "cycle-layout"}));
        assert!(!bindings(&moved, false).unwrap().contains_key(&key.id()));

        let now = Instant::now();
        let mut keys = Shortcuts {
            registered: active,
            ..Shortcuts::default()
        };
        assert_eq!(keys.key(key.id(), true, now), Some(cycle.clone()));
        assert_eq!(keys.key(key.id(), true, now), None);
        assert_eq!(keys.repeat(now + Duration::from_secs(1)), None);
        assert_eq!(keys.key(key.id(), false, now), None);
        assert_eq!(keys.key(key.id(), true, now), Some(cycle));
    }

    #[test]
    fn only_toggle_keys_stay_while_nimble_manages_no_windows() {
        let (tx, _rx) = mpsc::channel();
        let fake = Fake::default();
        let mut keys = Shortcuts::default();
        let now = Instant::now();
        let config = direct(serde_json::json!({
            "Alt+J": "focus left",
            "Alt+N": "toggle-nimble",
            "Alt+Shift+J": "no such command",
        }));
        assert_eq!(keys.sync(&fake, &tx, &config, Scope::Nimble, now), Ok(None));
        assert_eq!(
            *fake.live.borrow(),
            [parse("Alt+N").unwrap().to_string()].into()
        );
        assert_eq!(
            keys.key(parse("Alt+N").unwrap().id(), true, now),
            Some(Binding::Window(Action::ToggleNimble))
        );
        keys.sync(&fake, &tx, &config, Scope::Off, now).unwrap();
        assert!(fake.live.borrow().is_empty());

        keys.sync(&fake, &tx, &ShortcutConfig::default(), Scope::Nimble, now)
            .unwrap();
        assert_eq!(
            fake.live.borrow().len(),
            usize::from(DEFAULT_TOGGLE_NIMBLE.is_some())
        );
    }

    #[test]
    fn sync_caches_desired_bindings_across_steady_passes_and_preserves_retries_and_transitions() {
        let (tx, _rx) = mpsc::channel();
        let fake = Fake::default();
        let taken = parse("Alt+1").unwrap();
        fake.refused.borrow_mut().insert(taken.to_string());
        let mut keys = Shortcuts::default();
        let now = Instant::now();
        let cfg = config();

        assert!(
            keys.sync(&fake, &tx, &cfg, Scope::All, now)
                .unwrap()
                .is_some()
        );
        assert_eq!(keys.rebuilds, 1);

        let grow = parse("Alt+Equal").unwrap().id();
        assert_eq!(
            keys.key(grow, true, now),
            Some(Binding::Window(Action::Grow))
        );
        assert!(keys.repeat_at().is_some());

        for step in 1..=5 {
            assert!(
                keys.sync(
                    &fake,
                    &tx,
                    &cfg,
                    Scope::All,
                    now + Duration::from_secs(step)
                )
                .unwrap()
                .is_some()
            );
        }
        assert_eq!(keys.rebuilds, 1);
        assert!(keys.repeat_at().is_some());

        fake.refused.borrow_mut().clear();
        let retry_time = now + RETRY_REFUSED;
        assert_eq!(
            keys.sync(&fake, &tx, &cfg, Scope::All, retry_time),
            Ok(None)
        );
        assert_eq!(keys.rebuilds, 1);
        assert!(fake.live.borrow().contains(&taken.to_string()));

        keys.service();
        assert_eq!(
            keys.sync(&fake, &tx, &cfg, Scope::All, retry_time),
            Ok(None)
        );
        assert_eq!(keys.rebuilds, 2);
        assert_eq!(
            keys.sync(&fake, &tx, &cfg, Scope::All, retry_time),
            Ok(None)
        );
        assert_eq!(keys.rebuilds, 2);

        let j = parse("J").unwrap().id();
        assert_eq!(
            keys.key(j, true, retry_time),
            Action::parse("join left").map(Binding::Window)
        );
        assert_eq!(
            keys.sync(&fake, &tx, &cfg, Scope::All, retry_time),
            Ok(None)
        );
        assert_eq!(keys.rebuilds, 3);

        assert_eq!(
            keys.sync(&fake, &tx, &cfg, Scope::Nimble, retry_time),
            Ok(None)
        );
        assert_eq!(keys.rebuilds, 4);
        assert_eq!(
            keys.sync(&fake, &tx, &cfg, Scope::Nimble, retry_time),
            Ok(None)
        );
        assert_eq!(keys.rebuilds, 4);

        let mut invalid = cfg.clone();
        invalid.direct.insert("J".into(), "next".into());
        assert!(
            keys.sync(&fake, &tx, &invalid, Scope::All, retry_time)
                .is_err()
        );
        assert_eq!(keys.rebuilds, 5);
        assert!(
            keys.sync(&fake, &tx, &invalid, Scope::All, retry_time)
                .is_err()
        );
        assert_eq!(keys.rebuilds, 5);
    }

    #[test]
    fn pause_runs_from_a_key_and_a_staying_resize_keeps_service_mode_on() {
        let config: ShortcutConfig = serde_json::from_value(serde_json::json!({
            "service": {"P": "pause", "Equal": "resize grow --stay", "R": "resize grow"}
        }))
        .unwrap();
        let mut keys = Shortcuts {
            registered: bindings(&config, true).unwrap(),
            ..Shortcuts::default()
        };
        let id = |chord| parse(chord).unwrap().id();
        let now = Instant::now();
        keys.service();
        assert_eq!(
            keys.key(id("Equal"), true, now),
            Some(Binding::Stay(Action::Grow))
        );
        assert!(keys.in_service());
        keys.key(id("Equal"), false, now);
        assert_eq!(
            keys.key(id("R"), true, now),
            Some(Binding::Window(Action::Grow))
        );
        assert!(!keys.in_service());
        keys.service();
        assert_eq!(keys.key(id("P"), true, now), Some(Binding::Pause));
        assert!(!keys.in_service());
        assert!(command("focus left --stay").is_err());
    }

    #[test]
    fn snap_and_key_list_keys_stand_when_management_is_off() {
        let config = direct(serde_json::json!({
            "Control+Alt+ArrowLeft": "snap left",
            "Alt+Shift+Slash": "show-keys",
            "Alt+H": "focus left"
        }));
        let idle = standing(&config);
        let id = |chord| parse(chord).unwrap().id();
        assert!(idle.contains_key(&id("Control+Alt+ArrowLeft")));
        assert!(idle.contains_key(&id("Alt+Shift+Slash")));
        assert!(!idle.contains_key(&id("Alt+H")));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn option_t_keeps_its_own_layout_command_when_another_key_cycles() {
        let config = direct(serde_json::json!({
            "Alt+T": "toggle-layout", "Alt+Slash": "cycle-layout"
        }));
        let active = bindings(&config, false).unwrap();
        assert_eq!(
            active[&parse("Alt+T").unwrap().id()].1,
            Binding::Window(Action::Layout)
        );
    }

    #[test]
    fn measuring_key_matching_presses_every_direct_key() {
        let config = direct(serde_json::json!({"Alt+H": "focus left", "Alt+L": "focus right"}));
        let expected = bindings(&config, false).unwrap().len();
        let mut press = matching(&config).unwrap();
        assert_eq!(press(), expected);
        assert_eq!(press(), expected);
    }
}
