/**
 * Workspace bar themes: the palettes, per-edge sizes, panel tokens and
 * wallpapers a theme draws over its look. Values come from the theme's
 * prototype in docs/design/workspace-bar-themes (`gemini-monolith`,
 * `opus-ember`) and its Spec section.
 */
export type ThemeId = "monolith" | "ember";
export type Appearance = "light" | "dark";

export interface ThemePalette {
  /** The bar's surface. */
  surface: string;
  /** A segment or inner group on the surface. */
  segment: string;
  ink: string;
  inkMuted: string;
  accent: string;
  onAccent: string;
  ok: string;
  warn: string;
  bad: string;
  /** The panel's surface. */
  panel: string;
}

export interface ThemeEdge { thickness: number; margin: number; radius: number }

export interface ThemeWallpaper { id: string; name: string; appearance: Appearance; description: string }

export interface Theme {
  id: ThemeId;
  name: string;
  font: string;
  palettes: Record<Appearance, ThemePalette>;
  edges: { horizontal: ThemeEdge; vertical: ThemeEdge };
  panel: { radius: number; blur: number };
  wallpapers: ThemeWallpaper[];
}

export const THEMES: Record<ThemeId, Theme> = {
  monolith: {
    id: "monolith",
    name: "Monolith",
    font: '"Geist Variable", system-ui, sans-serif',
    palettes: {
      dark: {
        surface: "rgb(20 22 27 / 90%)", segment: "#000", ink: "#ecedef", inkMuted: "rgb(236 237 239 / 52%)",
        accent: "#ecedef", onAccent: "#0b0c10", ok: "#5cd6a0", warn: "#f0b470", bad: "#ec7a80", panel: "rgb(20 22 27 / 90%)",
      },
      light: {
        surface: "rgb(255 255 255 / 92%)", segment: "#000", ink: "#0e1014", inkMuted: "rgb(14 16 20 / 55%)",
        accent: "#0e1014", onAccent: "#fff", ok: "#15804f", warn: "#9c5412", bad: "#b8283e", panel: "rgb(255 255 255 / 95%)",
      },
    },
    edges: { horizontal: { thickness: 30, margin: 4, radius: 9 }, vertical: { thickness: 48, margin: 8, radius: 10 } },
    panel: { radius: 10, blur: 28 },
    wallpapers: [
      { id: "monolith-obsidian", name: "Obsidian Monolith", appearance: "dark", description: "Raking silver-grey light planes over deep slate obsidian." },
      { id: "monolith-limestone", name: "Limestone Gallery", appearance: "light", description: "Sculpted limestone planes with cast gallery shadows." },
    ],
  },
  ember: {
    id: "ember",
    name: "Ember",
    font: '"JetBrains Mono", "Geist Mono Variable", ui-monospace, monospace',
    palettes: {
      dark: {
        surface: "#15100d", segment: "#34271f", ink: "#f3e9da", inkMuted: "rgb(243 233 218 / 48%)",
        accent: "#f4a259", onAccent: "#15100d", ok: "#8ab17d", warn: "#f4a259", bad: "#e76f51", panel: "#1d1612",
      },
      light: {
        surface: "#f3e9da", segment: "#e6d3ba", ink: "#2a1d14", inkMuted: "rgb(42 29 20 / 52%)",
        accent: "#a8590f", onAccent: "#f8f0e4", ok: "#4f7a43", warn: "#a8590f", bad: "#c4512f", panel: "#f8f0e4",
      },
    },
    edges: { horizontal: { thickness: 28, margin: 0, radius: 0 }, vertical: { thickness: 44, margin: 0, radius: 0 } },
    panel: { radius: 6, blur: 0 },
    wallpapers: [
      { id: "ember-dusk", name: "Dusk", appearance: "dark", description: "Dunes at dusk on the same slant as the segments." },
      { id: "ember-noon", name: "Noon", appearance: "light", description: "Sunlit dunes in sandstone and cream." },
    ],
  },
};

export function themeOf(skin: unknown): Theme | null {
  return typeof skin === "string" && Object.prototype.hasOwnProperty.call(THEMES, skin) ? THEMES[skin as ThemeId] : null;
}

const KEYS: [keyof ThemePalette, string][] = [
  ["surface", "surface"], ["segment", "segment"], ["ink", "ink"], ["inkMuted", "ink-muted"], ["accent", "accent"],
  ["onAccent", "on-accent"], ["ok", "ok"], ["warn", "warn"], ["bad", "bad"], ["panel", "panel"],
];

export type ThemeTokens = Readonly<Record<`--${string}`, string>>;

const cache = new Map<ThemeId, ThemeTokens>();

/**
 * The CSS custom properties for a theme: both palettes, so the bar's own
 * stylesheet switches between them when the system appearance changes, and
 * the theme's font and panel tokens. Worked out once per theme and kept, so
 * a Workspace switch or focus move does no token work.
 */
export function themeTokens(id: ThemeId): ThemeTokens {
  const cached = cache.get(id);
  if (cached) return cached;
  const theme = THEMES[id];
  const tokens: Record<`--${string}`, string> = {
    "--theme-font": theme.font,
    "--theme-panel-r": `${theme.panel.radius}px`,
    "--theme-panel-blur": `${theme.panel.blur}px`,
  };
  for (const appearance of ["dark", "light"] as const) {
    for (const [key, name] of KEYS) tokens[`--theme-${appearance}-${name}`] = theme.palettes[appearance][key];
  }
  const frozen = Object.freeze(tokens);
  cache.set(id, frozen);
  return frozen;
}
