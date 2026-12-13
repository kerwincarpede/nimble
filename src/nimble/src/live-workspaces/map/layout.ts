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
export const NOTCHED_BAR_POINTS = 38;
export const AWAY_SIZE: Size = { width: 1920 * 0.6, height: 1080 * 0.6 };

const BOARD_PADDING = 40;
const MIN_HEIGHT = 96;
const MAX_HEIGHT = 280;
const SHORT_PAGE = 620;

export function displaySize({ workArea, systemBottomInset = 0 }: Displays[number]): Size {
  return { width: Math.max(1, workArea.width), height: Math.max(1, workArea.height + systemBottomInset) };
}

export function freeArea(display: Displays[number], barOn: boolean): Rect {
  const { workArea, availableArea } = display;
  if (availableArea) return { x: availableArea.x - workArea.x, y: availableArea.y - workArea.y, width: availableArea.width, height: availableArea.height };
  const top = barOn ? BAR_POINTS : 0;
  return { x: 0, y: top, width: workArea.width, height: Math.max(1, workArea.height - top) };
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
