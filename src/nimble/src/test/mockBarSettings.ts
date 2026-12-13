import type {
  BarDisplay, BarDisplayStatus, BarPosition, BarPreview, BarSettingsRequest, BarSettingsStatus, BarShape, BarSide, CapsuleId, CapsuleZone,
  DisplayKind, LayoutNoticeSettings, PresetSummary, WhatShows,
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
      id: "nimble", name: "Nimble", blurb: "Glass capsules with Workspaces round the notch, or a column down one side.",
      positions: ["top", "left", "right", "outer"], defaultPosition: "top",
      defaultCapsules: ["frontApp", "workspaces", "cpu", "memory", "battery", "volume", "clock"],
    }),
    zone: (id) => id === "frontApp" || id === "ai" ? "start" : id === "workspaces" ? "centre" : "end",
    look: {},
  },
  strip: {
    summary: shipped({
      id: "strip", name: "Strip", blurb: "A solid panel along the whole edge, dense and calm.",
      positions: ["top", "bottom"], defaultPosition: "top",
      defaultCapsules: ["workspaces", "frontApp", "cpu", "memory", "volume", "clock"],
    }),
    zone: (id) => id === "workspaces" || id === "frontApp" ? "start" : "end",
    look: { tint: 100, ptint: 100, capR: 400, slotR: 300, size: 1200, weight: 50000 },
  },
  rail: {
    summary: shipped({
      id: "rail", name: "Rail", blurb: "A solid column down one side that frees the top.",
      positions: ["left", "right", "outer"], defaultPosition: "outer",
      defaultCapsules: ["workspaces", "frontApp", "cpu", "memory", "volume", "clock"],
    }),
    zone: (id) => id === "workspaces" ? "start" : id === "frontApp" ? "centre" : "end",
    look: { tint: 96, ptint: 100, size: 1200 },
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
  widgets?: { id: CapsuleId; enabled: boolean }[];
}

export interface FakeBarSettings {
  enabled: boolean;
  menuBarAutoHide: boolean;
  topOnly: boolean;
  layoutNotice: LayoutNoticeSettings;
  rules: Record<DisplayKind, { preset: string; position: BarPosition }>;
  displays: FakeDisplay[];
  kept: string[];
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
    rules: DEFAULT_RULES, displays: [MACBOOK, HISENSE], kept: [],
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
  const style = STYLES[choice.preset] ?? STYLES.nimble;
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

function whatShows(display: FakeDisplay, style: FakeStyle): WhatShows[] {
  const listed = display.widgets ?? style.summary.defaultCapsules.map((id) => ({ id, enabled: true }));
  const rest = CAPSULES.filter((id) => !listed.some((entry) => entry.id === id)).map((id) => ({ id, enabled: false }));
  return [...listed, ...rest].map(({ id, enabled }) => ({ id, enabled, zone: style.zone(id) }));
}

function barDisplay(display: FakeDisplay, style: FakeStyle, shows: WhatShows[], extra: Partial<BarDisplay>): BarDisplay {
  const notch = display.notch ?? { width: 0, height: 0 };
  return {
    id: display.id, notchWidth: notch.width, notchHeight: notch.height, notchOffset: 0, layout: "capsules",
    narrow: display.size[0] < 1500, widgets: shows.map(({ id, enabled }) => ({ id, enabled })),
    preset: { ...storedPreset(DEFAULT_PRESET), ...style.look }, barPreset: style.summary.id, ...extra,
  };
}

function shape(side: BarSide, thickness: number, shows: WhatShows[]): BarShape {
  const zone = (name: CapsuleZone) => shows.filter((entry) => entry.enabled && entry.zone === name).map(({ id }) => id);
  return { side, length: "full", thickness, margin: 0, radius: 0, align: "start", finish: "plain", start: zone("start"), centre: zone("centre"), end: zone("end") };
}

export function barsFor(setup: FakeBarSettings, display: FakeDisplay, presetId: string, position: BarPosition): BarPreview[] {
  const style = STYLES[presetId] ?? STYLES.nimble;
  const shows = whatShows(display, style);
  const side = sideOf(setup, display, position);
  const [width, height] = display.size;
  const notched = !!display.notch;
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
  const thickness = style.summary.id === "rail" ? 44 : 28;
  if (side === "left" || side === "right") {
    return [make([side === "left" ? 0 : width - thickness, 0, thickness, height], { layout: side === "left" ? "rail-left" : "rail-right", shape: shape(side, thickness, shows) })];
  }
  if (side === "bottom") {
    return [make([0, height - thickness - SHADOW_BELOW, width, thickness + SHADOW_BELOW], { layout: "bottom", shape: shape("bottom", thickness, shows) })];
  }
  const row = Math.max(FULL_ROW, display.notch?.height ?? 0);
  return [make([0, 0, width, row], notched ? { layout: "full" } : { layout: "full", shape: shape("top", thickness, shows) })];
}

function displayStatus(setup: FakeBarSettings, display: FakeDisplay): BarDisplayStatus {
  const { style, position } = chosen(setup, display);
  const side = sideOf(setup, display, position);
  const shows = whatShows(display, style);
  const enabled = shows.filter((entry) => entry.enabled).map(({ id }) => id);
  const rule = setup.rules[display.kind];
  return {
    id: display.id, name: display.name, notched: !!display.notch, main: !!display.main, builtIn: !!display.builtIn,
    size: display.size, kind: display.kind,
    own: display.own,
    using: { preset: style.summary.id, position, side, explicit: !!display.own },
    defaultChoice: rule,
    whatShows: shows,
    whatShowsDiffers: enabled.join() !== style.summary.defaultCapsules.join(),
    fallback: setup.topOnly && position !== "top" ? `${desktopName()} shows this as a top bar.` : undefined,
    bars: setup.enabled ? barsFor(setup, display, style.summary.id, position) : [],
    previews: Object.fromEntries(Object.values(STYLES).map(({ summary }) => [
      summary.id,
      barsFor(setup, display, summary.id, summary.positions.includes(position) ? position : summary.defaultPosition),
    ])),
  };
}

function desktopName() {
  return "GNOME";
}

export function barStatus(setup: FakeBarSettings): BarSettingsStatus {
  return {
    enabled: setup.enabled,
    menuBarAutoHide: setup.menuBarAutoHide,
    layoutNotice: setup.layoutNotice,
    topOnly: setup.topOnly,
    presets: Object.values(STYLES).map(({ summary }) => setup.topOnly ? {
      ...summary,
      placeable: Object.fromEntries(summary.positions.map((position) => [position, position === "top" ? { ok: true } : { ok: false, reason: "GNOME places the bar at the top" }])),
    } : summary),
    presetProblems: [],
    capsules: CAPSULES,
    displays: setup.displays.map((display) => displayStatus(setup, display)),
    kept: setup.kept,
  };
}

export function applyBarRequest(setup: FakeBarSettings, request: BarSettingsRequest): FakeBarSettings {
  let next = { ...setup };
  if (request.enabled !== undefined) next.enabled = request.enabled;
  if (request.layoutNotice) next.layoutNotice = request.layoutNotice;
  if (request.forget) next.kept = next.kept.filter((id) => id !== request.forget);
  const change = (id: string, edit: (display: FakeDisplay) => FakeDisplay) => {
    next = { ...next, displays: next.displays.map((display) => display.id === id ? edit(display) : display) };
  };
  if (request.display) {
    const { id, preset, position, widgets, resetWidgets } = request.display;
    change(id, (display) => {
      let edited = { ...display };
      if (preset === "") edited = { ...edited, own: undefined };
      else if (preset !== undefined) edited = { ...edited, own: { preset } };
      if (position !== undefined) edited = { ...edited, own: { preset: edited.own?.preset ?? chosen(next, edited).style.summary.id, position } };
      if (widgets) edited = { ...edited, widgets };
      if (resetWidgets) edited = { ...edited, widgets: undefined };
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
    handler: (request: BarSettingsRequest = {}): BarSettingsStatus => {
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
