import type { Displays } from "../presentation";
import { effectiveGaps, innerAxes, ruleFor, type DisplayInfo, type TilingSettings } from "../tiling";

import type { ZoneLayout } from "../zones/presets";
import { isPortrait, transpose, zoneFrame, zoneGeometry } from "../zones/geometry";
import { spacedGaps } from "../zones/spacing";

export const MIN_SCALE = 0.2;
export const COMPACT_BAR = 230;
export const NUMBERS_BAR = 110;

export type { WorkspaceLayout as MapLayout } from "../api";
import type { WorkspaceLayout as MapLayout } from "../api";

export interface Rect { x: number; y: number; width: number; height: number }

export interface PlacedDisplay {
  display: Displays[number];
  rect: Rect;
  portrait: boolean;
  bar: "full" | "compact" | "numbers";
  labels: "above" | "below";
  stand: boolean;
}

/** Points to drawn pixels at 100%: a 1512-point laptop is drawn about 450 pixels wide. */
const BASE = 0.3;
export const LABEL_ROOM = 110;
export const LABEL_WIDTH = 140;
export const DRAWN_HEIGHT = 900;
const TOUCHING = 2;
export const TOUCH_GAP = 10;

type Frame = Rect & { display: Displays[number] };

function frameOf(display: Displays[number]): Frame {
  const { x, y, width, height } = display.workArea;
  return { display, x, y, width, height: height + (display.systemBottomInset ?? 0) };
}

function before(a: Rect, b: Rect, axis: "x" | "y"): boolean {
  return axis === "x" ? a.x + a.width <= b.x + TOUCHING : a.y + a.height <= b.y + TOUCHING;
}

function restsOn(upper: Rect, lower: Rect): boolean {
  return Math.abs(upper.y + upper.height - lower.y) <= TOUCHING && upper.x < lower.x + lower.width && lower.x < upper.x + upper.width;
}

export function placeDisplays(displays: Displays, room: number, roomHeight = Infinity, gap = TOUCH_GAP) {
  const frames = displays.map(frameOf).sort((a, b) => a.x - b.x || a.y - b.y);
  if (!frames.length) return { placed: [] as PlacedDisplay[], scale: 1, width: 0, height: 0, scrolls: false };
  const left = Math.min(...frames.map(({ x }) => x));
  const top = Math.min(...frames.map(({ y }) => y));
  const spanX = Math.max(...frames.map(({ x, width }) => x + width)) - left;
  const spanY = Math.max(...frames.map(({ y, height }) => y + height)) - top;
  const columns = frames.map((frame) => frames.filter((other) => before(other, frame, "x")).length);
  const above = frames.map((frame) => frames.some((other) => other !== frame && restsOn(frame, other)));
  const pushDown = frames.map((frame) => frames.reduce((sum, other, index) => sum
    + (other !== frame && before(other, frame, "y") ? gap + (above[index] ? 0 : LABEL_ROOM) : 0)
    + (above[index] && other.y <= frame.y + TOUCHING ? LABEL_ROOM : 0), 0));
  const narrowest = Math.min(...frames.map(({ width }) => width));
  const fitHeight = Math.min(...frames.map((frame, index) => {
    const fixed = pushDown[index] + (above[index] ? 0 : LABEL_ROOM);
    const drawn = frame.y - top + frame.height;
    return drawn > 0 ? Math.max(0, roomHeight - fixed) / drawn : BASE;
  }), spanY > 0 ? DRAWN_HEIGHT / spanY : BASE);
  const fitting = (inset: number) => {
    const free = Math.max(0, room - gap * Math.max(...columns) - 2 * inset);
    const fitWidth = spanX > 0 ? Math.min(BASE, free / spanX) : BASE;
    return { fitWidth, scale: Math.max(Math.min(fitWidth, fitHeight), MIN_SCALE * BASE) };
  };
  let inset = 0;
  let { fitWidth, scale } = fitting(inset);
  for (let pass = 0; pass < 3; pass += 1) {
    inset = Math.max(0, (LABEL_WIDTH - narrowest * scale) / 2);
    ({ fitWidth, scale } = fitting(inset));
  }
  const placed: PlacedDisplay[] = frames.map((frame, index) => {
    const width = frame.width * scale;
    return {
      display: frame.display,
      rect: { x: (frame.x - left) * scale + gap * columns[index] + inset, y: (frame.y - top) * scale + pushDown[index], width, height: frame.height * scale },
      portrait: frame.display.workArea.height > frame.display.workArea.width,
      bar: width < NUMBERS_BAR ? "numbers" : width < COMPACT_BAR ? "compact" : "full",
      labels: above[index] ? "above" : "below",
      stand: !above[index],
    };
  });
  return {
    placed,
    scale: scale / BASE,
    width: Math.max(...placed.map(({ rect }) => rect.x + rect.width)) + inset,
    height: Math.max(...placed.map(({ rect, labels }) => rect.y + rect.height + (labels === "below" ? LABEL_ROOM : 0))),
    scrolls: Math.min(fitWidth, fitHeight) < MIN_SCALE * BASE,
  };
}

/** Sample windows for a drawn display: three on a monitor, two on a laptop or a portrait display. Percentages of the area. */
export const MAX_DRAWN = 6;

export function sampleWindows(area: Rect, layout: Exclude<MapLayout, "zones">, gap: number, small: boolean, windows?: number): Rect[] {
  const count = windows === undefined ? (small ? 2 : 3) : Math.max(0, Math.min(windows, MAX_DRAWN));
  if (count === 0) return [];
  const g = Math.max(0, gap);
  const inner = { x: g, y: g, width: Math.max(0, area.width - g * 2), height: Math.max(0, area.height - g * 2) };
  const portrait = area.height > area.width;
  if (layout === "accordion") {
    const step = Math.min(g + 4, inner.width / 8);
    return Array.from({ length: count }, (_, index) => ({
      x: inner.x + step * index, y: inner.y, width: inner.width - step * (count - 1), height: inner.height,
    }));
  }
  if (portrait) {
    const height = (inner.height - g * (count - 1)) / count;
    return Array.from({ length: count }, (_, index) => ({ x: inner.x, y: inner.y + (height + g) * index, width: inner.width, height }));
  }
  if (count === 1) return [inner];
  const main = count === 2 ? (inner.width - g) / 2 : (inner.width - g) * 0.55;
  const side = inner.width - g - main;
  const rest = count - 1;
  const height = (inner.height - g * (rest - 1)) / rest;
  return [
    { ...inner, width: main },
    ...Array.from({ length: rest }, (_, index) => ({ x: inner.x + main + g, y: inner.y + (height + g) * index, width: side, height })),
  ];
}

/** A display's layout and gap: its own rule when it has one, else the defaults. */
export function displayLayout(tiling: TilingSettings | null, display: DisplayInfo | undefined, displays: DisplayInfo[]): { layout: MapLayout; gap: number; own: boolean } {
  const rules = tiling?.displays ?? [];
  const index = display ? ruleFor(rules, display, displays) : -1;
  const rule = index >= 0 ? rules[index] : undefined;
  const layout = rule?.layout ?? tiling?.layout ?? "tiles";
  const gap = innerAxes(rule?.inner ?? tiling?.inner).horizontal;
  return { layout, gap, own: rule?.layout !== undefined };
}


export function mapZones(layout: ZoneLayout, display: DisplayInfo, settings: TilingSettings | null, displays: DisplayInfo[], canvas: Rect): { id: string; frame: Rect }[] {
  const geometry = zoneGeometry(display, spacedGaps(effectiveGaps(settings ?? {}, display, displays), layout.spacing));
  const { available } = geometry;
  const sx = Math.max(0, canvas.width) / Math.max(1, available.width);
  const sy = Math.max(0, canvas.height) / Math.max(1, available.height);
  return layout.zones.map((zone) => {
    const frame = zoneFrame(isPortrait(display) ? transpose(zone) : zone, geometry);
    return {
      id: zone.id,
      frame: { x: (frame.x - available.x) * sx, y: (frame.y - available.y) * sy, width: frame.width * sx, height: frame.height * sy },
    };
  });
}
