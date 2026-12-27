import type {
  BarDisplay, BarDisplayStatus, BarPosition, BarPreview, BarSettingsRequest, BarSettingsStatus, BarShape, BarSide, CapsuleId, CapsuleZone,
  DisplayKind, FocusOverrides, FocusStyle, LayoutNoticeSettings, NotchChoice, PresetProblem, PresetSummary, ThemeFocus, WhatShows, WidgetLists,
} from "../bar/api";
import { storedPreset, DEFAULT_PRESET, type StoredPreset } from "../bar/preset";
import { paletteOf, paletteOptions } from "../bar/themes/paletteChoices";
import { themeOf } from "../bar/themes/themes";
import { PERCENTAGE_WIDGETS, WIDGETS } from "../bar/widgets";
import type { WorkspaceSnapshot } from "../live-workspaces/api";

export const CAPSULES: CapsuleId[] = WIDGETS.map((widget) => widget.id);

const SHADOW_BELOW = 24;
const GAP = 8;
const DRAWN_NOTCH = { width: 185, height: 32 };

interface FakeStyle {
  summary: PresetSummary;
  zone: (id: CapsuleId) => CapsuleZone;
  look: Partial<StoredPreset>;
  focus: FocusStyle;
  across: Pick<BarShape, "length" | "thickness" | "margin" | "radius" | "finish">;
  down: Pick<BarShape, "length" | "thickness" | "margin" | "radius" | "finish">;
}

const ZONES: CapsuleZone[] = ["start", "centre", "end"];
const FRAME: FocusStyle = { mark: "frame", color: "theme", blend: 0, width: 2, opacity: 100, roundness: "auto", placement: "outside", motion: "jump" };

const shipped = (summary: Omit<PresetSummary, "source" | "placeable" | "fixedPosition">): PresetSummary =>
  ({ ...summary, source: "shipped", fixedPosition: false, placeable: Object.fromEntries(summary.positions.map((position) => [position, { ok: true }])) });

const HOME_ZONE = (id: CapsuleId): CapsuleZone => id === "frontApp" || id === "ai" ? "start" : id === "workspaces" ? "centre" : "end";
const THEME_CAPSULES: CapsuleId[] = ["frontApp", "workspaces", "cpu", "memory", "battery", "volume", "clock"];

const ORCHID_ZONE = (id: CapsuleId): CapsuleZone => id === "clock" ? "centre" : id === "workspaces" ? "start" : HOME_ZONE(id);
const ORCHID_CAPSULES: CapsuleId[] = ["workspaces", "frontApp", "clock", "cpu", "memory", "battery", "volume"];

const STYLES: Record<string, FakeStyle> = {
  monolith: {
    summary: shipped({
      id: "monolith", name: "Monolith", blurb: "Obsidian and smoked glass",
      positions: ["top", "bottom", "left", "right", "outer"], defaultPosition: "top", defaultCapsules: THEME_CAPSULES, zones: ZONES,
    }),
    zone: HOME_ZONE,
    look: { skin: "monolith", theme: "glass", tint: 90, dividers: false },
    focus: { ...FRAME, opacity: 90 },
    across: { length: "floating", thickness: 30, margin: 4, radius: 9, finish: "plain" },
    down: { length: "floating", thickness: 48, margin: 8, radius: 10, finish: "plain" },
  },
  ember: {
    summary: shipped({
      id: "ember", name: "Ember", blurb: "Warm slanted segments",
      positions: ["top", "bottom", "left", "right", "outer"], defaultPosition: "top", defaultCapsules: THEME_CAPSULES, zones: ZONES,
    }),
    zone: HOME_ZONE,
    look: { skin: "ember", theme: "black", tint: 100, dividers: false },
    focus: { ...FRAME, opacity: 55 },
    across: { length: "full", thickness: 28, margin: 1, radius: 0, finish: "segments" },
    down: { length: "full", thickness: 44, margin: 1, radius: 0, finish: "segments" },
  },
  halo: {
    summary: shipped({
      id: "halo", name: "Halo", blurb: "A centred island of icons",
      positions: ["top", "bottom", "left", "right", "outer"], defaultPosition: "top", defaultCapsules: THEME_CAPSULES, zones: ZONES,
    }),
    zone: HOME_ZONE,
    focus: { ...FRAME, opacity: 60 },
    look: { skin: "halo", theme: "glass", tint: 78, cur: "pill", curFill: "accent", effects: "morph", dividers: false },
    across: { length: "fit", thickness: 34, margin: 8, radius: 17, finish: "plain" },
    down: { length: "fit", thickness: 44, margin: 8, radius: 14, finish: "plain" },
  },
  capsule: {
    summary: shipped({
      id: "capsule", name: "Dynamic Capsule", blurb: "One crystal pill in the middle",
      positions: ["top", "bottom", "left", "right", "outer"], defaultPosition: "top", defaultCapsules: THEME_CAPSULES, zones: ZONES,
    }),
    zone: HOME_ZONE,
    focus: { ...FRAME, opacity: 80 },
    look: { skin: "capsule", theme: "glass", tint: 92, cur: "pill", curFill: "accent", effects: "morph", dividers: false },
    across: { length: "fit", thickness: 34, margin: 8, radius: 17, finish: "plain" },
    down: { length: "fit", thickness: 46, margin: 8, radius: 23, finish: "plain" },
  },
  overdrive: {
    summary: shipped({
      id: "overdrive", name: "Overdrive", blurb: "Slanted wedge and meters",
      positions: ["top", "bottom", "left", "right", "outer"], defaultPosition: "top", defaultCapsules: THEME_CAPSULES, zones: ZONES,
    }),
    zone: (id) => id === "workspaces" || id === "ai" ? "start" : id === "frontApp" ? "centre" : "end",
    focus: { ...FRAME, opacity: 70 },
    look: { skin: "overdrive", theme: "black", tint: 100, cur: "pill", curFill: "accent", effects: "snap", dividers: false },
    across: { length: "full", thickness: 30, margin: 1, radius: 0, finish: "plain" },
    down: { length: "full", thickness: 46, margin: 1, radius: 0, finish: "plain" },
  },
  orchid: {
    summary: shipped({
      id: "orchid", name: "Orchid", blurb: "Plump pastel islands",
      positions: ["top", "bottom", "left", "right", "outer"], defaultPosition: "top", defaultCapsules: ORCHID_CAPSULES, zones: ZONES,
    }),
    zone: ORCHID_ZONE,
    focus: { ...FRAME, opacity: 60 },
    look: { skin: "orchid", theme: "glass", tint: 90, cur: "pill", curFill: "accent", effects: "spread", dividers: false },
    across: { length: "islands", thickness: 34, margin: 10, radius: 17, finish: "plain" },
    down: { length: "islands", thickness: 46, margin: 10, radius: 18, finish: "plain" },
  },
  folio: {
    summary: shipped({
      id: "folio", name: "Folio", blurb: "An ink tab on warm paper",
      positions: ["top", "bottom", "left", "right", "outer"], defaultPosition: "top", defaultCapsules: THEME_CAPSULES, zones: ZONES,
    }),
    zone: HOME_ZONE,
    focus: { ...FRAME, opacity: 85 },
    look: { skin: "folio", theme: "black", tint: 100, cur: "pill", curFill: "accent", effects: "quiet", dividers: false },
    across: { length: "full", thickness: 28, margin: 1, radius: 0, finish: "plain" },
    down: { length: "full", thickness: 40, margin: 1, radius: 0, finish: "plain" },
  },
  transit: {
    summary: shipped({
      id: "transit", name: "Transit", blurb: "A metro line of stations",
      positions: ["top", "bottom", "left", "right", "outer"], defaultPosition: "top", defaultCapsules: THEME_CAPSULES, zones: ZONES,
    }),
    zone: HOME_ZONE,
    focus: { ...FRAME, opacity: 70 },
    look: { skin: "transit", theme: "black", tint: 100, cur: "pill", curFill: "accent", effects: "slide", dividers: false },
    across: { length: "full", thickness: 40, margin: 1, radius: 0, finish: "plain" },
    down: { length: "full", thickness: 48, margin: 1, radius: 0, finish: "plain" },
  },
  tide: {
    summary: shipped({
      id: "tide", name: "Tide", blurb: "Deep water with a bright rim",
      positions: ["top", "bottom", "left", "right", "outer"], defaultPosition: "top", defaultCapsules: THEME_CAPSULES, zones: ZONES,
    }),
    zone: HOME_ZONE,
    focus: { ...FRAME, opacity: 65 },
    look: { skin: "tide", theme: "glass", tint: 90, cur: "pill", curFill: "accent", effects: "rise", dividers: false },
    across: { length: "floating", thickness: 36, margin: 8, radius: 18, finish: "plain" },
    down: { length: "floating", thickness: 48, margin: 8, radius: 24, finish: "plain" },
  },
};

export interface FakeDisplay {
  id: string;
  name: string;
  size: [number, number];
  origin: [number, number];
  camera?: { width: number; height: number };
  main?: boolean;
  builtIn?: boolean;
  kind: DisplayKind;
  position?: BarPosition;
  notch?: Exclude<NotchChoice, "automatic">;
  widgets?: FakeWidget[];
}

export interface FakeWidget {
  id: CapsuleId;
  enabled: boolean;
  zone?: CapsuleZone;
}

export type FakeWhatShows = WhatShows & { zones: CapsuleZone[] };

export interface FakePresetFile {
  id: string;
  name: string;
  position: BarPosition;
}

export interface FakeTheme {
  id: string;
  name: string;
  zones?: CapsuleZone[];
}

export interface FakeBarSettings {
  enabled: boolean;
  menuBarAutoHide: boolean;
  menuBarHiddenByNimble?: boolean;
  topOnly: boolean;
  theme: string;
  palettes: Record<string, string>;
  focus: Record<string, FocusOverrides>;
  layoutNotice: LayoutNoticeSettings;
  /** The old single setting: the starting choice for every number widget. */
  showPercentages?: boolean;
  widgetPercentages?: Partial<Record<CapsuleId, boolean>>;
  displays: FakeDisplay[];
  kept: string[];
  more?: FakeTheme[];
  files?: FakePresetFile[];
  problems?: PresetProblem[];
  capsules?: CapsuleId[];
  aiConfigured?: boolean;
  cannotShow?: boolean;
  widgetDisplays?: Partial<Record<CapsuleId, string>>;
}

const TOP_ONLY = "This desktop shows the Workspace bar only at the top.";

function fileStyle(file: FakePresetFile): FakeStyle {
  const floating = { length: "floating", thickness: 32, margin: 8, radius: 12, finish: "plain" } as const;
  return {
    summary: {
      id: file.id, name: file.name, blurb: "", source: "file", positions: [file.position], defaultPosition: file.position,
      defaultCapsules: THEME_CAPSULES, placeable: { [file.position]: { ok: true } }, fixedPosition: true, zones: ZONES,
    },
    zone: HOME_ZONE,
    look: { tint: 90, size: 1200 },
    focus: { ...FRAME, color: "accent" },
    across: floating,
    down: floating,
  };
}

function themeStyle({ id, name, zones = ZONES }: FakeTheme): FakeStyle {
  return {
    ...STYLES.monolith,
    summary: shipped({
      id, name, blurb: `${name} look`, positions: ["top", "bottom"], defaultPosition: "top", defaultCapsules: THEME_CAPSULES, zones,
    }),
    zone: (wanted) => nearest(HOME_ZONE(wanted), zones),
  };
}

function nearest(zone: CapsuleZone, zones: CapsuleZone[]): CapsuleZone {
  if (zones.includes(zone)) return zone;
  const at = ZONES.indexOf(zone);
  return [...zones].sort((a, b) => Math.abs(ZONES.indexOf(a) - at) - Math.abs(ZONES.indexOf(b) - at))[0];
}

function stylesOf(setup: FakeBarSettings): FakeStyle[] {
  return [...Object.values(STYLES), ...(setup.more ?? []).map(themeStyle), ...(setup.files ?? []).map(fileStyle)];
}

function styleOf(setup: FakeBarSettings, id: string): FakeStyle {
  return stylesOf(setup).find(({ summary }) => summary.id === id) ?? STYLES.monolith;
}

const OWNER_CAPSULES: CapsuleId[] = ["cpu", "workspaces", "frontApp", "memory", "ai", "battery", "volume", "clock"];

export const MACBOOK: FakeDisplay = {
  id: "37D8832A", name: "Built-in Retina Display", size: [1512, 982], origin: [0, 0],
  camera: { width: 185, height: 38 }, main: true, builtIn: true, kind: "notched",
  widgets: OWNER_CAPSULES.map((id) => ({ id, enabled: true })),
};

export const HISENSE: FakeDisplay = {
  id: "151B5C3E", name: "HISENSE", size: [3840, 2160], origin: [1512, -600], kind: "external",
};

export const STUDIO: FakeDisplay = {
  id: "6D2A0F11", name: "Studio Display", size: [2560, 1440], origin: [-2560, -200], kind: "external",
  position: "outer",
};

export function ownerSetup(): FakeBarSettings {
  return {
    enabled: true, menuBarAutoHide: true, topOnly: false,
    layoutNotice: { enabled: true, style: "drop", stayMs: 1500 },
    theme: "monolith", palettes: {}, focus: {}, displays: [MACBOOK, HISENSE], kept: [], aiConfigured: true,
  };
}

export function threeDisplaySetup(): FakeBarSettings {
  return { ...ownerSetup(), displays: [STUDIO, MACBOOK, HISENSE] };
}

export function topOnlySetup(): FakeBarSettings {
  const laptop: FakeDisplay = { id: "eDP-1", name: "Built-in display", size: [1920, 1200], origin: [0, 0], main: true, builtIn: true, kind: "builtin" };
  const monitor: FakeDisplay = { ...HISENSE, id: "HDMI-1", position: "left" };
  return { ...ownerSetup(), menuBarAutoHide: false, topOnly: true, displays: [laptop, monitor] };
}

function offers(style: FakeStyle, position: BarPosition): boolean {
  return style.summary.positions.includes(position);
}

function positionOf(style: FakeStyle, display: FakeDisplay): BarPosition {
  return display.position && offers(style, display.position) ? display.position : style.summary.defaultPosition;
}

function sideOf(setup: FakeBarSettings, display: FakeDisplay, position: BarPosition): BarSide {
  if (setup.topOnly) return "top";
  if (position !== "outer") return position;
  const centre = (entry: FakeDisplay) => entry.origin[0] + entry.size[0] / 2;
  const others = setup.displays.filter((entry) => entry.id !== display.id);
  if (!others.length) return "left";
  const rest = others.reduce((sum, entry) => sum + centre(entry), 0) / others.length;
  return centre(display) <= rest ? "left" : "right";
}

function withAi(list: FakeWidget[], aiConfigured: boolean): FakeWidget[] {
  return aiConfigured && !list.some(({ id }) => id === "ai") ? [...list, { id: "ai", enabled: true }] : list;
}

function cameraOf(display: FakeDisplay, side: BarSide): { width: number; height: number } | undefined {
  if (side !== "top" || display.notch === "none") return undefined;
  return display.camera ?? (display.notch === "notch" ? DRAWN_NOTCH : undefined);
}

function aroundNotch(style: FakeStyle, atCamera: boolean): CapsuleId[] {
  return atCamera && style.summary.zones.length > 1 && style.summary.id !== "overdrive" ? ["workspaces"] : [];
}

function whatShows(display: FakeDisplay | undefined, style: FakeStyle, atCamera: boolean, capsules: CapsuleId[] = CAPSULES, aiConfigured = false): FakeWhatShows[] {
  const own: FakeWidget[] = display?.widgets ?? style.summary.defaultCapsules.map((id) => ({ id, enabled: true }));
  const listed = withAi(own, aiConfigured).filter(({ id }) => capsules.includes(id));
  const rest: FakeWidget[] = capsules.filter((id) => !listed.some((entry) => entry.id === id))
    .map((id) => ({ id, enabled: style.summary.defaultCapsules.includes(id) }));
  const { zones } = style.summary;
  const around = aroundNotch(style, atCamera);
  const rows = [...listed, ...rest].map(({ id, enabled, zone }): FakeWhatShows => {
    if (around.includes(id)) return { id, enabled, zone: "centre", zones: ["centre"], ...(zone && { saved: zone }) };
    const aside = atCamera && style.summary.id === "orchid" && id === "clock";
    const preferred = zone ?? (aside ? "end" : style.zone(id));
    const resolved = zones.includes(preferred) ? preferred : zones.includes(style.zone(id)) ? style.zone(id) : zones[zones.length - 1];
    return { id, enabled, zone: resolved, zones, ...(zone && { saved: zone }) };
  });
  return zones.flatMap((zone) => rows.filter((row) => row.zone === zone));
}

function paletteColours(style: FakeStyle, setup: FakeBarSettings): Partial<StoredPreset> {
  const theme = themeOf(style.look.skin);
  return (theme && paletteOf(theme, setup.palettes[theme.id]).colours) as Partial<StoredPreset> ?? {};
}

function percentagesOf(setup: FakeBarSettings): Partial<Record<CapsuleId, boolean>> {
  return Object.fromEntries(PERCENTAGE_WIDGETS.map((id) => [id, setup.widgetPercentages?.[id] ?? setup.showPercentages ?? true]));
}

function hiddenPercentages(setup: FakeBarSettings): Partial<BarDisplay> {
  const hidden = PERCENTAGE_WIDGETS.filter((id) => !percentagesOf(setup)[id]);
  return hidden.length ? { hiddenPercentages: hidden } : {};
}

function barDisplay(setup: FakeBarSettings, display: FakeDisplay, style: FakeStyle, shows: FakeWhatShows[], camera: { width: number; height: number } | undefined, extra: Partial<BarDisplay>): BarDisplay {
  const drawn = !display.camera && !!camera;
  return {
    id: display.id, notchWidth: camera?.width ?? 0, notchHeight: camera?.height ?? 0, notchOffset: 0, layout: "capsules",
    narrow: display.size[0] < 1500, widgets: shows.map(({ id, enabled }) => ({ id, enabled })),
    preset: { ...storedPreset(DEFAULT_PRESET), ...style.look, ...paletteColours(style, setup) }, barPreset: style.summary.id,
    ...(drawn ? { drawnNotch: true } : {}), ...hiddenPercentages(setup), ...extra,
  };
}

function shape(side: BarSide, size: FakeStyle["across"], shows: WhatShows[], camera?: { height: number }): BarShape {
  const zone = (name: CapsuleZone) => shows.filter((entry) => entry.enabled && entry.zone === name).map(({ id }) => id);
  const full = size.length === "full";
  return {
    side, ...size, align: "centre",
    thickness: full && camera ? Math.max(size.thickness, camera.height) : size.thickness,
    margin: full ? 0 : size.margin,
    radius: full ? 0 : size.radius,
    finish: full ? size.finish : "plain",
    start: zone("start"),
    centre: zone("centre"),
    end: zone("end"),
  };
}

export function barsFor(setup: FakeBarSettings, display: FakeDisplay, presetId: string, position: BarPosition): BarPreview[] {
  const style = styleOf(setup, presetId);
  const side = sideOf(setup, display, offers(style, position) ? position : style.summary.defaultPosition);
  const camera = cameraOf(display, side);
  const shows = whatShows(display, style, !!camera, setup.capsules, setup.aiConfigured);
  const [width, height] = display.size;
  const make = (frame: BarPreview["frame"], extra: Partial<BarDisplay>): BarPreview => ({ frame, display: barDisplay(setup, display, style, shows, camera, extra) });
  if (side === "left" || side === "right") {
    const { thickness, margin, length } = style.down;
    const inset = length === "full" ? 0 : margin;
    const x = side === "left" ? inset : width - inset - thickness;
    return [make([x, inset, thickness, height - 2 * inset], { layout: side === "left" ? "rail-left" : "rail-right", shape: shape(side, style.down, shows) })];
  }
  const { thickness, margin, length } = style.across;
  const full = length === "full";
  if (side === "bottom") {
    const row = full ? thickness : margin + thickness + GAP;
    return [make([0, height - row - SHADOW_BELOW, width, row + SHADOW_BELOW], { layout: "bottom", shape: shape("bottom", style.across, shows) })];
  }
  if (full) {
    const row = Math.max(thickness, camera?.height ?? 0);
    return [make([0, 0, width, row], { layout: "full", shape: shape("top", style.across, shows, camera) })];
  }
  const row = Math.max(margin + thickness + GAP, camera?.height ?? 0);
  return [make([0, 0, width, row + SHADOW_BELOW], { layout: "capsules", shape: shape("top", style.across, shows, camera) })];
}

export type FakeDisplayStatus = BarDisplayStatus & { zones: CapsuleZone[]; whatShows: FakeWhatShows[] };

function displayStatus(setup: FakeBarSettings, display: FakeDisplay): FakeDisplayStatus {
  const style = styleOf(setup, setup.theme);
  const position = positionOf(style, display);
  const side = sideOf(setup, display, position);
  const atNotch = !!cameraOf(display, side);
  const kept = (rows: FakeWhatShows[]) => rows.map((row): FakeWhatShows => {
    const value = setup.widgetDisplays?.[row.id];
    if (!value) return row;
    const own = setup.displays.find((other) => other.id === value || other.name === value);
    const shows = own ?? setup.displays.find((other) => other.main) ?? setup.displays[0];
    return { ...row, enabled: shows?.id === display.id, onlyOn: { value, name: own?.name ?? value, ...(own && { id: own.id }) } };
  });
  const shows = kept(whatShows(display, style, atNotch, setup.capsules, setup.aiConfigured));
  const placed = (rows: FakeWhatShows[]) => rows.filter((entry) => entry.enabled).map(({ id, zone }) => `${id}:${zone}`).join();
  const defaults = whatShows(undefined, style, atNotch, setup.capsules, setup.aiConfigured);
  return {
    id: display.id, name: display.name, notched: !!display.camera, main: !!display.main, builtIn: !!display.builtIn,
    size: display.size, kind: display.kind,
    using: { position, side },
    zones: style.summary.zones,
    whatShows: shows,
    whatShowsDiffers: !!display.widgets && placed(shows) !== placed(defaults),
    fallback: setup.topOnly && position !== "top" ? `This desktop shows the Workspace bar only at the top, so this display uses ${style.summary.name} at the top.` : undefined,
    bars: barsFor(setup, display, style.summary.id, position),
    previews: Object.fromEntries(stylesOf(setup).map((entry) => [entry.summary.id, barsFor(setup, display, entry.summary.id, positionOf(entry, display))])),
    notch: display.notch ?? "automatic",
    atNotch,
    aroundNotch: aroundNotch(style, atNotch),
  };
}

function focusOf(setup: FakeBarSettings, style: FakeStyle): ThemeFocus {
  const theme = themeOf(style.look.skin);
  const accent = (appearance: "dark" | "light") => theme
    ? paletteOf(theme, setup.palettes[theme.id]).colours?.[appearance].accent ?? theme.palettes[appearance].accent : appearance === "dark" ? "#8297ff" : "#4b62e3";
  return { defaults: style.focus, overrides: setup.focus[style.summary.id] ?? {}, accent: { dark: accent("dark"), light: accent("light") } };
}

const LIMITS = { blend: [0, 100], width: [1, 12], opacity: [10, 100], roundness: [0, 24] } as const;

function sparse(overrides: FocusOverrides, defaults: FocusStyle): FocusOverrides {
  const kept = (Object.keys(defaults) as (keyof FocusStyle)[]).flatMap((key) => {
    const value = overrides[key];
    if (value === undefined) return [];
    const limit = LIMITS[key as keyof typeof LIMITS];
    const clamped = limit && typeof value === "number" ? Math.min(limit[1], Math.max(limit[0], Math.round(value))) : value;
    return clamped === defaults[key] ? [] : [[key, clamped]];
  });
  return Object.fromEntries(kept);
}

export type FakeBarStatus = BarSettingsStatus & { displays: FakeDisplayStatus[] };

function widgetLists(setup: FakeBarSettings): WidgetLists {
  return Object.fromEntries(setup.displays.flatMap(({ id, widgets }) => widgets
    ? [[id, Object.fromEntries(widgets.map((widget) => [widget.id, widget.enabled]))]] : []));
}

function withWidget(display: FakeDisplay, widget: CapsuleId, on: boolean | undefined): FakeDisplay {
  const others = display.widgets?.filter(({ id }) => id !== widget) ?? [];
  if (on === undefined) return display.widgets ? { ...display, widgets: others } : display;
  return { ...display, widgets: display.widgets?.some(({ id }) => id === widget)
    ? display.widgets.map((entry) => entry.id === widget ? { ...entry, enabled: on } : entry) : [...others, { id: widget, enabled: on }] };
}

function everywhere(setup: FakeBarSettings, widget: CapsuleId): FakeDisplay[] {
  const { defaultCapsules } = styleOf(setup, setup.theme).summary;
  return setup.displays.map((display) => {
    if (!display.widgets && defaultCapsules.includes(widget)) return display;
    return withWidget({ ...display, widgets: display.widgets ?? defaultCapsules.map((id) => ({ id, enabled: true })) }, widget, true);
  });
}

function restored(setup: FakeBarSettings, widget: CapsuleId, lists: WidgetLists): FakeDisplay[] {
  return setup.displays.map((display) => lists[display.id] ? withWidget(display, widget, lists[display.id][widget]) : { ...display, widgets: undefined });
}

export function barStatus(setup: FakeBarSettings): FakeBarStatus {
  return {
    enabled: setup.enabled,
    menuBarAutoHide: setup.menuBarAutoHide,
    menuBarHiddenByNimble: !!setup.menuBarHiddenByNimble,
    theme: styleOf(setup, setup.theme).summary.id,
    palettes: setup.palettes,
    focus: Object.fromEntries(stylesOf(setup).map((style) => [style.summary.id, focusOf(setup, style)])),
    layoutNotice: setup.layoutNotice,
    widgetPercentages: percentagesOf(setup),
    widgetLists: widgetLists(setup),
    topOnly: setup.topOnly,
    presets: stylesOf(setup).map(({ summary }) => setup.topOnly ? {
      ...summary,
      placeable: Object.fromEntries(summary.positions.map((position) => [position, position === "top" ? { ok: true } : { ok: false, reason: TOP_ONLY }])),
    } : summary),
    presetProblems: setup.problems ?? [],
    capsules: setup.capsules ?? CAPSULES,
    displays: setup.cannotShow ? [] : setup.displays.map((display) => displayStatus(setup, display)),
    kept: setup.kept,
  };
}

export function applyBarRequest(setup: FakeBarSettings, request: BarSettingsRequest): FakeBarSettings {
  const next = { ...setup };
  const known = (id: string) => {
    const style = stylesOf(setup).find(({ summary }) => summary.id === id);
    if (!style) throw `There is no theme called ${id}.`;
    return style;
  };
  if (request.theme !== undefined) next.theme = known(request.theme).summary.id;
  if (request.palette) {
    const { theme: id, name } = request.palette;
    const theme = themeOf(known(id).summary.id);
    if (!theme || !paletteOptions(theme).some((option) => option.name === name)) throw "Choose a palette for this theme.";
    next.palettes = Object.fromEntries(Object.entries({ ...setup.palettes, [id]: name }).filter(([, chosen]) => chosen));
  }
  if (request.focus) {
    const { theme: id, overrides } = request.focus;
    next.focus = { ...setup.focus, [id]: sparse(overrides, known(id).focus) };
  }
  if (request.enabled !== undefined) next.enabled = request.enabled;
  if (request.hideMenuBar !== undefined && request.hideMenuBar !== setup.menuBarAutoHide) {
    next.menuBarAutoHide = request.hideMenuBar;
    next.menuBarHiddenByNimble = request.hideMenuBar;
  }
  if (request.layoutNotice) next.layoutNotice = request.layoutNotice;
  if (request.widgetPercentages) {
    const { widget, shown } = request.widgetPercentages;
    if (!PERCENTAGE_WIDGETS.includes(widget)) throw `${widget} shows no percentages.`;
    next.widgetPercentages = { ...setup.widgetPercentages, [widget]: shown };
  }
  if (request.forget) next.kept = next.kept.filter((id) => id !== request.forget);
  if (request.display) {
    const { id, position, widgets, resetWidgets, notch, widgetDisplay } = request.display;
    if (widgetDisplay) {
      const others = Object.fromEntries(Object.entries(setup.widgetDisplays ?? {}).filter(([widget]) => widget !== widgetDisplay.widget));
      const value = widgetDisplay.display && (setup.displays.find((display) => display.id === widgetDisplay.display)?.name ?? widgetDisplay.display);
      next.widgetDisplays = value ? { ...others, [widgetDisplay.widget]: value } : others;
      if (widgetDisplay.lists) next.displays = restored(setup, widgetDisplay.widget, widgetDisplay.lists);
      else if (!value) next.displays = everywhere(setup, widgetDisplay.widget);
    }
    if (widgets) {
      const homes = next.widgetDisplays ?? {};
      const name = setup.displays.find((display) => display.id === id)?.name;
      next.widgetDisplays = Object.fromEntries(Object.entries(homes).filter(([widget, home]) => {
        const row = widgets.find((entry) => entry.id === widget);
        return !row || row.enabled === (home === name || home === id);
      }));
    }
    next.displays = next.displays.map((display) => display.id !== id ? display : {
      ...display,
      ...(position && { position }),
      ...(widgets && { widgets }),
      ...(resetWidgets && { widgets: undefined }),
      ...(notch && { notch: notch === "automatic" ? undefined : notch }),
    });
  }
  return next;
}

export function mockBarSettings(initial: FakeBarSettings = ownerSetup()) {
  let setup = initial;
  const requests: BarSettingsRequest[] = [];
  return {
    requests,
    handler: (request: BarSettingsRequest = {}): FakeBarStatus => {
      if (Object.keys(request).length) requests.push(request);
      setup = applyBarRequest(setup, request);
      return barStatus(setup);
    },
    setup: () => setup,
    status: () => barStatus(setup),
    replace: (next: FakeBarSettings) => { setup = next; },
  };
}

export function mapDisplays(setup: FakeBarSettings): WorkspaceSnapshot["status"]["displays"] {
  return setup.displays.map((display) => ({
    id: display.id, name: display.name, primary: !!display.main, builtIn: !!display.builtIn,
    workArea: { x: display.origin[0], y: display.origin[1], width: display.size[0], height: display.size[1] },
  }));
}
