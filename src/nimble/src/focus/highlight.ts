import type { FocusOverrides, FocusStyle, ThemeFocus } from "../bar/api";

export type ThemeAccent = ThemeFocus["accent"];
export type Look = FocusStyle;

export const LOOK_KEYS = ["mark", "color", "blend", "width", "opacity", "roundness", "placement", "motion"] as const;

export interface SavedPreset extends Look {
  name: string;
}

export const SWITCH_KEYS = ["enabled", "signals", "hideInFullScreen", "hideWhileMoving", "ignore"] as const;

export interface HighlightSwitches {
  enabled: boolean;
  signals: boolean;
  hideInFullScreen: boolean;
  hideWhileMoving: boolean;
  ignore: string[];
}

export interface HighlightSettings extends HighlightSwitches {
  presets: SavedPreset[];
}

export interface HighlightRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export type Backend = "macos" | "windows" | "x11" | "gnome" | "compositor" | "wayland" | "none";
export type Compositor = "hyprland" | "sway" | "niri" | "other";

export interface HighlightSupport {
  backend: Backend;
  compositor: Compositor | null;
  composited: boolean;
  autoRadius: number;
}

export const DEFAULT_HIGHLIGHT: HighlightSettings = {
  enabled: false,
  signals: true,
  hideInFullScreen: true,
  hideWhileMoving: false,
  ignore: [],
  presets: [],
};

const PLAIN_LOOK: Look = { mark: "frame", color: "accent", blend: 0, width: 2, opacity: 100, roundness: "auto", placement: "outside", motion: "jump" };

export type PresetId = "frame" | "aura";

export interface Preset {
  id: PresetId;
  name: string;
  hint: string;
}

export const PRESETS: Preset[] = [
  { id: "frame", name: "Frame", hint: "A thin line around the window." },
  { id: "aura", name: "Aura", hint: "A soft glow that spills past the edge." },
];

export const MAX_PRESET_NAME = 32;

export type LookKey = (typeof LOOK_KEYS)[number];

export function lookOf(look: Look): Look {
  return Object.fromEntries(LOOK_KEYS.map((key) => [key, look[key]])) as unknown as Look;
}

export function sameLook(a: Look, b: Look): boolean {
  return LOOK_KEYS.every((key) => a[key] === b[key]);
}

export function effectiveFocus(focus: ThemeFocus): FocusStyle {
  return lookOf({ ...focus.defaults, ...focus.overrides });
}

export function sparseFocus(style: FocusStyle, defaults: FocusStyle): FocusOverrides {
  return Object.fromEntries(LOOK_KEYS.filter((key) => style[key] !== defaults[key]).map((key) => [key, style[key]]));
}

export function presetLook(id: PresetId, defaults: FocusStyle): Look {
  const plain = { ...PLAIN_LOOK, color: defaults.color, opacity: defaults.opacity };
  return id === "aura" ? { ...plain, mark: "aura", width: 4, opacity: 65 } : plain;
}

export type Choice = { kind: "preset"; id: PresetId } | { kind: "saved"; name: string };

export function currentChoice(style: FocusStyle, defaults: FocusStyle, saved: SavedPreset[]): Choice | null {
  const builtIn = PRESETS.find((preset) => sameLook(presetLook(preset.id, defaults), style));
  if (builtIn) return { kind: "preset", id: builtIn.id };
  const own = saved.find((preset) => sameLook(preset, style));
  return own ? { kind: "saved", name: own.name } : null;
}

const COLOR_WORDS: Record<string, string> = { theme: "theme colour", accent: "accent colour", system: "system colour", desk: "Workspace colour" };

export function focusSummary(style: FocusStyle): string {
  return `${style.mark === "aura" ? "Aura" : "Frame"} · ${COLOR_WORDS[style.color] ?? style.color} · ${style.opacity}%`;
}

export function presetNameProblem(name: string): string | null {
  const trimmed = name.trim();
  if (!trimmed) return "Give the look a name.";
  if (trimmed.length > MAX_PRESET_NAME) return `Keep the name to ${MAX_PRESET_NAME} characters.`;
  if (PRESETS.some((preset) => preset.name.toLowerCase() === trimmed.toLowerCase())) return `${trimmed} is a built-in look. Choose another name.`;
  return null;
}

export function savePreset(settings: HighlightSettings, name: string, look: Look): HighlightSettings {
  const trimmed = name.trim();
  if (presetNameProblem(trimmed)) return settings;
  const others = settings.presets.filter((preset) => preset.name.toLowerCase() !== trimmed.toLowerCase());
  return { ...settings, presets: [...others, { name: trimmed, ...lookOf(look) }] };
}

export function deletePreset(settings: HighlightSettings, name: string): HighlightSettings {
  return { ...settings, presets: settings.presets.filter((preset) => preset.name !== name) };
}

const MARKS: Look["mark"][] = ["frame", "aura"];
const PLACEMENTS: Look["placement"][] = ["outside", "inside", "center"];
const MOTIONS: Look["motion"][] = ["jump", "glide"];
const HEX = /^#[0-9a-f]{6}$/i;

function clamp(value: unknown, min: number, max: number, fallback: number): number {
  return typeof value === "number" && Number.isFinite(value) ? Math.min(max, Math.max(min, Math.round(value))) : fallback;
}

function oneOf<T extends string>(value: unknown, options: T[], fallback: T): T {
  return options.includes(value as T) ? (value as T) : fallback;
}

export function validColor(color: string): boolean {
  return color === "theme" || color === "accent" || color === "system" || color === "desk" || HEX.test(color);
}

function record(value: unknown): Record<string, unknown> {
  return value && typeof value === "object" && !Array.isArray(value) ? (value as Record<string, unknown>) : {};
}

function normaliseLook(raw: Record<string, unknown>): Look {
  const d = PLAIN_LOOK;
  return {
    mark: oneOf(raw.mark, MARKS, d.mark),
    color: typeof raw.color === "string" && validColor(raw.color) ? raw.color.toLowerCase() : d.color,
    blend: clamp(raw.blend, 0, 100, d.blend),
    width: clamp(raw.width, 1, 12, d.width),
    opacity: clamp(raw.opacity, 10, 100, d.opacity),
    roundness: typeof raw.roundness === "number" ? clamp(raw.roundness, 0, 24, 0) : raw.roundness === "auto" ? "auto" : d.roundness,
    placement: oneOf(raw.placement, PLACEMENTS, d.placement),
    motion: oneOf(raw.motion, MOTIONS, d.motion),
  };
}

function sortPresets(value: unknown): { listed: SavedPreset[]; unlisted: unknown[] } {
  const listed: SavedPreset[] = [];
  const unlisted: unknown[] = [];
  const seen = new Set<string>();
  for (const item of Array.isArray(value) ? value : []) {
    const raw = record(item);
    const name = typeof raw.name === "string" ? raw.name.trim() : "";
    if (presetNameProblem(name) || seen.has(name.toLowerCase())) {
      unlisted.push(item);
      continue;
    }
    seen.add(name.toLowerCase());
    listed.push({ name, ...normaliseLook(raw) });
  }
  return { listed, unlisted };
}

export function withUnlistedPresets(next: HighlightSettings, stored: unknown) {
  return { ...next, presets: [...next.presets, ...sortPresets(record(stored).presets).unlisted] };
}

const KEPT_LOOK = "Custom look";
const OLD_ROUNDNESS = 16;

function withKeptLook(presets: SavedPreset[], value: unknown): SavedPreset[] {
  const raw = record(value);
  if (!Object.keys(raw).length) return presets;
  const look = normaliseLook(raw.roundness === OLD_ROUNDNESS ? { ...raw, roundness: "auto" } : raw);
  const known = [...PRESETS.map(({ id }) => presetLook(id, PLAIN_LOOK)), ...presets];
  if (known.some((other) => sameLook(other, look)) || presets.some(({ name }) => name.toLowerCase() === KEPT_LOOK.toLowerCase())) return presets;
  return [...presets, { name: KEPT_LOOK, ...look }];
}

export function normalise(value: unknown): HighlightSettings {
  const raw = record(value);
  const d = DEFAULT_HIGHLIGHT;
  return {
    enabled: typeof raw.enabled === "boolean" ? raw.enabled : d.enabled,
    signals: typeof raw.signals === "boolean" ? raw.signals : d.signals,
    hideInFullScreen: typeof raw.hideInFullScreen === "boolean" ? raw.hideInFullScreen : d.hideInFullScreen,
    hideWhileMoving: typeof raw.hideWhileMoving === "boolean" ? raw.hideWhileMoving : d.hideWhileMoving,
    ignore: Array.isArray(raw.ignore) ? raw.ignore.filter((item): item is string => typeof item === "string" && item.trim() !== "").map((item) => item.trim()) : d.ignore,
    presets: withKeptLook(sortPresets(raw.presets).listed, raw.custom),
  };
}

export function markColor(color: string, accent: ThemeAccent, deskColor: string | null = null): string {
  if (color === "theme") return accent.light === accent.dark ? accent.dark : `var(--light-only, ${accent.light}) var(--dark-only, ${accent.dark})`;
  if (color === "system") return "AccentColor";
  if (color === "desk") return deskColor ?? "var(--accent)";
  if (color === "accent") return "var(--accent)";
  return color;
}

export function radius(look: Pick<Look, "roundness">, platform: string, autoRadius?: number): number {
  if (look.roundness !== "auto") return look.roundness;
  if (autoRadius !== undefined) return autoRadius;
  if (platform === "macos") return 10;
  if (platform === "windows") return 8;
  return 6;
}

export function markOffset(look: Pick<Look, "placement" | "width">): number {
  if (look.placement === "outside") return look.width;
  if (look.placement === "center") return look.width / 2;
  return 0;
}

export function parseIgnore(text: string): string[] {
  return [...new Set(text.split(/[\n,]/).map((item) => item.trim()).filter(Boolean))];
}

export function hexOf(color: string, fallback = "#4b62e3"): string {
  return [color, fallback].find((value) => HEX.test(value))?.toLowerCase() ?? "#4b62e3";
}

export function waylandSnippet(compositor: Compositor | null, look: Look, themeAccent: string): string | null {
  const hex = hexOf(look.color === "theme" ? themeAccent : look.color).slice(1);
  const alpha = Math.round((look.opacity / 100) * 255).toString(16).padStart(2, "0");
  const { width } = look;
  const round = look.roundness === "auto" ? 8 : look.roundness;
  switch (compositor) {
    case "hyprland":
      return [
        "# ~/.config/hypr/hyprland.conf",
        "general {",
        `    border_size = ${width}`,
        `    col.active_border = rgba(${hex}${alpha})`,
        "    col.inactive_border = rgba(00000000)",
        "}",
        "decoration {",
        `    rounding = ${round}`,
        "}",
      ].join("\n");
    case "sway":
      return [
        "# ~/.config/sway/config",
        `default_border pixel ${width}`,
        `client.focused #${hex} #${hex} #ffffff #${hex} #${hex}`,
        "client.unfocused #00000000 #00000000 #ffffff #00000000 #00000000",
      ].join("\n");
    case "niri":
      return [
        "// ~/.config/niri/config.kdl",
        "layout {",
        "    focus-ring {",
        `        width ${width}`,
        `        active-color "#${hex}${alpha}"`,
        "    }",
        "}",
      ].join("\n");
    default:
      return null;
  }
}

export const COMPOSITOR_NAMES: Record<Compositor, string> = { hyprland: "Hyprland", sway: "sway", niri: "niri", other: "This compositor" };

export const PREVIEW_SIZE = { width: 446, height: 260 };

export function previewRects(width: number, height: number): { focused: HighlightRect; other: HighlightRect } {
  const sx = width / PREVIEW_SIZE.width;
  const sy = height / PREVIEW_SIZE.height;
  const scale = (rect: HighlightRect): HighlightRect => ({
    x: Math.round(rect.x * sx),
    y: Math.round(rect.y * sy),
    width: Math.round(rect.width * sx),
    height: Math.round(rect.height * sy),
  });
  return { focused: scale({ x: 70, y: 58, width: 270, height: 160 }), other: scale({ x: 236, y: 26, width: 180, height: 130 }) };
}

export function rangeFill(value: number, min: number, max: number): number {
  if (max <= min) return 0;
  return Math.min(100, Math.max(0, ((value - min) / (max - min)) * 100));
}

export function thumbWidth(width: number): number {
  return Math.min(width, 4);
}

export function swapFocus(rects: { focused: HighlightRect; other: HighlightRect }, moved: boolean): { focused: HighlightRect; other: HighlightRect } {
  return moved ? { focused: rects.other, other: rects.focused } : rects;
}

export function placed(rect: HighlightRect): { left: number; top: number; width: number; height: number } {
  return { left: rect.x, top: rect.y, width: rect.width, height: rect.height };
}

export function canDraw(support: HighlightSupport | null): boolean {
  return support?.backend !== "wayland" && support?.backend !== "none";
}
