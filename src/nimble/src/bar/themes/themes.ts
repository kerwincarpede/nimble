/**
 * Workspace bar themes: the palettes, per-edge sizes, panel tokens and
 * wallpapers a theme draws over its look.
 */
export type Appearance = "light" | "dark";

export interface ThemePalette {
  /** The bar's surface. */
  surface: string;
  /** A segment or inner group on the surface. */
  segment: string;
  /** A segment that stands out a shade, such as Ember's clock. */
  segmentHigh: string;
  ink: string;
  inkMuted: string;
  accent: string;
  accent2?: string;
  accent3?: string;
  onAccent: string;
  ok: string;
  warn: string;
  bad: string;
  /** The panel's surface. */
  panel: string;
  /** Hairlines and dividers in a panel. */
  line: string;
  /** The empty part of a meter or gauge. */
  track: string;
  /** A card or button resting on the panel. */
  fill: string;
  /** History chart line and area. */
  chart: string;
  /** A meter's fill when nothing is wrong. */
  meter: string;
  /** The AI usage even-pace tick. */
  pace: string;
}

export interface ThemeWallpaper { id: string; name: string; appearance: Appearance; description: string }

interface ThemeDefinition {
  name: string;
  font: string;
  palettes: Record<Appearance, ThemePalette>;
  /** The panels' corner radius and blur. The bar's thickness, margin and
   * radius on each edge come from the backend's bar shape, so they have one
   * source. */
  panel: { radius: number; blur: number };
  sample: { body: "groups" | "segments" | "island" | "pill" | "wedge" | "islands" | "names" | "route" | "discs"; markerRadius: number };
  bar: {
    body: "capsules" | "surface" | "islands";
    notch: "sleeve" | "split" | "gate";
    /** `floats` keeps every notice a card of its own beside the bar, never joined to its edge. */
    notice?: { corner: number; flare: number; floats?: boolean };
    /** At the camera the bar is two pieces, each as wide as its content. */
    ears?: boolean;
    chartHead: boolean;
    usage: "banner" | "hero";
    segments?: boolean;
    /** What a Workspace shows along a horizontal bar: its number by default. */
    slots?: "names" | "glyphs" | "stations";
    /** Draws each reading's icon inside a ring of its value. */
    rings?: boolean;
    /** Opens the CPU, Memory and Battery panels with the same ring, larger. */
    heroRing?: boolean;
  };
  wallpapers: ThemeWallpaper[];
  /** "hover" draws each reading as an icon whose shape shows its state, the
   * value in its label and panel; "text" shows the value in the bar. */
  capsuleValues: "text" | "hover";
  /** The gradient round the bar turns once on a Workspace switch. */
  turnsRim?: boolean;
}

const DEFINITIONS = {
  monolith: {
    name: "Monolith",
    font: '"Geist Variable", system-ui, sans-serif',
    palettes: {
      dark: {
        surface: "rgb(20 22 27 / 90%)", segment: "#000", segmentHigh: "#000", ink: "#ecedef", inkMuted: "rgb(236 237 239 / 66%)",
        accent: "#ecedef", onAccent: "#0b0c10", ok: "#5cd6a0", warn: "#f0b470", bad: "#ec7a80", panel: "rgb(20 22 27 / 90%)",
        line: "rgb(255 255 255 / 14%)", track: "rgb(255 255 255 / 12%)", fill: "rgb(255 255 255 / 8%)",
        chart: "#ecedef", meter: "#ecedef", pace: "#ecedef",
      },
      light: {
        surface: "rgb(255 255 255 / 92%)", segment: "#000", segmentHigh: "#000", ink: "#0e1014", inkMuted: "rgb(14 16 20 / 68%)",
        accent: "#0e1014", onAccent: "#fff", ok: "#15804f", warn: "#9c5412", bad: "#b8283e", panel: "rgb(255 255 255 / 95%)",
        line: "rgb(17 19 24 / 14%)", track: "rgb(17 19 24 / 10%)", fill: "rgb(17 19 24 / 6%)",
        chart: "#111318", meter: "#111318", pace: "#111318",
      },
    },
    panel: { radius: 10, blur: 28 },
    sample: { body: "groups", markerRadius: 6 },
    bar: { body: "capsules", notch: "sleeve", chartHead: true, usage: "banner" },
    wallpapers: [
      { id: "monolith-obsidian", name: "Obsidian Monolith", appearance: "dark", description: "Raking silver-grey light planes over deep slate obsidian." },
      { id: "monolith-limestone", name: "Limestone Gallery", appearance: "light", description: "Sculpted limestone planes with cast gallery shadows." },
    ],
    capsuleValues: "text",
  },
  ember: {
    name: "Ember",
    // JetBrains Mono is not bundled, so Ember uses the bundled Geist Mono (D1).
    font: '"Geist Mono Variable", ui-monospace, monospace',
    palettes: {
      dark: {
        surface: "#15100d", segment: "#34271f", segmentHigh: "#413128", ink: "#f3e6d8", inkMuted: "rgb(243 230 216 / 66%)",
        accent: "#f4a259", onAccent: "#15100d", ok: "#8ab17d", warn: "#f4a259", bad: "#e76f51", panel: "#1d1612",
        line: "rgb(244 162 89 / 12%)", track: "rgb(244 162 89 / 10%)", fill: "rgb(244 162 89 / 7%)",
        chart: "#f4a259", meter: "#f4a259", pace: "#ffe1bf",
      },
      light: {
        surface: "#f3e9da", segment: "#e6d3ba", segmentHigh: "#dcc5a7", ink: "#2a1d14", inkMuted: "rgb(42 29 20 / 66%)",
        accent: "#e48f3a", onAccent: "#1e140e", ok: "#4f7a43", warn: "#a8590f", bad: "#c4512f", panel: "#f8f0e4",
        line: "rgb(199 116 31 / 16%)", track: "rgb(199 116 31 / 13%)", fill: "rgb(199 116 31 / 7%)",
        chart: "#c4692a", meter: "#d9822b", pace: "#2b1e16",
      },
    },
    panel: { radius: 6, blur: 0 },
    sample: { body: "segments", markerRadius: 3 },
    bar: { body: "surface", notch: "split", notice: { corner: 6, flare: 0 }, chartHead: false, usage: "hero" },
    wallpapers: [
      { id: "ember-dusk", name: "Dusk", appearance: "dark", description: "Dunes at dusk on the same slant as the segments." },
      { id: "ember-noon", name: "Noon", appearance: "light", description: "Sunlit dunes in sandstone and cream." },
    ],
    capsuleValues: "text",
  },
  halo: {
    name: "Halo",
    font: '"Geist Variable", system-ui, sans-serif',
    palettes: {
      dark: {
        surface: "rgb(13 15 23 / 78%)", segment: "rgb(255 255 255 / 6%)", segmentHigh: "rgb(255 255 255 / 9%)", ink: "#eef1f8", inkMuted: "rgb(238 241 248 / 68%)",
        accent: "#33ccff", accent2: "#00ff99", onAccent: "#03141c", ok: "#eef1f8", warn: "#ffc266", bad: "#ff6b81", panel: "rgb(13 15 23 / 94%)",
        line: "rgb(255 255 255 / 10%)", track: "rgb(238 241 248 / 18%)", fill: "rgb(255 255 255 / 6%)",
        chart: "#33ccff", meter: "#33ccff", pace: "#eef1f8",
      },
      light: {
        surface: "rgb(250 251 254 / 80%)", segment: "rgb(18 21 30 / 5%)", segmentHigh: "rgb(18 21 30 / 7%)", ink: "#12151e", inkMuted: "rgb(18 21 30 / 68%)",
        accent: "#087aad", accent2: "#007c53", onAccent: "#ffffff", ok: "#12151e", warn: "#955500", bad: "#d0304f", panel: "rgb(250 251 254 / 96%)",
        line: "rgb(18 21 30 / 10%)", track: "rgb(18 21 30 / 16%)", fill: "rgb(18 21 30 / 5%)",
        chart: "#087aad", meter: "#087aad", pace: "#12151e",
      },
    },
    panel: { radius: 11, blur: 20 },
    sample: { body: "island", markerRadius: 9 },
    bar: { body: "surface", notch: "split", chartHead: false, usage: "banner" },
    wallpapers: [
      { id: "halo-rimlight", name: "Rimlight", appearance: "dark", description: "Two palette glows on a near-black base, crossed by a 135° light streak." },
      { id: "halo-frost", name: "Frost", appearance: "light", description: "The same glows and streak on a cool paper base." },
    ],
    capsuleValues: "hover",
    turnsRim: true,
  },
  capsule: {
    name: "Dynamic Capsule",
    font: '"Geist Variable", system-ui, sans-serif',
    palettes: {
      dark: {
        surface: "rgb(14 17 28 / 92%)", segment: "rgb(255 255 255 / 7%)", segmentHigh: "rgb(130 151 255 / 18%)", ink: "#f4f6ff", inkMuted: "#a3adcc",
        accent: "#8297ff", accent2: "#7ee0ff", onAccent: "#070914", ok: "#5fe0a6", warn: "#f2b866", bad: "#ff6b81", panel: "rgb(14 17 28 / 95%)",
        line: "rgb(130 151 255 / 16%)", track: "rgb(255 255 255 / 11%)", fill: "rgb(255 255 255 / 5.5%)",
        chart: "#8297ff", meter: "#8297ff", pace: "#dfe5ff",
      },
      light: {
        surface: "rgb(250 251 255 / 92%)", segment: "rgb(34 48 96 / 7%)", segmentHigh: "rgb(72 95 223 / 14%)", ink: "#121628", inkMuted: "#4c5675",
        accent: "#485fdf", accent2: "#0b7ea3", onAccent: "#ffffff", ok: "#176959", warn: "#8a5d00", bad: "#c2185b", panel: "rgb(250 251 255 / 97%)",
        line: "rgb(72 95 223 / 16%)", track: "rgb(34 48 96 / 11%)", fill: "rgb(34 48 96 / 5%)",
        chart: "#485fdf", meter: "#485fdf", pace: "#121628",
      },
    },
    panel: { radius: 18, blur: 36 },
    sample: { body: "pill", markerRadius: 11 },
    bar: { body: "surface", notch: "split", ears: true, chartHead: true, usage: "banner" },
    wallpapers: [
      { id: "capsule-velvet-eclipse", name: "Velvet Eclipse", appearance: "dark", description: "An off-centre eclipse with a periwinkle rim on obsidian violet, crossed by orbital hairlines." },
      { id: "capsule-porcelain-halo", name: "Porcelain Halo", appearance: "light", description: "A frosted ivory disc in a periwinkle halo on cool pearl, with the same orbits." },
    ],
    capsuleValues: "text",
  },
  overdrive: {
    name: "Overdrive",
    font: '"Geist Mono Variable", ui-monospace, monospace',
    palettes: {
      dark: {
        surface: "#1d1919", segment: "#2a2422", segmentHigh: "#39302b", ink: "#fff1da", inkMuted: "#c9b9a3",
        accent: "#ffb242", onAccent: "#201509", ok: "#4fd6b4", warn: "#ffec9d", bad: "#ff5a52", panel: "#1d1919",
        line: "#473c35", track: "#40362f", fill: "#2a2422",
        chart: "#ffb242", meter: "#ffb242", pace: "#fff1da",
      },
      light: {
        surface: "#fbf3e6", segment: "#f3e6d1", segmentHigh: "#ead8bd", ink: "#2a1c12", inkMuted: "#65503d",
        accent: "#bd6000", onAccent: "#140900", ok: "#0b7462", warn: "#775700", bad: "#870037", panel: "#fbf3e6",
        line: "#d9c19b", track: "#e0ccab", fill: "#f3e6d1",
        chart: "#bd6000", meter: "#bd6000", pace: "#2a1c12",
      },
    },
    panel: { radius: 0, blur: 0 },
    sample: { body: "wedge", markerRadius: 0 },
    bar: { body: "surface", notch: "gate", notice: { corner: 0, flare: 0 }, chartHead: true, usage: "hero", segments: true },
    wallpapers: [
      { id: "overdrive-overpass", name: "Overpass", appearance: "dark", description: "Long-exposure light trails under a dark flyover, on the wedge's slant." },
      { id: "overdrive-flats", name: "Salt flats", appearance: "light", description: "Tyre tracks running to the horizon over pale sand." },
    ],
    capsuleValues: "text",
  },
  orchid: {
    name: "Orchid",
    font: '"Orchid Figures", "Geist Variable", system-ui, sans-serif',
    palettes: {
      dark: {
        surface: "rgb(31 26 46 / 90%)", segment: "rgb(201 167 249 / 14%)", segmentHigh: "rgb(201 167 249 / 24%)", ink: "#ede6f8", inkMuted: "#b0a3c9",
        accent: "#c9a7f9", accent2: "#f7a8cb", accent3: "#fdba8c", onAccent: "#1a1426", ok: "#8fe6b4", warn: "#f0b21b", bad: "#ff6f6b", panel: "#211b32",
        line: "rgb(237 230 248 / 11%)", track: "rgb(237 230 248 / 13%)", fill: "rgb(201 167 249 / 9%)",
        chart: "#c9a7f9", meter: "#c9a7f9", pace: "#ede6f8",
      },
      light: {
        surface: "rgb(251 246 253 / 94%)", segment: "rgb(124 79 224 / 10%)", segmentHigh: "rgb(124 79 224 / 18%)", ink: "#3a2d52", inkMuted: "#685a82",
        accent: "#7c4fe0", accent2: "#ca3a87", accent3: "#b85618", onAccent: "#ffffff", ok: "#146d71", warn: "#8a5a00", bad: "#86112a", panel: "#fdfaff",
        line: "rgb(58 45 82 / 12%)", track: "rgb(58 45 82 / 12%)", fill: "rgb(124 79 224 / 7%)",
        chart: "#7c4fe0", meter: "#7c4fe0", pace: "#3a2d52",
      },
    },
    panel: { radius: 18, blur: 0 },
    sample: { body: "islands", markerRadius: 13 },
    bar: { body: "islands", notch: "split", notice: { corner: 17, flare: 0 }, chartHead: false, usage: "hero" },
    wallpapers: [
      { id: "orchid-moonrise", name: "Moonrise", appearance: "dark", description: "A peach moon low over violet hills, clear of every island." },
      { id: "orchid-petal", name: "Petal", appearance: "light", description: "Overlapping petals in lilac, rose and peach on warm paper." },
    ],
    capsuleValues: "text",
  },
  folio: {
    name: "Folio",
    font: '"Geist Variable", system-ui, sans-serif',
    palettes: {
      dark: {
        surface: "#262522", segment: "rgb(245 243 238 / 8%)", segmentHigh: "rgb(245 243 238 / 18%)", ink: "#f5f3ee", inkMuted: "#a8a7a2",
        accent: "#f5f3ee", accent2: "#cfc9bd", onAccent: "#262522", ok: "#9eefa3", warn: "#f9a410", bad: "#ff708f", panel: "#262522",
        line: "rgb(245 243 238 / 14%)", track: "rgb(245 243 238 / 14%)", fill: "rgb(245 243 238 / 6%)",
        chart: "#f5f3ee", meter: "#f5f3ee", pace: "#f5f3ee",
      },
      light: {
        surface: "#f5f3ee", segment: "rgb(38 37 34 / 8%)", segmentHigh: "rgb(38 37 34 / 18%)", ink: "#262522", inkMuted: "#62605d",
        accent: "#262522", accent2: "#5a5752", onAccent: "#ffffff", ok: "#236682", warn: "#895506", bad: "#8f0235", panel: "#f5f3ee",
        line: "rgb(38 37 34 / 14%)", track: "rgb(38 37 34 / 14%)", fill: "rgb(38 37 34 / 6%)",
        chart: "#262522", meter: "#262522", pace: "#262522",
      },
    },
    panel: { radius: 0, blur: 0 },
    sample: { body: "names", markerRadius: 0 },
    bar: { body: "surface", notch: "split", notice: { corner: 0, flare: 0 }, chartHead: true, usage: "hero", slots: "names" },
    wallpapers: [
      { id: "folio-carbon", name: "Carbon", appearance: "dark", description: "Amber light settles between charcoal ridges." },
      { id: "folio-ochre", name: "Ochre", appearance: "light", description: "A white sun rises over folds of parchment." },
    ],
    capsuleValues: "text",
  },
  transit: {
    name: "Transit",
    font: '"Geist Variable", system-ui, sans-serif',
    palettes: {
      dark: {
        surface: "#0b2127", segment: "rgb(235 255 252 / 8%)", segmentHigh: "rgb(207 255 118 / 11%)", ink: "#ebfffc", inkMuted: "#91a6a7",
        accent: "#cfff76", accent2: "#60eee3", onAccent: "#0b2127", ok: "#3fc2a2", warn: "#fdb02a", bad: "#fa735b", panel: "#0b2127",
        line: "rgb(235 255 252 / 14%)", track: "rgb(235 255 252 / 14%)", fill: "rgb(235 255 252 / 6%)",
        chart: "#cfff76", meter: "#cfff76", pace: "#ebfffc",
      },
      light: {
        surface: "#ecfff6", segment: "rgb(11 41 45 / 8%)", segmentHigh: "rgb(51 104 9 / 11%)", ink: "#0b292d", inkMuted: "#526c6c",
        accent: "#336809", accent2: "#006c6a", onAccent: "#ffffff", ok: "#1f5790", warn: "#8f5906", bad: "#8f0235", panel: "#ecfff6",
        line: "rgb(11 41 45 / 14%)", track: "rgb(11 41 45 / 14%)", fill: "rgb(11 41 45 / 6%)",
        chart: "#336809", meter: "#336809", pace: "#0b292d",
      },
    },
    panel: { radius: 18, blur: 0 },
    sample: { body: "route", markerRadius: 18 },
    bar: { body: "surface", notch: "split", notice: { corner: 0, flare: 0 }, chartHead: true, usage: "banner", slots: "stations", rings: true },
    wallpapers: [
      { id: "transit-night-line", name: "Night line", appearance: "dark", description: "Two bright lines cross a harbour after dark." },
      { id: "transit-first-train", name: "First train", appearance: "light", description: "The skyline cuts into a chartreuse morning." },
    ],
    capsuleValues: "text",
  },
  tide: {
    name: "Tide",
    font: '"Geist Variable", system-ui, sans-serif',
    palettes: {
      dark: {
        surface: "rgb(8 18 31 / 94%)", segment: "rgb(230 243 251 / 8%)", segmentHigh: "rgb(45 212 191 / 18%)", ink: "#e6f3fb", inkMuted: "#8d99a3",
        accent: "#2dd4bf", accent2: "#60a5fa", accent3: "#a78bfa", onAccent: "#08121f", ok: "#9eefa3", warn: "#f9a410", bad: "#ff708f", panel: "rgb(8 18 31 / 94%)",
        line: "rgb(230 243 251 / 14%)", track: "rgb(230 243 251 / 14%)", fill: "rgb(230 243 251 / 6%)",
        chart: "#2dd4bf", meter: "#2dd4bf", pace: "#e6f3fb",
      },
      light: {
        surface: "rgb(255 255 255 / 96%)", segment: "rgb(12 33 54 / 8%)", segmentHigh: "rgb(11 118 106 / 18%)", ink: "#0c2136", inkMuted: "#5a6876",
        accent: "#0b766a", accent2: "#2766c8", accent3: "#7c5ad9", onAccent: "#ffffff", ok: "#004b1e", warn: "#925512", bad: "#b8196f", panel: "rgb(255 255 255 / 96%)",
        line: "rgb(12 33 54 / 14%)", track: "rgb(12 33 54 / 14%)", fill: "rgb(12 33 54 / 6%)",
        chart: "#0b766a", meter: "#0b766a", pace: "#0c2136",
      },
    },
    panel: { radius: 16, blur: 0 },
    sample: { body: "discs", markerRadius: 13 },
    bar: { body: "surface", notch: "split", notice: { corner: 14, flare: 0, floats: true }, ears: true, chartHead: true, usage: "hero", slots: "glyphs", rings: true, heroRing: true },
    wallpapers: [
      { id: "tide-abyss", name: "Abyss", appearance: "dark", description: "Light through deep water, teal to violet like the rim." },
      { id: "tide-shallows", name: "Shallows", appearance: "light", description: "Light on clear water over pale sand." },
    ],
    capsuleValues: "text",
  },
} satisfies Record<string, ThemeDefinition>;

export type ThemeId = keyof typeof DEFINITIONS;
export interface Theme extends ThemeDefinition { id: ThemeId }

export const THEMES = Object.fromEntries(Object.entries(DEFINITIONS).map(([id, definition]) => [id, { id, ...definition }])) as Record<ThemeId, Theme>;

export function themeOf(skin: unknown): Theme | null {
  return typeof skin === "string" && Object.prototype.hasOwnProperty.call(THEMES, skin) ? THEMES[skin as ThemeId] : null;
}

export const PALETTE_KEYS: [keyof ThemePalette, string][] = [
  ["surface", "surface"], ["segment", "segment"], ["segmentHigh", "segment-high"], ["ink", "ink"], ["inkMuted", "ink-muted"], ["accent", "accent"],
  ["accent2", "accent-2"], ["accent3", "accent-3"], ["onAccent", "on-accent"], ["ok", "ok"], ["warn", "warn"], ["bad", "bad"], ["panel", "panel"],
  ["line", "line"], ["track", "track"], ["fill", "fill"], ["chart", "chart"], ["meter", "meter"], ["pace", "pace"],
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
    const palette = theme.palettes[appearance];
    for (const [key, name] of PALETTE_KEYS) {
      if (key !== "accent3" || palette.accent3) tokens[`--theme-${appearance}-${name}`] = palette[key] ?? palette.accent;
    }
  }
  const frozen = Object.freeze(tokens);
  cache.set(id, frozen);
  return frozen;
}

/** A theme file's own colours and panel blur over its theme's. */
export interface ThemeOverrides {
  dark?: Partial<Record<string, unknown>>;
  light?: Partial<Record<string, unknown>>;
  panelBlur?: unknown;
}

// A colour a theme file may give: hex, or an rgb(), hsl() or oklch() call.
const COLOUR = /^(#[0-9a-f]{3,8}|(rgb|rgba|hsl|hsla|oklch|oklab)\([0-9a-z.,%/ +-]*\))$/i;

const ANGLES: Record<string, number> = { "": 1, deg: 1, grad: 0.9, rad: 180 / Math.PI, turn: 360 };

function measure(text: string, whole: number) {
  if (text === "none") return 0;
  return text.endsWith("%") ? (Number(text.slice(0, -1)) / 100) * whole : Number(text);
}

function degrees(text: string) {
  if (text === "none") return 0;
  const [, value, unit] = /^(.*?)(deg|grad|rad|turn|)$/.exec(text)!;
  return Number(value) * ANGLES[unit];
}

function linearLight(channel: number) {
  const value = Math.min(1, Math.max(0, channel));
  return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
}

function hslChannels(hue: number, saturation: number, lightness: number) {
  const reach = saturation * Math.min(lightness, 1 - lightness);
  return [0, 8, 4].map((offset) => {
    const step = (((offset + hue / 30) % 12) + 12) % 12;
    return lightness - reach * Math.max(-1, Math.min(step - 3, 9 - step, 1));
  });
}

function oklabLight(lightness: number, a: number, b: number) {
  const long = (lightness + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const medium = (lightness - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const short = (lightness - 0.0894841775 * a - 1.291485548 * b) ** 3;
  return [
    4.0767416621 * long - 3.3077115913 * medium + 0.2309699292 * short,
    -1.2684380046 * long + 2.6097574011 * medium - 0.3413193965 * short,
    -0.0041960863 * long - 0.7034186147 * medium + 1.707614701 * short,
  ].map((channel) => Math.min(1, Math.max(0, channel)));
}

function lightOf(colour: string): number[] | null {
  const text = colour.toLowerCase();
  if (text.startsWith("#")) {
    const digits = text.slice(1);
    if (![3, 4, 6, 8].includes(digits.length)) return null;
    const pairs = digits.length < 6 ? [...digits].map((digit) => digit + digit) : digits.match(/../g)!;
    return pairs.slice(0, 3).map((pair) => linearLight(Number.parseInt(pair, 16) / 255));
  }
  const [name, inner] = text.slice(0, -1).split("(");
  const parts = inner.split("/")[0].split(/[\s,]+/).filter(Boolean);
  if (parts.length < 3 || parts.length > 4) return null;
  const [first, second, third] = parts;
  if (name.startsWith("rgb")) return [first, second, third].map((part) => linearLight(measure(part, 255) / 255));
  if (name.startsWith("hsl")) {
    const [saturation, lightness] = [second, third].map((part) => Math.min(1, Math.max(0, measure(part, 100) / 100)));
    return hslChannels(degrees(first), saturation, lightness).map(linearLight);
  }
  if (name === "oklab") return oklabLight(measure(first, 1), measure(second, 0.4), measure(third, 0.4));
  const chroma = measure(second, 0.4);
  const angle = (degrees(third) * Math.PI) / 180;
  return oklabLight(measure(first, 1), chroma * Math.cos(angle), chroma * Math.sin(angle));
}

function accentInk(accent: string) {
  const light = lightOf(accent);
  if (!light || light.some(Number.isNaN)) return null;
  const [red, green, blue] = light;
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue > 0.179 ? "#000" : "#fff";
}

const EMPTY_TOKENS: ThemeTokens = Object.freeze({});
const overrideCache = new Map<string, ThemeTokens>();
const overridden = new Map<string, ThemeTokens>();

export function themeTokenOverrides(id: ThemeId, overrides: ThemeOverrides): ThemeTokens {
  const blur = typeof overrides.panelBlur === "number" && overrides.panelBlur > 0 ? overrides.panelBlur / 100 : null;
  if (!overrides.dark && !overrides.light && blur === null) return EMPTY_TOKENS;
  const changes: [string, string][] = [];
  for (const appearance of ["dark", "light"] as const) {
    const given = overrides[appearance];
    if (!given || typeof given !== "object") continue;
    for (const [key, name] of PALETTE_KEYS) {
      const follows = key === "chart" || key === "meter" || (key === "accent2" && !THEMES[id].palettes[appearance].accent2);
      const value = given[key] ?? (follows ? given.accent : undefined);
      if (typeof value === "string" && COLOUR.test(value.trim())) changes.push([`--theme-${appearance}-${name}`, value.trim()]);
    }
  }
  if (blur !== null) changes.push(["--theme-panel-blur", `${blur}px`]);
  if (changes.length === 0) return EMPTY_TOKENS;
  const key = `${id}|${JSON.stringify(changes)}`;
  const cached = overrideCache.get(key);
  if (cached) return cached;
  const values = Object.fromEntries(changes);
  for (const appearance of ["dark", "light"]) {
    const accent = values[`--theme-${appearance}-accent`];
    const ink = accent ? accentInk(accent) : null;
    if (ink) values[`--theme-${appearance}-on-accent`] ??= ink;
  }
  const tokens = Object.freeze(values) as ThemeTokens;
  overrideCache.set(key, tokens);
  return tokens;
}

export function themeTokensWith(id: ThemeId, overrides: ThemeOverrides): ThemeTokens {
  const delta = themeTokenOverrides(id, overrides);
  if (delta === EMPTY_TOKENS) return themeTokens(id);
  const key = `${id}|${JSON.stringify(delta)}`;
  const cached = overridden.get(key);
  if (cached) return cached;
  const tokens = Object.freeze({ ...themeTokens(id), ...delta }) as ThemeTokens;
  overridden.set(key, tokens);
  return tokens;
}
