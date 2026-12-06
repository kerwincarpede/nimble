use super::{model, shortcut};
use serde::Deserialize;
use std::collections::BTreeSet;
use tauri_plugin_global_shortcut::{Code, Modifiers, Shortcut};

pub const ID: &str = "nimble:workspace-shortcuts";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
pub enum Modifier {
    #[default]
    Alt,
    Control,
    Super,
}

impl Modifier {
    fn name(self) -> &'static str {
        match self {
            Self::Alt => "Alt",
            Self::Control => "Control",
            Self::Super => "Super",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct WorkspaceLayer {
    pub enabled: bool,
    pub modifier: Modifier,
    pub items: Vec<model::MenuItem>,
}

impl Default for WorkspaceLayer {
    fn default() -> Self {
        Self {
            enabled: true,
            modifier: Modifier::Alt,
            items: Vec::new(),
        }
    }
}

impl WorkspaceLayer {
    pub fn owns(&self, key: Shortcut) -> bool {
        let primary = match self.modifier {
            Modifier::Alt => Modifiers::ALT,
            Modifier::Control => Modifiers::CONTROL,
            Modifier::Super => Modifiers::SUPER,
        };
        key.mods == primary || key.mods == primary | Modifiers::SHIFT
    }

    pub fn shortcut(&self, key: &str) -> Result<Shortcut, String> {
        shortcut::parse(&format!(
            "{}+{}",
            self.modifier.name(),
            model::shortcut_key(key)
        ))
    }

    pub fn validate(&self) -> Result<(), String> {
        model::validate(&self.items)?;
        let mut used = BTreeSet::new();
        for item in &self.items {
            let key = self.shortcut(item.key())?;
            if !used.insert(key.id()) {
                return Err(format!("Two Workspace shortcuts use {key}."));
            }
            if key.mods == Modifiers::SUPER
                && matches!(
                    key.key,
                    Code::Tab | Code::Space | Code::KeyQ | Code::KeyH | Code::KeyM | Code::KeyW
                )
                || key.mods == Modifiers::CONTROL && key.key == Code::Space
            {
                return Err(format!(
                    "macOS keeps {key}. Pick another Workspace shortcut."
                ));
            }
        }
        Ok(())
    }

    pub(super) fn leader(self) -> model::Leader {
        model::Leader {
            id: ID.into(),
            name: "Workspace shortcuts".into(),
            description: None,
            trigger: model::Trigger::default(),
            help_mode: model::HelpMode::Always,
            help_delay_ms: 0,
            items: self.items,
        }
    }
}
