import type { WorkspaceLayout } from "../api";
import type { InnerGap, Side } from "../tiling";

export interface ZoneSettings {
  layout?: WorkspaceLayout;
  zoneLayout?: string;
}

export const ZONE_SCALE = 10_000;
export const MIN_ZONE = 800;

export interface Zone {
  id: string;
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface ZoneLayout {
  id: string;
  name: string;
  zones: Zone[];
  spacing?: ZoneSpacing;
}

export interface ZoneSpacing {
  inner?: InnerGap;
  outer?: Partial<Record<Side, number>>;
}

function columns(id: string, name: string, boundaries: number[], order: number[]): ZoneLayout {
  return {
    id,
    name,
    zones: order.map((column) => ({
      id: `${id}-${column + 1}`,
      x: boundaries[column],
      y: 0,
      width: boundaries[column + 1] - boundaries[column],
      height: ZONE_SCALE,
    })),
  };
}

export const WHOLE = columns("whole", "Whole display", [0, ZONE_SCALE], [0]);
export const HALVES = columns("halves", "Halves", [0, 5000, ZONE_SCALE], [0, 1]);
export const PRESETS = [
  WHOLE,
  HALVES,
  columns("thirds", "Thirds", [0, 3333, 6667, ZONE_SCALE], [0, 1, 2]),
  columns("main-and-sides", "Main and sides", [0, 2500, 7500, ZONE_SCALE], [1, 0, 2]),
];
