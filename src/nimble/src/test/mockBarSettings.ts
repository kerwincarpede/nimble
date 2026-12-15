import type {
  BarDisplay, BarDisplayStatus, BarPosition, BarPreview, BarSettingsRequest, BarSettingsStatus, BarShape, BarSide, CapsuleId, CapsuleZone,
  DisplayKind, LayoutNoticeSettings, PresetProblem, PresetSummary, WhatShows,
} from "../bar/api";
import { storedPreset, DEFAULT_PRESET, type StoredPreset } from "../bar/preset";
import type { WorkspaceSnapshot } from "../live-workspaces/api";

export const CAPSULES: CapsuleId[] = ["frontApp", "workspaces", "cpu", "memory", "ai", "battery", "volume", "clock"];

const NIMBLE_ROW = 46;
const SHADOW_BELOW = 24;
const NIMBLE_RAIL = 48;
const NOTCH_TAB_WIDTH = 540;
const FULL_ROW = 32;

interface FakeStyle {
  summary: PresetSummary;
  zone: (id: CapsuleId) => CapsuleZone;
  look: Partial<StoredPreset>;
}

const shipped = (summary: Omit<PresetSummary, "source" | "placeable" | "fixedPosition">): PresetSummary =>
  ({ ...summary, source: "shipped", fixedPosition: false, placeable: Object.fromEntries(summary.positions.map((position) => [position, { ok: true }])) });

const STYLES: Record<string, FakeStyle> = {
  nimble: {
    summary: shipped({
      id: "nimble", name: "Nimble", blurb: "Glass and a black notch",
      positions: ["top", "left", "right", "outer"], defaultPosition: "top",
      defaultCapsules: ["frontApp", "workspaces", "cpu", "memory", "battery", "volume", "clock"],
    }),
    zone: (id) => id === "frontApp" || id === "ai" ? "start" : id === "workspaces" ? "centre" : "end",
    look: {},
  },
  strip: {
    summary: shipped({
      id: "strip", name: "Strip", blurb: "A solid panel",
      positions: ["top", "bottom"], defaultPosition: "top",
      defaultCapsules: ["workspaces", "frontApp", "cpu", "memory", "volume", "clock"],
    }),
    zone: (id) => id === "workspaces" || id === "frontApp" ? "start" : "end",
    look: { tint: 100, ptint: 100, capR: 400, slot: 2200, slotH: 2000, slotR: 300, size: 1200, weight: 50000, dividers: false },
  },
  card: {
    summary: shipped({
      id: "card", name: "Card", blurb: "One floating glass card",
      positions: ["top", "bottom"], defaultPosition: "top",
      defaultCapsules: ["workspaces", "frontApp", "cpu", "memory", "battery", "volume", "clock"],
    }),
    zone: (id) => id === "workspaces" || id === "frontApp" ? "start" : "end",
    look: { theme: "glass", ink: "light", tint: 60, ptint: 70, shadow: 90, cur: "ring", capR: 1200, slotR: 800, size: 1300, weight: 50000, dividers: false },
  },
  islands: {
    summary: shipped({
      id: "islands", name: "Islands", blurb: "Three glass islands",
      positions: ["top", "bottom"], defaultPosition: "top",
      defaultCapsules: ["workspaces", "frontApp", "clock", "cpu", "memory", "volume"],
    }),
    zone: (id) => id === "workspaces" || id === "frontApp" ? "start" : id === "clock" ? "centre" : "end",
    look: { theme: "glass", ink: "auto", tint: 20, ptint: 40, cur: "pill", curFill: "accent", capR: 1700, slot: 2400, slotH: 2400, slotR: 1200, size: 1300, weight: 55000, dividers: false },
  },
  pill: {
    summary: shipped({
      id: "pill", name: "Pill", blurb: "One small pill",
      positions: ["top", "bottom"], defaultPosition: "top",
      defaultCapsules: ["workspaces", "clock", "ai"],
    }),
    zone: () => "centre",
    look: { theme: "glass", ink: "light", tint: 76, ptint: 70, shadow: 80, cur: "dot", capR: 1600, slot: 2100, slotH: 2800, slotR: 1000, size: 1300, weight: 60000, dividers: false, effects: "morph" },
  },
  rail: {
    summary: shipped({
      id: "rail", name: "Rail", blurb: "A column down one side",
      positions: ["left", "right", "outer"], defaultPosition: "outer",
      defaultCapsules: ["workspaces", "frontApp", "cpu", "memory", "volume", "clock"],
    }),
    zone: (id) => id === "workspaces" ? "start" : id === "frontApp" ? "centre" : "end",
    look: { tint: 96, ptint: 100, size: 1200, dividers: false },
  },
};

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
  /** A Nimble layout saved before presets, which `own` reads as Nimble at the top. */
  arrangement?: "full" | "centre-wing";
  widgets?: FakeWidget[];
  shows?: Record<string, FakeWidget[]>;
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
  return {
    summary: {
      id: file.id, name: file.name, blurb: "", source: "file", positions: [file.position], defaultPosition: file.position,
      defaultCapsules: STYLES.nimble.summary.defaultCapsules, placeable: { [file.position]: { ok: true } }, fixedPosition: true,
    },
    zone: STYLES.nimble.zone,
    look: { tint: 90, size: 1200 },
  };
}

function stylesOf(setup: FakeBarSettings): FakeStyle[] {
  const themed = (["monolith", "ember"] as const).map((skin) => ({
    ...STYLES.card,
    summary: { ...STYLES.card.summary, id: skin, name: skin === "monolith" ? "Monolith" : "Ember" },
    look: { skin },
  }));
  return [...Object.values(STYLES), ...themed, ...(setup.files ?? []).map(fileStyle)];
}

function styleOf(setup: FakeBarSettings, id: string): FakeStyle | undefined {
  return stylesOf(setup).find(({ summary }) => summary.id === id);
}

const DEFAULT_RULES: FakeBarSettings["rules"] = {
  notched: { preset: "nimble", position: "top" },
  builtin: { preset: "nimble", position: "top" },
  external: { preset: "nimble", position: "top" },
  ultrawide: { preset: "nimble", position: "top" },
};

const OWNER_CAPSULES: CapsuleId[] = ["cpu", "workspaces", "frontApp", "memory", "ai", "battery", "volume", "clock"];

export const MACBOOK: FakeDisplay = {
  id: "37D8832A", name: "Built-in Retina Display", size: [1512, 982], origin: [0, 0],
  notch: { width: 185, height: 38 }, main: true, builtIn: true, kind: "notched",
  own: { preset: "nimble", position: "top" },
  widgets: OWNER_CAPSULES.map((id) => ({ id, enabled: true })),
};

export const HISENSE: FakeDisplay = {
  id: "151B5C3E", name: "HISENSE", size: [3840, 2160], origin: [1512, -600], kind: "external",
};

export const STUDIO: FakeDisplay = {
  id: "6D2A0F11", name: "Studio Display", size: [2560, 1440], origin: [-2560, -200], kind: "external",
  own: { preset: "rail", position: "outer" },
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
  const monitor: FakeDisplay = { ...HISENSE, id: "HDMI-1", own: { preset: "rail", position: "left" } };
  return { ...ownerSetup(), menuBarAutoHide: false, topOnly: true, displays: [laptop, monitor] };
}

function chosen(setup: FakeBarSettings, display: FakeDisplay) {
  const choice = display.own ?? setup.rules[display.kind];
  const style = styleOf(setup, choice.preset) ?? STYLES.nimble;
  const position = choice.position && style.summary.positions.includes(choice.position) ? choice.position : style.summary.defaultPosition;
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

function zonesOf(style: FakeStyle, notched: boolean, side: BarSide): CapsuleZone[] {
  const clear = ["strip", "card", "islands"].includes(style.summary.id);
  return clear && notched && side === "top" ? ["start", "end"] : ZONES;
}

function zonesFor(style: FakeStyle, zones: CapsuleZone[], id: CapsuleId, notched: boolean): CapsuleZone[] {
  return zones.filter((zone) => zone !== "centre" || style.summary.id !== "nimble" || !notched || id === "workspaces");
}

function listFor(display: FakeDisplay | undefined, preset: string): FakeWidget[] | undefined {
  return preset === "nimble" ? display?.widgets : display?.shows?.[preset];
}

function withList(display: FakeDisplay, preset: string, list: FakeWidget[] | undefined): FakeDisplay {
  if (preset === "nimble") return { ...display, widgets: list };
  const shows = { ...display.shows };
  if (list) shows[preset] = list;
  else delete shows[preset];
  return { ...display, shows };
}

function whatShows(display: FakeDisplay | undefined, style: FakeStyle, place: { notched: boolean; side: BarSide }, capsules: CapsuleId[] = CAPSULES, aiConfigured = false): FakeWhatShows[] {
  const own: FakeWidget[] = listFor(display, style.summary.id) ?? style.summary.defaultCapsules.map((id) => ({ id, enabled: true }));
  const listed = withAi(own, aiConfigured).filter(({ id }) => capsules.includes(id));
  const rest: FakeWidget[] = capsules.filter((id) => !listed.some((entry) => entry.id === id))
    .map((id) => ({ id, enabled: style.summary.defaultCapsules.includes(id) }));
  const zones = zonesOf(style, place.notched, place.side);
  const rows = [...listed, ...rest].map(({ id, enabled, zone }): FakeWhatShows => {
    const allowed = zonesFor(style, zones, id, place.notched);
    const preferred = zone ?? style.zone(id);
    const resolved = allowed.includes(preferred) ? preferred : allowed.includes(style.zone(id)) ? style.zone(id) : "end";
    return { id, enabled, zone: resolved, zones: allowed };
  });
  return zones.flatMap((zone) => rows.filter((row) => row.zone === zone));
}

function barDisplay(display: FakeDisplay, style: FakeStyle, shows: FakeWhatShows[], extra: Partial<BarDisplay>): BarDisplay {
  const notch = display.notch ?? { width: 0, height: 0 };
  return {
    id: display.id, notchWidth: notch.width, notchHeight: notch.height, notchOffset: 0, layout: "capsules",
    narrow: display.size[0] < 1500, widgets: shows.map(({ id, enabled }) => ({ id, enabled })),
    preset: { ...storedPreset(DEFAULT_PRESET), ...style.look }, barPreset: style.summary.id, ...extra,
  };
}

const FLOATING: Record<string, Pick<BarShape, "length" | "thickness" | "margin" | "radius" | "align">> = {
  card: { length: "floating", thickness: 36, margin: 8, radius: 12, align: "centre" },
  islands: { length: "islands", thickness: 34, margin: 8, radius: 17, align: "centre" },
  pill: { length: "fit", thickness: 32, margin: 6, radius: 16, align: "centre" },
};

function shape(side: BarSide, thickness: number, shows: WhatShows[], floating?: (typeof FLOATING)[string], notched = false): BarShape {
  const zone = (name: CapsuleZone) => shows.filter((entry) => entry.enabled && entry.zone === name).map(({ id }) => id);
  // As the backend does: nothing under a camera, so the middle leads the end.
  const atCamera = notched && side === "top";
  // A pill wraps the camera: its first half to the left, the rest to the right.
  const left = Math.min(zone("centre").length, Math.max(1, Math.floor(zone("centre").length / 2)));
  const pill = atCamera && floating?.length === "fit";
  return {
    side, length: "full", thickness, margin: 0, radius: 0, align: "start", finish: "plain", ...floating,
    start: pill ? [...zone("start"), ...zone("centre").slice(0, left)] : zone("start"),
    centre: atCamera ? [] : zone("centre"),
    end: pill ? [...zone("centre").slice(left), ...zone("end")] : atCamera ? [...zone("centre"), ...zone("end")] : zone("end"),
  };
}

export function barsFor(setup: FakeBarSettings, display: FakeDisplay, presetId: string, position: BarPosition): BarPreview[] {
  const chosen = styleOf(setup, presetId) ?? STYLES.nimble;
  const style = setup.topOnly && !chosen.summary.positions.includes("top") ? STYLES.nimble : chosen;
  const side = sideOf(setup, display, position);
  const notched = !!display.notch;
  const shows = whatShows(display, style, { notched, side }, setup.capsules, setup.aiConfigured);
  const [width, height] = display.size;
  const top = Math.max(NIMBLE_ROW, display.notch?.height ?? 0);
  const make = (frame: BarPreview["frame"], extra: Partial<BarDisplay>): BarPreview => ({ frame, display: barDisplay(display, style, shows, extra) });
  if (style.summary.id === "nimble") {
    if (side === "left" || side === "right") {
      return [
        make([side === "left" ? 0 : width - NIMBLE_RAIL, 0, NIMBLE_RAIL, height], { layout: side === "left" ? "rail-left" : "rail-right" }),
        make([(width - NOTCH_TAB_WIDTH) / 2, 0, NOTCH_TAB_WIDTH, top], { layout: "notch-tab" }),
      ];
    }
    return [make([0, 0, width, top + SHADOW_BELOW], { layout: "capsules" })];
  }
  const floating = FLOATING[style.summary.id];
  if (floating) {
    const room = floating.margin + floating.thickness;
    if (side === "bottom") {
      return [make([0, height - room - SHADOW_BELOW, width, room + SHADOW_BELOW], { layout: "bottom", shape: shape("bottom", floating.thickness, shows, floating) })];
    }
    return [make([0, 0, width, room + floating.margin + SHADOW_BELOW], { layout: "capsules", shape: shape("top", floating.thickness, shows, floating, notched) })];
  }
  const thickness = style.summary.id === "rail" ? 44 : style.summary.source === "file" ? 32 : 28;
  if (side === "left" || side === "right") {
    return [make([side === "left" ? 0 : width - thickness, 0, thickness, height], { layout: side === "left" ? "rail-left" : "rail-right", shape: shape(side, thickness, shows) })];
  }
  if (side === "bottom") {
    return [make([0, height - thickness - SHADOW_BELOW, width, thickness + SHADOW_BELOW], { layout: "bottom", shape: shape("bottom", thickness, shows) })];
  }
  const row = Math.max(FULL_ROW, display.notch?.height ?? 0);
  return [make([0, 0, width, row], { layout: "full", shape: shape("top", Math.max(thickness, display.notch?.height ?? 0), shows, undefined, notched) })];
}

export type FakeDisplayStatus = BarDisplayStatus & { zones: CapsuleZone[]; whatShows: FakeWhatShows[] };

function displayStatus(setup: FakeBarSettings, display: FakeDisplay): FakeDisplayStatus {
  const { style, position } = chosen(setup, display);
  const side = sideOf(setup, display, position);
  const place = { notched: !!display.notch, side: setup.topOnly ? "top" as const : side };
  const shows = whatShows(display, style, place, setup.capsules, setup.aiConfigured);
  const placed = (rows: FakeWhatShows[]) => rows.filter((entry) => entry.enabled).map(({ id, zone }) => `${id}:${zone}`).join();
  const enabled = placed(shows);
  const defaults = placed(whatShows(undefined, style, place, setup.capsules, setup.aiConfigured));
  const rule = setup.rules[display.kind];
  const lands = setup.topOnly ? (style.summary.positions.includes("top") ? style.summary.name : "Nimble") : null;
  return {
    id: display.id, name: display.name, notched: !!display.notch, main: !!display.main, builtIn: !!display.builtIn,
    size: display.size, kind: display.kind,
    own: display.own,
    using: { preset: style.summary.id, position, side, explicit: !!display.own, ...(display.arrangement && { arrangement: display.arrangement }) },
    defaultChoice: rule,
    zones: zonesOf(style, place.notched, place.side),
    whatShows: shows,
    whatShowsDiffers: !!listFor(display, style.summary.id) && enabled !== defaults,
    fallback: lands && position !== "top" ? `This desktop shows the Workspace bar only at the top, so this display uses ${lands} at the top.` : undefined,
    bars: barsFor(setup, display, style.summary.id, position),
    previews: Object.fromEntries(stylesOf(setup).map(({ summary }) => [
      summary.id,
      barsFor(setup, display, summary.id, summary.positions.includes(position) ? position : summary.defaultPosition),
    ])),
  };
}

export type FakeBarStatus = BarSettingsStatus & { displays: FakeDisplayStatus[] };

export function barStatus(setup: FakeBarSettings): FakeBarStatus {
  return {
    enabled: setup.enabled,
    menuBarAutoHide: setup.menuBarAutoHide,
    palettes: setup.palettes,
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
  if (request.palette) next.palettes = { monolith: "", ember: "", ...setup.palettes, [request.palette.skin]: request.palette.name, focus: request.palette.skin };
  if (request.layoutNotice) next.layoutNotice = request.layoutNotice;
  if (request.forget) next.kept = next.kept.filter((id) => id !== request.forget);
  const change = (id: string, edit: (display: FakeDisplay) => FakeDisplay) => {
    next = { ...next, displays: next.displays.map((display) => display.id === id ? edit(display) : display) };
  };
  if (request.display) {
    const { id, preset, position, layout, widgets, resetWidgets } = request.display;
    change(id, (display) => {
      let edited = { ...display };
      if (preset !== undefined || position !== undefined) edited = { ...edited, arrangement: undefined };
      if (preset === "") edited = { ...edited, own: undefined };
      else if (preset !== undefined) edited = { ...edited, own: { preset } };
      if (position !== undefined) edited = { ...edited, own: { preset: edited.own?.preset ?? chosen(next, edited).style.summary.id, position } };
      if (layout) edited = { ...edited, own: { preset: "nimble", position: "top" }, arrangement: layout };
      const using = chosen(next, edited).style.summary.id;
      if (widgets) edited = withList(edited, using, widgets);
      if (resetWidgets) edited = withList(edited, using, undefined);
      return edited;
    });
  }
  if (request.setDefault) {
    const display = next.displays.find(({ id }) => id === request.setDefault);
    if (display) {
      const { style, position } = chosen(next, display);
      next = { ...next, rules: { ...next.rules, [display.kind]: { preset: style.summary.id, position } } };
      change(display.id, (entry) => ({ ...entry, own: undefined, arrangement: undefined }));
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
