import { reducedMotion } from "../app/motion";
import { THEMES, themeOf, themeTokensWith, type Theme, type ThemeOverrides, type ThemeTokens } from "../bar/themes/themes";

export type MenuPlace =
  | "topLeft"
  | "top"
  | "topRight"
  | "left"
  | "center"
  | "right"
  | "bottomLeft"
  | "bottom"
  | "bottomRight"
  | "pointer";

export type MenuScreen = "pointer" | "main";

export type MenuMotion = "lively" | "calm" | "off";

export interface MenuSettings {
  place: MenuPlace;
  screen: MenuScreen;
  seeThrough: number;
  roundness: number;
  motion: MenuMotion;
  toggleApps?: boolean;
}

export const MAX_SEE_THROUGH = 80;
export const MAX_ROUNDNESS = 28;

/** See-through and Roundness at these values follow the bar theme. */
export const DEFAULT_MENU_SETTINGS: MenuSettings = { place: "center", screen: "pointer", seeThrough: 30, roundness: 16, motion: "lively", toggleApps: true };

export const SPOTS: { place: MenuPlace; label: string }[] = [
  { place: "topLeft", label: "Top left" },
  { place: "top", label: "Top" },
  { place: "topRight", label: "Top right" },
  { place: "left", label: "Left" },
  { place: "center", label: "Centre" },
  { place: "right", label: "Right" },
  { place: "bottomLeft", label: "Bottom left" },
  { place: "bottom", label: "Bottom" },
  { place: "bottomRight", label: "Bottom right" },
];

export function effectiveMotion(motion: MenuMotion): MenuMotion {
  return motion === "lively" && reducedMotion() ? "calm" : motion;
}

/** What the backend says about the display a menu opens on. */
export interface MenuLook {
  /** The theme of that display's Workspace bar. */
  theme?: ({ skin?: string } & ThemeOverrides) | null;
  /** Where the panel sits in the window, once the desktop has had its say. */
  place?: MenuPlace;
  /** The pointer as fractions of the window, for a menu that opens at it. */
  anchor?: [number, number] | null;
}

export interface MenuDress {
  theme: Theme;
  tokens: ThemeTokens;
  /** The surface's opacity: 1 is solid. */
  alpha: number;
  roundness: number;
}

/** A theme's own opacity is the alpha of its dark panel, in both appearances. */
function themeAlpha(theme: Theme): number {
  const percent = /\/\s*([\d.]+)%/.exec(theme.palettes.dark.panel)?.[1];
  return percent ? Number(percent) / 100 : 1;
}

export function menuDress(look: MenuLook | null, settings: MenuSettings): MenuDress {
  const theme = themeOf(look?.theme?.skin) ?? THEMES.monolith;
  const { dark, light, panelBlur } = look?.theme ?? {};
  return {
    theme,
    tokens: themeTokensWith(theme.id, { dark, light, panelBlur }),
    alpha: settings.seeThrough === DEFAULT_MENU_SETTINGS.seeThrough ? themeAlpha(theme) : (100 - settings.seeThrough) / 100,
    roundness: settings.roundness === DEFAULT_MENU_SETTINGS.roundness ? theme.panel.radius : settings.roundness,
  };
}
