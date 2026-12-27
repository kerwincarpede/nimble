use std::borrow::Cow;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Auto, MAX_ROUNDNESS, MAX_WIDTH, MIN_OPACITY, Mark, Motion, Placement, Roundness};

pub const THEME_COLOUR: &str = "theme";
pub const ACCENT_COLOUR: &str = "accent";

pub const LOOK_KEYS: [&str; 8] = [
    "mark",
    "color",
    "blend",
    "width",
    "opacity",
    "roundness",
    "placement",
    "motion",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusStyle {
    pub mark: Mark,
    pub color: Cow<'static, str>,
    pub blend: u8,
    pub width: u8,
    pub opacity: u8,
    pub roundness: Roundness,
    pub placement: Placement,
    pub motion: Motion,
}

impl FocusStyle {
    pub const fn frame(color: &'static str, opacity: u8) -> Self {
        Self {
            mark: Mark::Frame,
            color: Cow::Borrowed(color),
            blend: 0,
            width: 2,
            opacity,
            roundness: Roundness::Auto(Auto::Auto),
            placement: Placement::Outside,
            motion: Motion::Jump,
        }
    }

    pub const fn themed(opacity: u8) -> Self {
        Self::frame(THEME_COLOUR, opacity)
    }

    pub const fn plain() -> Self {
        Self::frame(ACCENT_COLOUR, 100)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct FocusOverrides {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mark: Option<Mark>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(range(max = 100))]
    pub blend: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1, max = 12))]
    pub width: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 10, max = 100))]
    pub opacity: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roundness: Option<Roundness>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placement: Option<Placement>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motion: Option<Motion>,
}

impl<'de> Deserialize<'de> for FocusOverrides {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(Self::read(&Value::deserialize(deserializer)?))
    }
}

fn named<T: DeserializeOwned>(value: &Value) -> Option<T> {
    serde_json::from_value(value.clone()).ok()
}

fn whole(value: &Value, least: u8, most: u8) -> Option<u8> {
    let number = value.as_f64()?.round();
    let within = number.clamp(f64::from(least), f64::from(most));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let within = within as u8;
    Some(within)
}

fn colour(value: &Value) -> Option<String> {
    let text = value.as_str()?.trim().to_ascii_lowercase();
    (matches!(
        text.as_str(),
        THEME_COLOUR | ACCENT_COLOUR | "system" | "desk"
    ) || crate::manager::desk_config::is_hex_color(&text))
    .then_some(text)
}

fn roundness(value: &Value) -> Option<Roundness> {
    named::<Auto>(value)
        .map(Roundness::Auto)
        .or_else(|| whole(value, 0, MAX_ROUNDNESS).map(Roundness::Pixels))
}

impl FocusOverrides {
    pub fn read(value: &Value) -> Self {
        Self {
            mark: value.get("mark").and_then(named),
            color: value.get("color").and_then(colour),
            blend: value.get("blend").and_then(|v| whole(v, 0, 100)),
            width: value.get("width").and_then(|v| whole(v, 1, MAX_WIDTH)),
            opacity: value
                .get("opacity")
                .and_then(|v| whole(v, MIN_OPACITY, 100)),
            roundness: value.get("roundness").and_then(roundness),
            placement: value.get("placement").and_then(named),
            motion: value.get("motion").and_then(named),
        }
    }

    pub fn checked(value: &Value) -> Result<Self, String> {
        let read = Self::read(value);
        let kept = serde_json::to_value(&read).map_err(|error| error.to_string())?;
        let lost = LOOK_KEYS.into_iter().any(|key| {
            value.get(key).is_some_and(|asked| !asked.is_null()) && kept.get(key).is_none()
        });
        if lost || !value.is_object() {
            return Err("Nimble can’t use that window focus style.".into());
        }
        Ok(read)
    }

    pub fn all_of(style: &FocusStyle) -> Self {
        Self {
            mark: Some(style.mark),
            color: Some(style.color.clone().into_owned()),
            blend: Some(style.blend),
            width: Some(style.width),
            opacity: Some(style.opacity),
            roundness: Some(style.roundness),
            placement: Some(style.placement),
            motion: Some(style.motion),
        }
    }

    pub fn beyond(self, defaults: &FocusStyle) -> Self {
        Self {
            mark: self.mark.filter(|own| *own != defaults.mark),
            color: self.color.filter(|own| *own != defaults.color),
            blend: self.blend.filter(|own| *own != defaults.blend),
            width: self.width.filter(|own| *own != defaults.width),
            opacity: self.opacity.filter(|own| *own != defaults.opacity),
            roundness: self.roundness.filter(|own| *own != defaults.roundness),
            placement: self.placement.filter(|own| *own != defaults.placement),
            motion: self.motion.filter(|own| *own != defaults.motion),
        }
    }

    pub fn or(self, other: Self) -> Self {
        Self {
            mark: self.mark.or(other.mark),
            color: self.color.or(other.color),
            blend: self.blend.or(other.blend),
            width: self.width.or(other.width),
            opacity: self.opacity.or(other.opacity),
            roundness: self.roundness.or(other.roundness),
            placement: self.placement.or(other.placement),
            motion: self.motion.or(other.motion),
        }
    }

    pub fn over(&self, defaults: &FocusStyle) -> FocusStyle {
        FocusStyle {
            mark: self.mark.unwrap_or(defaults.mark),
            color: self
                .color
                .clone()
                .map_or_else(|| defaults.color.clone(), Cow::Owned),
            blend: self.blend.unwrap_or(defaults.blend),
            width: self.width.unwrap_or(defaults.width),
            opacity: self.opacity.unwrap_or(defaults.opacity),
            roundness: self.roundness.unwrap_or(defaults.roundness),
            placement: self.placement.unwrap_or(defaults.placement),
            motion: self.motion.unwrap_or(defaults.motion),
        }
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_hand_edited_style_keeps_what_nimble_can_read_and_falls_back_for_the_rest() {
        let saved = FocusOverrides::read(&json!({
            "mark": "neon",
            "color": " #AABBCC ",
            "width": 40,
            "opacity": 3,
            "blend": "half",
            "roundness": 90,
            "placement": "inside",
            "motion": 4
        }));
        let defaults = FocusStyle::themed(90);
        let style = saved.over(&defaults);
        assert_eq!(style.mark, Mark::Frame);
        assert_eq!(style.color, "#aabbcc");
        assert_eq!((style.width, style.opacity, style.blend), (12, 10, 0));
        assert_eq!(style.roundness, Roundness::Pixels(24));
        assert_eq!(style.placement, Placement::Inside);
        assert_eq!(style.motion, Motion::Jump);
        assert!(FocusOverrides::read(&json!("loud")).is_empty());
        for removed in ["corners", "tag", "none"] {
            let old = FocusOverrides::read(&json!({ "mark": removed, "motion": "flash" }));
            assert_eq!(
                (old.mark, old.motion),
                (Some(Mark::Frame), Some(Motion::Jump))
            );
        }
    }

    #[test]
    fn the_page_s_changes_are_checked_clamped_and_kept_only_where_they_differ() {
        let defaults = FocusStyle::themed(55);
        let change = json!({ "opacity": 55, "width": 20, "color": "theme", "roundness": 16, "motion": "jump" });
        let saved = FocusOverrides::checked(&change).unwrap().beyond(&defaults);
        assert_eq!(
            serde_json::to_value(&saved).unwrap(),
            json!({ "width": 12, "roundness": 16 })
        );
        let automatic = FocusOverrides::checked(&json!({ "roundness": "auto" })).unwrap();
        assert!(automatic.beyond(&defaults).is_empty());
        for wrong in [
            json!({ "color": "red" }),
            json!({ "mark": "neon" }),
            json!({ "opacity": "half" }),
            json!([]),
        ] {
            assert!(FocusOverrides::checked(&wrong).is_err(), "{wrong}");
        }
    }
}
