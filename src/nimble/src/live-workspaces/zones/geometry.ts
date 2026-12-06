import type { Rect } from "../map/layout";
import { bounded, type DisplayInfo, type Gaps } from "../tiling";
import { MIN_ZONE, ZONE_SCALE, type Zone } from "./presets";

export const WARN_SIZE = 560;

export interface ZoneGeometry {
  screen: Rect;
  available: Rect;
  area: Rect;
  gapX: number;
  gapY: number;
}

const DEFAULT_AREA: Rect = { x: 0, y: 0, width: 1600, height: 900 };

export function zoneGeometry(display: DisplayInfo | undefined, gaps: Gaps, wholeDisplay?: Rect): ZoneGeometry {
  const work = display?.workArea ?? DEFAULT_AREA;
  const screen = wholeDisplay ?? { ...work, height: work.height + (display?.systemBottomInset ?? 0) };
  const free = display?.availableArea ?? work;
  const [top, bottom] = bounded(gaps.top, gaps.bottom, free.height);
  const [left, right] = bounded(gaps.left, gaps.right, free.width);
  const area = {
    x: free.x + left, y: free.y + top,
    width: Math.max(0, free.width - left - right), height: Math.max(0, free.height - top - bottom),
  };
  const gap = (requested: number, span: number) => Math.min(requested, Math.max(0, Math.floor(span * MIN_ZONE / ZONE_SCALE) - 1));
  return { screen, available: free, area, gapX: gap(gaps.horizontal, area.width), gapY: gap(gaps.vertical, area.height) };
}

export function project(offset: number, span: number): number {
  return Math.round(offset * span / ZONE_SCALE);
}

export function zoneFrame(zone: Zone, { area, gapX, gapY }: ZoneGeometry): Rect {
  const right = zone.x + zone.width;
  const bottom = zone.y + zone.height;
  const leftPx = project(zone.x, area.width) + (zone.x > 0 ? Math.ceil(gapX / 2) : 0);
  const topPx = project(zone.y, area.height) + (zone.y > 0 ? Math.ceil(gapY / 2) : 0);
  const rightPx = project(right, area.width) - (right < ZONE_SCALE ? Math.floor(gapX / 2) : 0);
  const bottomPx = project(bottom, area.height) - (bottom < ZONE_SCALE ? Math.floor(gapY / 2) : 0);
  return { x: area.x + leftPx, y: area.y + topPx, width: rightPx - leftPx, height: bottomPx - topPx };
}

export function transpose({ x, y, width, height, ...rest }: Zone): Zone {
  return { ...rest, x: y, y: x, width: height, height: width };
}

export function isPortrait(display: DisplayInfo | undefined): boolean {
  const work = display?.workArea;
  return !!work && work.height > work.width;
}

export function positionStyle(frame: Rect, screen: Rect) {
  const width = Math.max(1, screen.width);
  const height = Math.max(1, screen.height);
  return {
    left: `${(frame.x - screen.x) * 100 / width}%`, top: `${(frame.y - screen.y) * 100 / height}%`,
    width: `${frame.width * 100 / width}%`, height: `${frame.height * 100 / height}%`,
  };
}
