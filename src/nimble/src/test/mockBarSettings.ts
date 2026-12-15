import type {
  BarDisplay, BarDisplayStatus, BarPosition, BarPreview, BarSettingsRequest, BarSettingsStatus, BarShape, BarSide, CapsuleId, CapsuleZone,
  DisplayKind, LayoutNoticeSettings, PresetProblem, PresetSummary, WhatShows,
} from "../bar/api";
import { storedPreset, DEFAULT_PRESET, type StoredPreset } from "../bar/preset";
import type { WorkspaceSnapshot } from "../live-workspaces/api";

export const CAPSULES: CapsuleId[] = ["frontApp", "workspaces", "cpu", "memory", "ai", "battery", "volume", "clock"];

const SHADOW_BELOW = 24;
const GAP = 8;
/** The notch a bar draws at the top of a display without one, as the backend's screens.rs sizes it. */
const DRAWN_NOTCH = { width: 185, height: 32 };

interface FakeStyle {
  summary: PresetSummary;
  zone: (id: CapsuleId) => CapsuleZone;
  look: Partial<StoredPreset>;
  /** The bar's length and size at the top or bottom, and down a side. */
  across: Pick<BarShape, "length" | "thickness" | "margin" | "radius" | "finish">;
  down: Pick<BarShape, "length" | "thickness" | "margin" | "radius" | "finish">;
}

const shipped = (summary: Omit<PresetSummary, "source" | "placeable" | "fixedPosition">): PresetSummary =>
  ({ ...summary, source: "shipped", fixedPosition: false, placeable: Object.fromEntries(summary.positions.map((position) => [position, { ok: true }])) });

const HOME_ZONE = (id: CapsuleId): CapsuleZone => id === "frontApp" || id === "ai" ? "start" : id === "workspaces" ? "centre" : "end";
const THEME_CAPSULES: CapsuleId[] = ["frontApp", "workspaces", "cpu", "memory", "battery", "volume", "clock"];

/** The themes as the backend's styles.rs ships them. */
const STYLES: Record<string, FakeStyle> = {
  monolith: {
    summary: shipped({
      id: "monolith", name: "Monolith", blurb: "Obsidian and smoked glass",
      positions: ["top", "bottom", "left", "right", "outer"], defaultPosition: "top", defaultCapsules: THEME_CAPSULES,
    }),
    zone: HOME_ZONE,
    look: { skin: "monolith", theme: "glass", tint: 90, dividers: false },
    across: { length: "floating", thickness: 30, margin: 4, radius: 9, finish: "plain" },
    down: { length: "floating", thickness: 48, margin: 8, radius: 10, finish: "plain" },
  },
  ember: {
    summary: shipped({
      id: "ember", name: "Ember", blurb: "Warm slanted segments",
      positions: ["top", "bottom", "left", "right", "outer"], defaultPosition: "top", defaultCapsules: THEME_CAPSULES,
    }),
    zone: HOME_ZONE,
    look: { skin: "ember", theme: "black", tint: 100, dividers: false },
    across: { length: "full", thickness: 28, margin: 1, radius: 0, finish: "segments" },
    down: { length: "full", thickness: 44, margin: 1, radius: 0, finish: "segments" },
  },
  halo: {
    summary: shipped({
      id: "halo", name: "Halo", blurb: "A centred island of icons",
      positions: ["top", "bottom", "left", "right", "outer"], defaultPosition: "top", defaultCapsules: THEME_CAPSULES,
    }),
    zone: HOME_ZONE,
    look: { skin: "halo", theme: "glass", tint: 78, cur: "pill", curFill: "accent", effects: "morph", dividers: false },
    across: { length: "fit", thickness: 34, margin: 8, radius: 17, finish: "plain" },
    down: { length: "fit", thickness: 44, margin: 8, radius: 14, finish: "plain" },
  },
};

/** Each theme's focus opacity on dark and on light unless the user chose, as palettes.rs gives it. */
const FOCUS_OPACITY = { monolith: 90, ember: 55, halo: 50 };
const FOCUS_OPACITY_LIGHT = { monolith: 90, ember: 55, halo: 75 };

export interface FakeDisplay {
  id: string;
  name: string;
  size: [number, number];
  /** Where the display sits on the desktop, in points. */
  origin: [number, number];
  notch?: { width: number; height: number };
  main?: boolean;
  builtIn?: boolean;
  kind: DisplayKind;
  own?: { preset: string; position?: BarPosition };
  shows?: Record<string, FakeWidget[]>;
  /** The display draws a notch at the top, where it has none. */
  drawnNotch?: boolean;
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

export interface FakeBarSettings {
  enabled: boolean;
  menuBarAutoHide: boolean;
  topOnly: boolean;
  palettes?: BarSettingsStatus["palettes"];
  /** The focus opacity the user chose for a theme. */
  focusOpacity?: Partial<Record<"monolith" | "ember" | "halo", number>>;
  layoutNotice: LayoutNoticeSettings;
  rules: Record<DisplayKind, { preset: string; position: BarPosition }>;
  displays: FakeDisplay[];
  kept: string[];
  files?: FakePresetFile[];
  problems?: PresetProblem[];
  capsules?: CapsuleId[];
  /** AI usage providers are added, so AI usage shows unless a display switched it off. */
  aiConfigured?: boolean;
}

const TOP_ONLY = "This desktop shows the Workspace bar only at the top.";

function fileStyle(file: FakePresetFile): FakeStyle {
  const floating = { length: "floating", thickness: 32, margin: 8, radius: 12, finish: "plain" } as const;
  return {
    summary: {
      id: file.id, name: file.name, blurb: "", source: "file", positions: [file.position], defaultPosition: file.position,
      defaultCapsules: THEME_CAPSULES, placeable: { [file.position]: { ok: true } }, fixedPosition: true,
    },
    zone: HOME_ZONE,
    look: { tint: 90, size: 1200 },
    across: floating,
    down: floating,
  };
}

function stylesOf(setup: FakeBarSettings): FakeStyle[] {
  return [...Object.values(STYLES), ...(setup.files ?? []).map(fileStyle)];
}

function styleOf(setup: FakeBarSettings, id: string): FakeStyle | undefined {
  return stylesOf(setup).find(({ summary }) => summary.id === id);
}

const DEFAULT_RULES: FakeBarSettings["rules"] = {
  notched: { preset: "monolith", position: "top" },
  builtin: { preset: "monolith", position: "top" },
  external: { preset: "monolith", position: "top" },
  ultrawide: { preset: "monolith", position: "top" },
};

const OWNER_CAPSULES: CapsuleId[] = ["cpu", "workspaces", "frontApp", "memory", "ai", "battery", "volume", "clock"];

/** The owner's MacBook after Nimble upgraded its settings: Nimble's layout and capsules carried to Monolith. */
export const MACBOOK: FakeDisplay = {
  id: "37D8832A", name: "Built-in Retina Display", size: [1512, 982], origin: [0, 0],
  notch: { width: 185, height: 38 }, main: true, builtIn: true, kind: "notched",
  own: { preset: "monolith", position: "top" },
  shows: { monolith: OWNER_CAPSULES.map((id) => ({ id, enabled: true })) },
};

export const HISENSE: FakeDisplay = {
  id: "151B5C3E", name: "HISENSE", size: [3840, 2160], origin: [1512, -600], kind: "external",
};

export const STUDIO: FakeDisplay = {
  id: "6D2A0F11", name: "Studio Display", size: [2560, 1440], origin: [-2560, -200], kind: "external",
  own: { preset: "monolith", position: "outer" },
};

export function ownerSetup(): FakeBarSettings {
  return {
    enabled: true, menuBarAutoHide: true, topOnly: false,
    layoutNotice: { enabled: true, style: "drop", stayMs: 1500 },
    rules: DEFAULT_RULES, displays: [MACBOOK, HISENSE], kept: [], aiConfigured: true,
  };
}

export function threeDisplaySetup(): FakeBarSettings {
  return { ...ownerSetup(), displays: [STUDIO, MACBOOK, HISENSE] };
}

export function topOnlySetup(): FakeBarSettings {
  const laptop: FakeDisplay = { id: "eDP-1", name: "Built-in display", size: [1920, 1200], origin: [0, 0], main: true, builtIn: true, kind: "builtin" };
  const monitor: FakeDisplay = { ...HISENSE, id: "HDMI-1", own: { preset: "monolith", position: "left" } };
  return { ...ownerSetup(), menuBarAutoHide: false, topOnly: true, displays: [laptop, monitor] };
}

function offers(style: FakeStyle, position: BarPosition): boolean {
  return style.summary.positions.includes(position);
}

function chosen(setup: FakeBarSettings, display: FakeDisplay) {
  const choice = display.own ?? setup.rules[display.kind];
  const style = styleOf(setup, choice.preset) ?? STYLES.monolith;
  const position = choice.position && offers(style, choice.position) ? choice.position : style.summary.defaultPosition;
  return { style, position };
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

const ZONES: CapsuleZone[] = ["start", "centre", "end"];

/** The camera the bar lays out round at the top of `display`: its own notch, or the one it draws. */
function cameraOf(display: FakeDisplay, side: BarSide): { width: number; height: number } | undefined {
  if (side !== "top") return undefined;
  return display.notch ?? (display.drawnNotch ? DRAWN_NOTCH : undefined);
}

function zonesOf(atCamera: boolean): CapsuleZone[] {
  return atCamera ? ["start", "end"] : ZONES;
}

function listFor(display: FakeDisplay | undefined, preset: string): FakeWidget[] | undefined {
  return display?.shows?.[preset];
}

function withList(display: FakeDisplay, preset: string, list: FakeWidget[] | undefined): FakeDisplay {
  const shows = { ...display.shows };
  if (list) shows[preset] = list;
  else delete shows[preset];
  return { ...display, shows };
}

function whatShows(display: FakeDisplay | undefined, style: FakeStyle, atCamera: boolean, capsules: CapsuleId[] = CAPSULES, aiConfigured = false): FakeWhatShows[] {
  const own: FakeWidget[] = listFor(display, style.summary.id) ?? style.summary.defaultCapsules.map((id) => ({ id, enabled: true }));
  const listed = withAi(own, aiConfigured).filter(({ id }) => capsules.includes(id));
  const rest: FakeWidget[] = capsules.filter((id) => !listed.some((entry) => entry.id === id))
    .map((id) => ({ id, enabled: style.summary.defaultCapsules.includes(id) }));
  const zones = zonesOf(atCamera);
  const rows = [...listed, ...rest].map(({ id, enabled, zone }): FakeWhatShows => {
    const preferred = zone ?? style.zone(id);
    // As the backend does: nothing under a camera, so the middle leads the end.
    const resolved = zones.includes(preferred) ? preferred : zones.includes(style.zone(id)) ? style.zone(id) : "end";
    return { id, enabled, zone: resolved, zones };
  });
  return zones.flatMap((zone) => rows.filter((row) => row.zone === zone));
}

function barDisplay(display: FakeDisplay, style: FakeStyle, shows: FakeWhatShows[], camera: { width: number; height: number } | undefined, extra: Partial<BarDisplay>): BarDisplay {
  const drawn = !display.notch && !!camera;
  return {
    id: display.id, notchWidth: camera?.width ?? 0, notchHeight: camera?.height ?? 0, notchOffset: 0, layout: "capsules",
    narrow: display.size[0] < 1500, widgets: shows.map(({ id, enabled }) => ({ id, enabled })),
    preset: { ...storedPreset(DEFAULT_PRESET), ...style.look }, barPreset: style.summary.id,
    ...(drawn ? { drawnNotch: true } : {}), ...extra,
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
  const style = styleOf(setup, presetId) ?? STYLES.monolith;
  const side = sideOf(setup, display, offers(style, position) ? position : style.summary.defaultPosition);
  const camera = cameraOf(display, side);
  const shows = whatShows(display, style, !!camera, setup.capsules, setup.aiConfigured);
  const [width, height] = display.size;
  const make = (frame: BarPreview["frame"], extra: Partial<BarDisplay>): BarPreview => ({ frame, display: barDisplay(display, style, shows, camera, extra) });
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
  const { style, position } = chosen(setup, display);
  const side = sideOf(setup, display, position);
  const atCamera = !!cameraOf(display, side);
  const shows = whatShows(display, style, atCamera, setup.capsules, setup.aiConfigured);
  const placed = (rows: FakeWhatShows[]) => rows.filter((entry) => entry.enabled).map(({ id, zone }) => `${id}:${zone}`).join();
  const enabled = placed(shows);
  const defaults = placed(whatShows(undefined, style, atCamera, setup.capsules, setup.aiConfigured));
  const rule = setup.rules[display.kind];
  const lands = setup.topOnly ? (style.summary.positions.includes("top") ? style.summary.name : "Monolith") : null;
  return {
    id: display.id, name: display.name, notched: !!display.notch, main: !!display.main, builtIn: !!display.builtIn,
    size: display.size, kind: display.kind,
    own: display.own,
    using: { preset: style.summary.id, position, side, explicit: !!display.own },
    defaultChoice: rule,
    zones: zonesOf(atCamera),
    whatShows: shows,
    whatShowsDiffers: !!listFor(display, style.summary.id) && enabled !== defaults,
    fallback: lands && position !== "top" ? `This desktop shows the Workspace bar only at the top, so this display uses ${lands} at the top.` : undefined,
    bars: barsFor(setup, display, style.summary.id, position),
    previews: Object.fromEntries(stylesOf(setup).map(({ summary }) => [summary.id, barsFor(setup, display, summary.id, position)])),
    drawnNotch: !display.notch && !!display.drawnNotch,
  };
}

export type FakeBarStatus = BarSettingsStatus & { displays: FakeDisplayStatus[] };

export function barStatus(setup: FakeBarSettings): FakeBarStatus {
  return {
    enabled: setup.enabled,
    menuBarAutoHide: setup.menuBarAutoHide,
    palettes: setup.palettes,
    focusOpacity: { ...FOCUS_OPACITY, ...setup.focusOpacity },
    focusOpacityLight: { ...FOCUS_OPACITY_LIGHT, ...setup.focusOpacity },
    layoutNotice: setup.layoutNotice,
    topOnly: setup.topOnly,
    presets: stylesOf(setup).map(({ summary }) => setup.topOnly ? {
      ...summary,
      placeable: Object.fromEntries(summary.positions.map((position) => [position, position === "top" ? { ok: true } : { ok: false, reason: TOP_ONLY }])),
    } : summary),
    presetProblems: setup.problems ?? [],
    capsules: setup.capsules ?? CAPSULES,
    displays: setup.displays.map((display) => displayStatus(setup, display)),
    kept: setup.kept,
  };
}

export function applyBarRequest(setup: FakeBarSettings, request: BarSettingsRequest): FakeBarSettings {
  let next = { ...setup };
  if (request.enabled !== undefined) next.enabled = request.enabled;
  if (request.palette) next.palettes = { monolith: "", ember: "", halo: "", ...setup.palettes, [request.palette.skin]: request.palette.name, focus: request.palette.skin };
  if (request.focusOpacity) next.focusOpacity = { ...setup.focusOpacity, [request.focusOpacity.skin]: Math.round(request.focusOpacity.opacity) };
  if (request.layoutNotice) next.layoutNotice = request.layoutNotice;
  if (request.forget) next.kept = next.kept.filter((id) => id !== request.forget);
  const change = (id: string, edit: (display: FakeDisplay) => FakeDisplay) => {
    next = { ...next, displays: next.displays.map((display) => display.id === id ? edit(display) : display) };
  };
  if (request.display) {
    const { id, preset, position, widgets, resetWidgets, drawnNotch } = request.display;
    change(id, (display) => {
      let edited = { ...display };
      if (preset === "") edited = { ...edited, own: undefined };
      else if (preset !== undefined) edited = { ...edited, own: { preset } };
      if (position !== undefined) edited = { ...edited, own: { preset: edited.own?.preset ?? chosen(next, edited).style.summary.id, position } };
      const using = chosen(next, edited).style.summary.id;
      if (widgets) edited = withList(edited, using, widgets);
      if (resetWidgets) edited = withList(edited, using, undefined);
      if (drawnNotch !== undefined && !edited.notch) edited = { ...edited, drawnNotch };
      return edited;
    });
  }
  if (request.setDefault) {
    const display = next.displays.find(({ id }) => id === request.setDefault);
    if (display) {
      const { style, position } = chosen(next, display);
      next = { ...next, rules: { ...next.rules, [display.kind]: { preset: style.summary.id, position } } };
      change(display.id, (entry) => ({ ...entry, own: undefined }));
    }
  }
  return next;
}

/** A stateful `bar_settings` fake: each request changes the saved settings the way the backend does, and returns the new status. */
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

/** The same displays as the Workspaces status reports them, for the map. */
export function mapDisplays(setup: FakeBarSettings): WorkspaceSnapshot["status"]["displays"] {
  return setup.displays.map((display) => ({
    id: display.id, name: display.name, primary: !!display.main, builtIn: !!display.builtIn,
    workArea: { x: display.origin[0], y: display.origin[1], width: display.size[0], height: display.size[1] },
  }));
}
