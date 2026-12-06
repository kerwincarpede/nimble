import type { Rect } from "../map/layout";
import type { ZoneReferenceWindow } from "./api";
import { proportion, type Axis, type SnapEdge } from "./edits";
import { MIN_ZONE, ZONE_SCALE, type Zone } from "./presets";

export function windowEdges(windows: ZoneReferenceWindow[], area: Rect): SnapEdge[] {
  return windows.flatMap(({ app, frame }) => {
    const x = (value: number) => proportion(value - area.x, area.width);
    const y = (value: number) => proportion(value - area.y, area.height);
    const edges: SnapEdge[] = [
      { axis: "x", at: x(frame.x), label: `Lined up with ${app}’s left edge` },
      { axis: "x", at: x(frame.x + frame.width), label: `Lined up with ${app}’s right edge` },
      { axis: "y", at: y(frame.y), label: `Lined up with ${app}’s top edge` },
      { axis: "y", at: y(frame.y + frame.height), label: `Lined up with ${app}’s bottom edge` },
    ];
    return edges.filter(({ at }) => at >= MIN_ZONE && at <= ZONE_SCALE - MIN_ZONE);
  });
}

const EDGE_GROUP = 400;
const CROSSING_MARGIN = 250;

function cuts(rectangles: Rect[], axis: Axis): number[] {
  const dim = axis === "x" ? "width" : "height";
  const stops = rectangles.flatMap((rect) => [rect[axis], rect[axis] + rect[dim]])
    .sort((a, b) => a - b);
  const groups: number[][] = [];
  for (const stop of stops) {
    const group = groups[groups.length - 1];
    if (group && stop - group[0] < EDGE_GROUP) group.push(stop);
    else groups.push([stop]);
  }
  const candidates = groups.map((group) => Math.round(group.reduce((sum, stop) => sum + stop, 0) / group.length));
  const usable: number[] = [0];
  for (const cut of candidates) {
    if (cut - usable[usable.length - 1] < MIN_ZONE || cut > ZONE_SCALE - MIN_ZONE) continue;
    if (rectangles.some((rect) => rect[axis] < cut - CROSSING_MARGIN && rect[axis] + rect[dim] > cut + CROSSING_MARGIN)) continue;
    usable.push(cut);
  }
  usable.push(ZONE_SCALE);
  return usable;
}

export function fromWindows(windows: ZoneReferenceWindow[], area: Rect, id: () => string): Zone[] {
  const clipped = windows.flatMap(({ frame }) => {
    const at = (value: number, axis: Axis) => Math.max(0, Math.min(ZONE_SCALE,
      proportion(value - area[axis], axis === "x" ? area.width : area.height),
    ));
    const x = at(frame.x, "x");
    const y = at(frame.y, "y");
    const width = at(frame.x + frame.width, "x") - x;
    const height = at(frame.y + frame.height, "y") - y;
    return width > 0 && height > 0 ? [{ x, y, width, height }] : [];
  });
  if (!clipped.length) return [];
  const columns = cuts(clipped, "x");
  const result: Rect[] = [];
  for (let i = 1; i < columns.length; i += 1) {
    const x = columns[i - 1];
    const right = columns[i];
    const column = clipped.filter((rect) => {
      const centre = rect.x + rect.width / 2;
      return centre >= x && centre < right;
    });
    const rows = cuts(column, "y");
    for (let j = 1; j < rows.length; j += 1) {
      const y = rows[j - 1];
      result.push({ x, y, width: right - x, height: rows[j] - y });
    }
  }
  return result.sort((a, b) => b.width * b.height - a.width * a.height)
    .map((frame) => ({ id: id(), ...frame }));
}
