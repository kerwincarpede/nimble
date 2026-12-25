//! The theme the Leader menu wears: the one the Workspace bar has on the
//! display the menu opens on, even while a full-screen app hides that bar.

use std::collections::BTreeMap;

use serde::Serialize;
use tauri::{AppHandle, Runtime};

use super::{preset::Preset, registry, styles};

/// A display's `[x, y, width, height]`, measured down from the top.
pub(crate) type Bounds = [f64; 4];

/// The display a menu opens on.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Spot {
    /// The display and the main one, in each unit a bar may measure in.
    Display(Vec<(Bounds, Bounds)>),
    /// The compositor opens the menu on the display in use.
    InUse,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MenuTheme {
    skin: String,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    dark: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    light: BTreeMap<String, String>,
    panel_blur: i32,
}

impl MenuTheme {
    fn of(preset: &Preset) -> Option<Self> {
        styles::get(&preset.skin).map(|_| Self {
            skin: preset.skin.clone(),
            dark: preset.dark.clone(),
            light: preset.light.clone(),
            panel_blur: preset.panel_blur,
        })
    }
}

impl Default for MenuTheme {
    fn default() -> Self {
        Self {
            skin: styles::default_style().id.to_owned(),
            dark: BTreeMap::new(),
            light: BTreeMap::new(),
            panel_blur: 0,
        }
    }
}

pub(super) struct Shown {
    pub area: Bounds,
    pub primary: bool,
    pub in_use: bool,
    pub preset: Preset,
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 2.0
}

/// Bars measure a display up from the bottom of the desktop, so its place is
/// compared with the main display's.
fn same_display(bars: &[Shown], bar: &Shown, (bounds, main): &(Bounds, Bounds)) -> bool {
    let top = bars
        .iter()
        .find(|other| other.primary)
        .map_or(main[1] + main[3], |other| {
            main[1] + other.area[1] + other.area[3]
        });
    near(bar.area[0], bounds[0])
        && near(bar.area[2], bounds[2])
        && near(bar.area[3], bounds[3])
        && near(top - bar.area[1] - bar.area[3], bounds[1])
}

pub(super) fn resolve(bars: &[Shown], spot: &Spot) -> MenuTheme {
    let here = match spot {
        Spot::InUse => bars.iter().find(|bar| bar.in_use),
        Spot::Display(units) => units
            .iter()
            .find_map(|unit| bars.iter().find(|bar| same_display(bars, bar, unit))),
    };
    here.or_else(|| bars.iter().find(|bar| bar.primary))
        .and_then(|bar| MenuTheme::of(&bar.preset))
        .unwrap_or_default()
}

pub(crate) fn menu_theme<R: Runtime>(app: &AppHandle<R>, spot: &Spot) -> MenuTheme {
    resolve(&registry::bar_presets(app), spot)
}

#[cfg(test)]
mod tests {
    use super::super::layout::Frame;
    use super::super::screens;
    use super::super::settings::BarSettings;
    use super::super::window::DisplayArea;
    use super::*;

    const LAPTOP: Bounds = [0.0, 0.0, 1512.0, 982.0];
    const ABOVE: Bounds = [-200.0, -1440.0, 2560.0, 1440.0];

    /// A bar's area, measured up from the laptop's bottom edge.
    fn bar(bounds: Bounds, primary: bool, skin: &str) -> Shown {
        Shown {
            area: [
                bounds[0],
                LAPTOP[3] - bounds[1] - bounds[3],
                bounds[2],
                bounds[3],
            ],
            primary,
            in_use: !primary,
            preset: Preset {
                skin: skin.into(),
                ..Preset::default()
            },
        }
    }

    fn on(bounds: Bounds) -> Spot {
        let double = |bounds: Bounds| bounds.map(|side| side * 2.0);
        Spot::Display(vec![(double(bounds), double(LAPTOP)), (bounds, LAPTOP)])
    }

    #[test]
    fn a_menu_wears_the_theme_of_the_bar_on_its_own_display() {
        let bars = [bar(LAPTOP, true, "halo"), bar(ABOVE, false, "ember")];
        assert_eq!(resolve(&bars, &on(LAPTOP)).skin, "halo");
        assert_eq!(resolve(&bars, &on(ABOVE)).skin, "ember");
        assert_eq!(resolve(&bars, &Spot::InUse).skin, "ember");
    }

    #[test]
    fn a_display_without_a_bar_takes_the_main_display_s_theme_then_the_default() {
        let main = [bar(LAPTOP, true, "orchid")];
        assert_eq!(resolve(&main, &on(ABOVE)).skin, "orchid");
        assert_eq!(resolve(&main, &Spot::InUse).skin, "orchid");
        let side = [bar(ABOVE, false, "ember")];
        assert_eq!(resolve(&side, &on(ABOVE)).skin, "ember");
        assert_eq!(resolve(&side, &on(LAPTOP)), MenuTheme::default());
        assert_eq!(resolve(&[], &on(LAPTOP)), MenuTheme::default());
        assert_eq!(MenuTheme::default().skin, styles::default_style().id);
    }

    #[test]
    fn a_palette_s_colours_come_with_the_theme_and_a_look_without_one_is_the_default() {
        let mut lagoon = bar(LAPTOP, true, "monolith");
        lagoon.preset.dark.insert("accent".into(), "#65e3cb".into());
        lagoon.preset.panel_blur = 1200;
        let value = serde_json::to_value(resolve(&[lagoon], &on(LAPTOP))).unwrap();
        assert_eq!(
            value,
            serde_json::json!({ "skin": "monolith", "dark": { "accent": "#65e3cb" }, "panelBlur": 1200 })
        );
        assert_eq!(
            resolve(&[bar(LAPTOP, true, "")], &on(LAPTOP)),
            MenuTheme::default()
        );
    }

    #[test]
    fn a_taskbar_above_or_beside_the_bars_leaves_each_display_its_own_theme() {
        let side: Bounds = [1512.0, 0.0, 1920.0, 1080.0];
        let area = |id: &str, bounds: Bounds, (left, top): (f64, f64)| {
            let full = Frame {
                x: bounds[0],
                y: LAPTOP[3] - bounds[1] - bounds[3],
                width: bounds[2],
                height: bounds[3],
            };
            let clear = Frame {
                x: full.x + left,
                y: full.y,
                width: full.width - left,
                height: full.height - top,
            };
            DisplayArea {
                id: id.into(),
                name: id.into(),
                full,
                bar_area: Some(clear),
                visible: clear,
                notch_height: 0.0,
                notch_left: 0.0,
                notch_right: 0.0,
                primary: id == "main",
                full_screen: false,
                built_in: false,
            }
        };
        let areas = vec![
            area("main", LAPTOP, (0.0, 48.0)),
            area("side", side, (62.0, 0.0)),
        ];
        let saved = BarSettings::default();
        let bars: Vec<_> = screens::plan(areas, LAPTOP[3], &saved, false, |_, _, _| None)
            .into_iter()
            .map(|screen| {
                let skin = if screen.display.primary {
                    "halo"
                } else {
                    "ember"
                };
                Shown {
                    area: screen.display.area,
                    primary: screen.display.primary,
                    in_use: false,
                    preset: Preset {
                        skin: skin.into(),
                        ..Preset::default()
                    },
                }
            })
            .collect();
        assert_eq!(resolve(&bars, &on(LAPTOP)).skin, "halo");
        assert_eq!(resolve(&bars, &on(side)).skin, "ember");
    }
}
