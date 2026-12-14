import type { BarDisplay, BarPreview, BarSide, CapsuleZone } from "../../bar/api";
import { edgeOf } from "./miniature";

export type ShapeKind = "window" | "panel" | "cap" | "on" | "notch";

export interface ShapeRect {
  kind: ShapeKind;
  x: number;
  y: number;
  width: number;
  height: number;
  radius: number;
}

export const SHAPE_VIEW: [number, number] = [160, 70];

const [W, H] = SHAPE_VIEW;
const INSET = 3;
const FLOAT_INSET = 6;
const BLOCK = 5;
const GAP = 2.5;
const PAD = 2.5;
const MAX_BLOCKS = 4;
const CAPSULE = 8;
const WINDOW_GAP = 4;

interface Zones {
  start: string[];
  centre: string[];
  end: string[];
}

interface Local {
  kind: ShapeKind;
  along: number;
  across: number;
  length: number;
  thick: number;
  radius: number;
}

function thicknessOf(points: number): number {
  return Math.min(10, Math.max(7, 7 + (points - 28) * 0.12));
}

const NIMBLE_ZONE: Record<string, CapsuleZone> = { frontApp: "start", ai: "start", workspaces: "centre" };

function nimbleZones(display: BarDisplay): Zones {
  const zones: Zones = { start: [], centre: [], end: [] };
  for (const widget of display.widgets.filter(({ enabled }) => enabled)) zones[widget.zone ?? NIMBLE_ZONE[widget.id] ?? "end"].push(widget.id);
  return zones;
}

function blocks(ids: string[], from: number, across: number, thick: number, round: boolean): Local[] {
  const shown = ids.slice(0, MAX_BLOCKS);
  return shown.map((id, index) => ({
    kind: id === "workspaces" ? "on" : "cap",
    along: from + index * (BLOCK + GAP),
    across,
    length: BLOCK,
    thick,
    radius: round ? thick / 2 : 1.2,
  }));
}

function run(count: number): number {
  const shown = Math.min(count, MAX_BLOCKS);
  return shown ? shown * BLOCK + (shown - 1) * GAP : 0;
}

function inPanel(zones: Zones, from: number, to: number, across: number, thick: number, round: boolean, gap?: [number, number]): Local[] {
  const inner = thick - PAD * 2;
  const centreFrom = gap ? gap[1] + PAD : (from + to - run(zones.centre.length)) / 2;
  return [
    ...blocks(zones.start, from + PAD, across + PAD, inner, round),
    ...blocks(zones.centre, centreFrom, across + PAD, inner, round),
    ...blocks(zones.end, to - PAD - run(zones.end.length), across + PAD, inner, round),
  ];
}

function group(ids: string[], from: number, across: number, thick: number): Local[] {
  const length = run(ids.length) + PAD * 2;
  return [{ kind: "panel", along: from, across, length, thick, radius: thick / 2 }, ...blocks(ids, from + PAD, across + PAD, thick - PAD * 2, true)];
}

function notchSpan(display: BarDisplay, size: [number, number]): [number, number] | null {
  if (!(display.notchWidth > 0 && display.notchHeight > 0)) return null;
  const width = Math.max(14, display.notchWidth / size[0] * W);
  const centre = W / 2 + display.notchOffset / size[0] * W;
  return [centre - width / 2, centre + width / 2];
}

function shaped(display: BarDisplay, size: [number, number], side: BarSide, notched: boolean): Local[] {
  const shape = display.shape!;
  const length = side === "top" || side === "bottom" ? W : H;
  const thick = thicknessOf(shape.thickness);
  const zones: Zones = { start: shape.start, centre: shape.centre, end: shape.end };
  const notch = notched && side === "top" ? notchSpan(display, size) : null;
  const inset = shape.margin > 0 ? INSET : 0;
  const round = shape.radius >= shape.thickness / 2 - 1;
  if (shape.length === "full") {
    return [{ kind: "panel", along: 0, across: 0, length, thick, radius: 0 }, ...inPanel(zones, 0, length, 0, thick, false)];
  }
  if (shape.length === "floating") {
    const radius = Math.min(thick / 2, shape.radius / shape.thickness * thick);
    const ends = Math.max(inset, FLOAT_INSET);
    return [{ kind: "panel", along: ends, across: inset, length: length - ends * 2, thick, radius }, ...inPanel(zones, ends, length - ends, inset, thick, round)];
  }
  if (shape.length === "islands") {
    const parts: Local[] = [];
    if (zones.start.length) parts.push(...group(zones.start, inset, inset, thick));
    if (zones.centre.length) parts.push(...group(zones.centre, (length - run(zones.centre.length) - PAD * 2) / 2, inset, thick));
    if (zones.end.length) parts.push(...group(zones.end, length - inset - run(zones.end.length) - PAD * 2, inset, thick));
    return parts;
  }
  const all = [...zones.start, ...zones.centre, ...zones.end];
  if (notch) {
    const left = [...zones.start, ...zones.centre];
    const from = notch[0] - run(left.length) - PAD * 2;
    const to = notch[1] + run(zones.end.length) + PAD * 2;
    return [{ kind: "panel", along: from, across: inset, length: to - from, thick, radius: thick / 2 },
      ...blocks(left, from + PAD, inset + PAD, thick - PAD * 2, true), ...blocks(zones.end, notch[1] + PAD, inset + PAD, thick - PAD * 2, true)];
  }
  const span = run(all.length) + PAD * 2;
  const from = shape.align === "start" ? inset : shape.align === "end" ? length - inset - span : (length - span) / 2;
  return group(all, from, inset, thick);
}

function nimble(display: BarDisplay, size: [number, number], bar: BarPreview, side: BarSide): Local[] {
  const zones = nimbleZones(display);
  const thick = CAPSULE;
  const capsules = (ids: string[], from: number, step: 1 | -1, across: number) => ids.slice(0, MAX_BLOCKS)
    .map((_, index): Local => ({ kind: "cap", along: step > 0 ? from + index * (BLOCK + 4 + GAP) : from - (index + 1) * (BLOCK + 4) - index * GAP, across, length: BLOCK + 4, thick: thick - 2, radius: (thick - 2) / 2 }));
  if (display.layout === "notch-tab") {
    const width = Math.max(18, bar.frame[2] / size[0] * W);
    const from = bar.frame[0] / size[0] * W + (bar.frame[2] / size[0] * W - width) / 2;
    return [{ kind: "notch", along: from, across: 0, length: width, thick, radius: 3 },
      { kind: "on", along: from + width / 2 - BLOCK - 1, across: 2, length: BLOCK, thick: thick - 4, radius: 1.2 }];
  }
  if (side === "left" || side === "right") {
    const ids = [...zones.start, ...zones.end].slice(0, Math.floor((H - INSET * 2) / (BLOCK + 4 + GAP)));
    return ids.map((_, index): Local => ({ kind: "cap", along: INSET + index * (BLOCK + 4 + GAP), across: 1.5, length: BLOCK + 3, thick: thick - 2, radius: (thick - 2) / 2 }));
  }
  const notch = notchSpan(display, size);
  const wing = 10;
  const tab: [number, number] = notch ? [notch[0] - wing, notch[1] + wing] : [W / 2 - 13, W / 2 + 13];
  return [
    { kind: "notch", along: tab[0], across: 0, length: tab[1] - tab[0], thick, radius: 3 },
    { kind: "on", along: tab[0] + 2.5, across: 2, length: BLOCK, thick: thick - 4, radius: 1.2 },
    ...capsules(zones.start, INSET, 1, 1),
    ...capsules(zones.end, W - INSET, -1, 1),
  ];
}

function toScreen(part: Local, side: BarSide): ShapeRect {
  const { kind, along, across, length, thick, radius } = part;
  if (side === "top") return { kind, x: along, y: across, width: length, height: thick, radius };
  if (side === "bottom") return { kind, x: along, y: H - across - thick, width: length, height: thick, radius };
  if (side === "left") return { kind, x: across, y: along, width: thick, height: length, radius };
  return { kind, x: W - across - thick, y: along, width: thick, height: length, radius };
}

export function barShapes(size: [number, number], bars: BarPreview[]): ShapeRect[] {
  if (!bars.length) return [];
  const notched = bars.some(({ display }) => display.notchWidth > 0 && display.notchHeight > 0);
  const room: Record<BarSide, number> = { top: 0, bottom: 0, left: 0, right: 0 };
  const parts = bars.flatMap((bar) => {
    const side = edgeOf(bar.display);
    const local = bar.display.shape ? shaped(bar.display, size, side, notched) : nimble(bar.display, size, bar, side);
    for (const part of local) room[side] = Math.max(room[side], part.across + part.thick);
    return local.map((part) => toScreen(part, side));
  });
  const notchOf = bars.find(({ display }) => display.notchWidth > 0 && display.notchHeight > 0)?.display;
  const camera = notchOf && notchSpan(notchOf, size);
  const cameraRect: ShapeRect[] = camera && !parts.some(({ kind }) => kind === "notch")
    ? [{ kind: "notch", x: camera[0], y: 0, width: camera[1] - camera[0], height: 6, radius: 2.5 }] : [];
  if (cameraRect.length) room.top = Math.max(room.top, 6);
  const [top, bottom, left, right] = (["top", "bottom", "left", "right"] as const).map((side) => room[side] + WINDOW_GAP);
  const window: ShapeRect = { kind: "window", x: left, y: top, width: W - left - right, height: H - top - bottom, radius: 3 };
  return [window, ...parts, ...cameraRect];
}
