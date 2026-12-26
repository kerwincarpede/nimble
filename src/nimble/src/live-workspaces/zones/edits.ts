import { number } from "../../app/format";
import { project, zoneFrame, type ZoneGeometry } from "./geometry";
import { MIN_ZONE, ZONE_SCALE, type Zone } from "./presets";

export type Axis = "x" | "y";
export type Arrow = "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown";

const SNAPS = [
  { at: 2500, label: "1/4" }, { at: 3333, label: "1/3" }, { at: 5000, label: "1/2" },
  { at: 6667, label: "2/3" }, { at: 7500, label: "3/4" },
];

const dimension = (axis: Axis) => axis === "x" ? "width" : "height";
const crossAxis = (axis: Axis) => axis === "x" ? "y" : "x";
const end = (zone: Zone, axis: Axis) => zone[axis] + zone[dimension(axis)];

export interface Divider {
  id: string;
  axis: Axis;
  at: number;
  from: number;
  to: number;
  before: string[];
  after: string[];
  min: number;
  max: number;
}

export interface SnapEdge {
  axis: Axis;
  at: number;
  label: string;
}

export function proportion(points: number, span: number): number {
  return span > 0 ? Math.round(points * ZONE_SCALE / span) : 0;
}

export function dividers(zones: Zone[]): Divider[] {
  const lines: Divider[] = [];
  for (const axis of ["x", "y"] as const) {
    const across = crossAxis(axis);
    const stops = new Set(zones.map((zone) => end(zone, axis)).filter((at) => at < ZONE_SCALE));
    for (const at of stops) {
      const onLine = zones.filter((zone) => zone[axis] === at || end(zone, axis) === at)
        .sort((a, b) => a[across] - b[across]);
      const runs: { from: number; to: number; zones: Zone[] }[] = [];
      for (const zone of onLine) {
        const run = runs[runs.length - 1];
        if (run && zone[across] <= run.to) {
          run.to = Math.max(run.to, end(zone, across));
          run.zones.push(zone);
        } else {
          runs.push({ from: zone[across], to: end(zone, across), zones: [zone] });
        }
      }
      for (const run of runs) {
        const before = run.zones.filter((zone) => end(zone, axis) === at);
        const after = run.zones.filter((zone) => zone[axis] === at);
        if (!before.length || !after.length) continue;
        const a = before.map(({ id }) => id).sort();
        const b = after.map(({ id }) => id).sort();
        lines.push({
          id: JSON.stringify([axis, a, b]), axis, at, from: run.from, to: run.to, before: a, after: b,
          min: Math.max(...before.map((zone) => zone[axis] + MIN_ZONE)),
          max: Math.min(...after.map((zone) => end(zone, axis) - MIN_ZONE)),
        });
      }
    }
  }
  return lines;
}

export function dividerLabel(at: number): string {
  return SNAPS.find((snap) => snap.at === at)?.label ?? `${number(at / 100, { maximumFractionDigits: 1 })}%`;
}

export function shortenMove(line: Divider, at: number): number {
  return Math.max(line.min, Math.min(line.max, at));
}

export function snapDivider(line: Divider, at: number, span: number, edges: SnapEdge[], freely: boolean): { at: number; label?: string } {
  if (!freely) {
    const inside = (snap: { at: number }) => snap.at >= line.min && snap.at <= line.max;
    const window = edges.filter((edge) => edge.axis === line.axis && inside(edge))
      .sort((a, b) => Math.abs(a.at - at) - Math.abs(b.at - at))[0];
    if (window && Math.abs(project(window.at - at, span)) <= 10) return { at: window.at, label: window.label };
    const snap = SNAPS.find((candidate) => inside(candidate) && Math.abs(candidate.at - at) <= 140);
    if (snap) return { at: snap.at };
  }
  return { at: shortenMove(line, at) };
}

export function stepDivider(line: Divider, span: number, direction: -1 | 1, shift: boolean, alt: boolean): number {
  if (!alt) {
    const points = project(line.at, span) + direction * (shift ? 10 : 1);
    return shortenMove(line, proportion(points, span));
  }
  const ordered = direction > 0 ? SNAPS : [...SNAPS].reverse();
  return ordered.find(({ at }) => (at - line.at) * direction > 0 && at >= line.min && at <= line.max)?.at ?? line.at;
}

export function moveDivider(zones: Zone[], line: Divider, raw: number): Zone[] {
  const at = shortenMove(line, raw);
  if (line.at === at) return zones;
  const axis = line.axis;
  const size = dimension(axis);
  return zones.map((zone) => {
    if (line.before.includes(zone.id)) return { ...zone, [size]: at - zone[axis] };
    if (line.after.includes(zone.id)) return { ...zone, [axis]: at, [size]: end(zone, axis) - at };
    return zone;
  });
}

export function setZoneSize(zones: Zone[], zone: Zone, axis: Axis, size: number, geometry: ZoneGeometry): { zones: Zone[]; constrained: boolean } {
  const dim = dimension(axis);
  const far = end(zone, axis) < ZONE_SCALE;
  const line = dividers(zones).find((line) => line.axis === axis && (far ? line.before : line.after).includes(zone.id));
  if (!line) return { zones, constrained: zoneFrame(zone, geometry)[dim] !== size };
  const gap = axis === "x" ? geometry.gapX : geometry.gapY;
  const both = (zone[axis] > 0 ? Math.ceil(gap / 2) : 0) + (end(zone, axis) < ZONE_SCALE ? Math.floor(gap / 2) : 0);
  const span = geometry.area[dim];
  const requested = far ? project(zone[axis], span) + size + both : project(end(zone, axis), span) - size - both;
  const moved = moveDivider(zones, line, proportion(requested, span));
  const next = moved.find(({ id }) => id === zone.id) ?? zone;
  return { zones: moved, constrained: zoneFrame(next, geometry)[dim] !== size };
}

export function splitZone(zones: Zone[], zone: Zone, axis: Axis, fraction: number, newId: string): Zone[] {
  const size = dimension(axis);
  const first = Math.round(zone[size] * fraction);
  const rest = zone[size] - first;
  if (first < MIN_ZONE || rest < MIN_ZONE) return zones;
  return zones.flatMap((item) => item.id === zone.id ? [
    { ...zone, [size]: first },
    { ...zone, id: newId, [axis]: zone[axis] + first, [size]: rest },
  ] : [item]);
}

export function mergeBounds(zones: Zone[], ids: string[]): Omit<Zone, "id"> | null {
  const group = zones.filter((zone) => ids.includes(zone.id));
  if (group.length < 2) return null;
  const x = Math.min(...group.map((zone) => zone.x));
  const y = Math.min(...group.map((zone) => zone.y));
  const width = Math.max(...group.map((zone) => end(zone, "x"))) - x;
  const height = Math.max(...group.map((zone) => end(zone, "y"))) - y;
  const covered = group.reduce((area, zone) => area + zone.width * zone.height, 0);
  return covered === width * height ? { x, y, width, height } : null;
}

export function mergeZones(zones: Zone[], ids: string[], keep = zones.find((zone) => ids.includes(zone.id))?.id): Zone[] {
  const frame = mergeBounds(zones, ids);
  if (!frame || !keep) return zones;
  return zones.filter((zone) => zone.id === keep || !ids.includes(zone.id))
    .map((zone) => zone.id === keep ? { ...frame, id: keep } : zone);
}

export function neighbours(zones: Zone[], id: string): Zone[] {
  return zones.filter((zone) => zone.id !== id && mergeBounds(zones, [id, zone.id]));
}

export function reorderZones(zones: Zone[], id: string, direction: -1 | 1): Zone[] {
  const index = zones.findIndex((zone) => zone.id === id);
  const other = index + direction;
  if (index < 0 || !zones[other]) return zones;
  const next = [...zones];
  [next[index], next[other]] = [next[other], next[index]];
  return next;
}

export function zoneToward(zones: Zone[], id: string, direction: Arrow): Zone | undefined {
  const from = zones.find((zone) => zone.id === id);
  if (!from) return;
  const axis = direction === "ArrowLeft" || direction === "ArrowRight" ? "x" : "y";
  const across = crossAxis(axis);
  const forward = direction === "ArrowRight" || direction === "ArrowDown";
  let best: Zone | undefined;
  let shared = 0;
  for (const zone of zones) {
    const touching = forward ? zone[axis] === end(from, axis) : end(zone, axis) === from[axis];
    const overlap = Math.min(end(zone, across), end(from, across)) - Math.max(zone[across], from[across]);
    if (touching && overlap > shared) {
      shared = overlap;
      best = zone;
    }
  }
  return best;
}

export interface Point {
  x: number;
  y: number;
}

export interface Slice {
  zone: Zone;
  axis: Axis;
  at: number;
  fraction: number;
}

const SLICE_SNAP = 150;

export function zoneAt(zones: Zone[], point: Point): Zone | undefined {
  return zones.find((zone) => point.x >= zone.x && point.x <= end(zone, "x") && point.y >= zone.y && point.y <= end(zone, "y"));
}

export function sliceAxis(zone: Zone, geometry: ZoneGeometry, flip: boolean): Axis {
  const frame = zoneFrame(zone, geometry);
  const wide = frame.width >= frame.height;
  return wide !== flip ? "x" : "y";
}

export function sliceAt(zones: Zone[], zone: Zone, axis: Axis, position: number | null, freely: boolean): Slice | null {
  const length = zone[dimension(axis)];
  const low = zone[axis] + MIN_ZONE;
  const high = end(zone, axis) - MIN_ZONE;
  if (low > high) return null;
  const centre = zone[axis] + length / 2;
  let at = position ?? centre;
  if (!freely && position !== null) {
    const lines = zones.flatMap((other) => other.id === zone.id ? [] : [other[axis], end(other, axis)])
      .filter((line) => line > zone[axis] && line < end(zone, axis));
    const nearest = [centre, ...lines].reduce((best, line) => Math.abs(line - position) < Math.abs(best - position) ? line : best, centre);
    if (Math.abs(nearest - position) <= SLICE_SNAP) at = nearest;
  }
  const clamped = Math.min(high, Math.max(low, Math.round(at)));
  return { zone, axis, at: clamped, fraction: (clamped - zone[axis]) / length };
}

export function zonesWithin(zones: Zone[], from: Point, to: Point): string[] {
  const left = Math.min(from.x, to.x);
  const right = Math.max(from.x, to.x);
  const top = Math.min(from.y, to.y);
  const bottom = Math.max(from.y, to.y);
  return zones.filter((zone) => zone.x <= right && end(zone, "x") >= left && zone.y <= bottom && end(zone, "y") >= top)
    .filter((zone) => (Math.min(right, end(zone, "x")) - Math.max(left, zone.x) > 0 || left === right)
      && (Math.min(bottom, end(zone, "y")) - Math.max(top, zone.y) > 0 || top === bottom))
    .map(({ id }) => id);
}
