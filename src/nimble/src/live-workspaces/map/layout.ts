import type { BarPreview } from "../../bar/api";
import type { WorkspaceLayout } from "../api";
import type { Displays } from "../presentation";
import { groupsFor, stripWindows, WINDOWS_IN_MAIN, type Scrolling } from "../scrolling";
import { DEFAULT_ACCORDION, effectiveGaps, ruleFor, type DisplayInfo, type Gaps, type TilingSettings } from "../tiling";
import { isPortrait, transpose, zoneFrame, zoneGeometry } from "../zones/geometry";
import type { ZoneLayout } from "../zones/presets";
import { spacedGaps } from "../zones/spacing";

export interface Rect { x: number; y: number; width: number; height: number }

export interface Size { width: number; height: number }

export const MAX_DRAWN = 6;
export const BAR_POINTS = 34;
export const AWAY_SIZE: Size = { width: 1920 * 0.6, height: 1080 * 0.6 };

const SHADOW_BELOW = 24;
const BOARD_PADDING = 40;
const MIN_HEIGHT = 96;
const MAX_HEIGHT = 280;
const SHORT_PAGE = 620;

export function displaySize({ workArea, systemBottomInset = 0 }: Displays[number]): Size {
  return { width: Math.max(1, workArea.width), height: Math.max(1, workArea.height + systemBottomInset) };
}

/** The strip of its display a bar keeps tiled windows out of, in points from the display's top-left. */
export function barRoom({ frame: [x, y, width, height], display }: BarPreview, size: Size): Rect {
  switch (display.layout) {
    case "rail-left":
    case "rail-right":
      return { x, y: 0, width, height: size.height };
    case "bottom": {
      const row = Math.max(0, height - SHADOW_BELOW);
      return { x: 0, y: size.height - row, width: size.width, height: row };
    }
    case "notch-tab":
      return display.notchHeight > 0 ? { x, y, width, height: 0 } : { x, y: 0, width, height };
    case "full":
      return { x: 0, y: 0, width: size.width, height: y + height };
    default:
      return { x: 0, y: 0, width: size.width, height: y + Math.max(0, height - SHADOW_BELOW) };
  }
}

const MIN_BAR_PIXELS = 10;
const MAX_MAGNIFY = 4;

function thickness(bar: BarPreview, size: Size): number {
  const room = barRoom(bar, size);
  return bar.display.layout === "rail-left" || bar.display.layout === "rail-right" ? room.width : room.height;
}

/** How much thicker to draw a display's bars so the thinnest is still `MIN_BAR_PIXELS` tall at `scale`. */
export function barMagnify(bars: BarPreview[], size: Size, scale: number): number {
  const thinnest = Math.min(...bars.map((bar) => thickness(bar, size)).filter((value) => value > 0));
  if (!Number.isFinite(thinnest) || scale <= 0) return 1;
  return Math.min(MAX_MAGNIFY, Math.max(1, MIN_BAR_PIXELS / (thinnest * scale)));
}

/** The part of a display left for tiled windows: what the tiler reports, or else what the display's bars leave, `magnify` times as thick. */
export function freeArea(display: Displays[number], bars: BarPreview[] | null, magnify = 1): Rect {
  const { workArea, availableArea } = display;
  if (availableArea) return { x: availableArea.x - workArea.x, y: availableArea.y - workArea.y, width: availableArea.width, height: availableArea.height };
  const size = { width: workArea.width, height: workArea.height };
  let [left, top, right, bottom] = [0, 0, 0, 0];
  for (const bar of bars ?? []) {
    const room = barRoom(bar, size);
    if (!room.width || !room.height) continue;
    if (bar.display.layout === "rail-left") left = Math.max(left, (room.x + room.width) * magnify);
    else if (bar.display.layout === "rail-right") right = Math.max(right, (size.width - room.x) * magnify);
    else if (bar.display.layout === "bottom") bottom = Math.max(bottom, room.height * magnify);
    else top = Math.max(top, (room.y + room.height) * magnify);
  }
  return { x: left, y: top, width: Math.max(1, size.width - left - right), height: Math.max(1, size.height - top - bottom) };
}

export function inOrder(displays: Displays): Displays {
  return [...displays].sort((a, b) => a.workArea.x - b.workArea.x || a.workArea.y - b.workArea.y);
}

/** Sizes the drawn displays to the board's width and part of the page, and no taller than `limit` so the page below still fits. */
export function fitDisplays(sizes: Size[], board: number, page: number, limit = Infinity): { gap: number; widths: number[]; room: number; height: number } {
  const gap = Math.max(12, Math.min(52, board * 0.035));
  if (!sizes.length) return { gap, widths: [], room: 0, height: 0 };
  const width = Math.max(1, board - BOARD_PADDING - gap * (sizes.length - 1));
  const height = Math.max(MIN_HEIGHT, Math.min(MAX_HEIGHT, limit, page * (page < SHORT_PAGE ? 0.2 : 0.24)));
  const total = sizes.reduce((sum, size) => sum + size.width, 0);
  const tallest = Math.max(...sizes.map((size) => size.height));
  const scale = Math.min(width * (sizes.length > 1 ? 0.94 : 0.86) / total, height / tallest);
  return { gap, widths: sizes.map((size) => Math.floor(size.width * scale)), room: Math.floor(width / sizes.length), height: Math.floor(tallest * scale) };
}

const FLOATING = [
  { x: 0.04, y: 0.08, width: 0.5, height: 0.56 },
  { x: 0.3, y: 0.38, width: 0.46, height: 0.54 },
  { x: 0.6, y: 0.04, width: 0.36, height: 0.44 },
  { x: 0.16, y: 0.5, width: 0.4, height: 0.44 },
];

export function windowFrames(area: Size, layout: Exclude<WorkspaceLayout, "scrolling" | "zones">, gaps: Gaps, offset: number, windows: number): Rect[] {
  const count = Math.max(0, Math.min(windows, MAX_DRAWN));
  if (!count) return [];
  const inner = {
    x: gaps.left, y: gaps.top,
    width: Math.max(0, area.width - gaps.left - gaps.right), height: Math.max(0, area.height - gaps.top - gaps.bottom),
  };
  const percent = ({ x, y, width, height }: Rect): Rect => ({
    x: x * 100 / area.width, y: y * 100 / area.height, width: width * 100 / area.width, height: height * 100 / area.height,
  });
  if (layout === "float") {
    return FLOATING.slice(0, count).map(({ x, y, width, height }) => percent({
      x: inner.x + x * inner.width, y: inner.y + y * inner.height, width: width * inner.width, height: height * inner.height,
    }));
  }
  if (layout === "accordion") {
    const step = Math.min(offset, inner.width / 8);
    return Array.from({ length: count }, (_, index) => percent({ ...inner, x: inner.x + index * step, width: inner.width - (count - 1) * step }));
  }
  if (count === 1) return [percent(inner)];
  const rest = count - 1;
  if (area.height > area.width) {
    const half = Math.max(0, (inner.height - gaps.vertical) / 2);
    const each = Math.max(0, (inner.width - gaps.horizontal * (rest - 1)) / rest);
    return [{ ...inner, height: half }, ...Array.from({ length: rest }, (_, index) => ({
      x: inner.x + index * (each + gaps.horizontal), y: inner.y + half + gaps.vertical, width: each, height: half,
    }))].map(percent);
  }
  const half = Math.max(0, (inner.width - gaps.horizontal) / 2);
  const each = Math.max(0, (inner.height - gaps.vertical * (rest - 1)) / rest);
  return [{ ...inner, width: half }, ...Array.from({ length: rest }, (_, index) => ({
    x: inner.x + half + gaps.horizontal, y: inner.y + index * (each + gaps.vertical), width: half, height: each,
  }))].map(percent);
}

export function besideDisplay(display: DisplayInfo | undefined, displays: DisplayInfo[]): { before: boolean; after: boolean } {
  const area = display?.workArea;
  if (!area) return { before: false, after: false };
  const portrait = isPortrait(display);
  const neighbour = (direction: 1 | -1) => {
    const next = portrait ? { ...area, y: area.y + direction * area.height } : { ...area, x: area.x + direction * area.width };
    return displays.some(({ id, workArea: other }) => id !== display.id && !!other
      && other.x < next.x + next.width && next.x < other.x + other.width && other.y < next.y + next.height && next.y < other.y + other.height);
  };
  return { before: neighbour(-1), after: neighbour(1) };
}

export interface StripFrame { window: number; main: boolean; frame: Rect }

export function scrollingFrames({ area, scrolling, gaps, windows, centred, ...beside }: {
  area: Size;
  scrolling: Scrolling;
  gaps: Gaps;
  windows: number;
  centred?: number;
  before: boolean;
  after: boolean;
}): StripFrame[] {
  const each = WINDOWS_IN_MAIN[scrolling.zones];
  const groups = groupsFor(windows, scrolling.zones);
  const centre = centred === undefined ? Number(groups > 2) : Math.min(Math.floor(centred / each), groups - 1);
  const shown = stripWindows({ area, gaps, scrolling, windows, centre, ...beside }).filter(({ hidden }) => !hidden);
  return [...shown.filter(({ distance }) => distance !== 0), ...shown.filter(({ distance }) => distance === 0)].map(({ window, x, y, width, height }) => ({
    window,
    main: window === (centred ?? centre * each),
    frame: { x: x * 100 / area.width, y: y * 100 / area.height, width: width * 100 / area.width, height: height * 100 / area.height },
  }));
}

export function accordionOffset(tiling: TilingSettings | null): number {
  return tiling?.accordionPadding ?? DEFAULT_ACCORDION;
}

export function displayLayout(tiling: TilingSettings | null, display: DisplayInfo | undefined, displays: DisplayInfo[]): { layout: WorkspaceLayout; own: boolean } {
  const rules = tiling?.displays ?? [];
  const rule = display ? rules[ruleFor(rules, display, displays)] : undefined;
  return { layout: rule?.layout ?? tiling?.layout ?? "tiles", own: rule?.layout !== undefined };
}

export function mapZones(layout: ZoneLayout, display: DisplayInfo, settings: TilingSettings | null, displays: DisplayInfo[]): { id: string; frame: Rect }[] {
  const geometry = zoneGeometry(display, spacedGaps(effectiveGaps(settings ?? {}, display, displays), layout.spacing));
  const { available } = geometry;
  const sx = 100 / Math.max(1, available.width);
  const sy = 100 / Math.max(1, available.height);
  const portrait = isPortrait(display);
  return layout.zones.map((zone) => {
    const frame = zoneFrame(portrait ? transpose(zone) : zone, geometry);
    return {
      id: zone.id,
      frame: { x: (frame.x - available.x) * sx, y: (frame.y - available.y) * sy, width: frame.width * sx, height: frame.height * sy },
    };
  });
}
