export interface NotchOutline {
  width: number;
  height: number;
  corner: number;
  flare: number;
}

const ARC = 0.4477;

export function notchPath(canvasWidth: number, outline: NotchOutline, rise = 0): string {
  const { width, height } = outline;
  const corner = Math.min(outline.corner, width / 2, height);
  const flare = Math.min(outline.flare, height - corner);
  const left = (canvasWidth - width) / 2;
  const right = left + width;
  const bottom = rise + height;
  const at = (...points: number[]) => points.map((point) => +point.toFixed(2)).join(" ");
  return `path("${[
    `M${at(left - flare, 0)}`,
    `L${at(left - flare, rise)}`,
    `C${at(left - flare * ARC, rise, left, rise + flare * ARC, left, rise + flare)}`,
    `L${at(left, bottom - corner)}`,
    `C${at(left, bottom - corner * ARC, left + corner * ARC, bottom, left + corner, bottom)}`,
    `L${at(right - corner, bottom)}`,
    `C${at(right - corner * ARC, bottom, right, bottom - corner * ARC, right, bottom - corner)}`,
    `L${at(right, rise + flare)}`,
    `C${at(right, rise + flare * ARC, right + flare * ARC, rise, right + flare, rise)}`,
    `L${at(right + flare, 0)}`,
    "Z",
  ].join(" ")}")`;
}

export type IslandSide = "top" | "bottom" | "left" | "right";

export interface IslandRow {
  side: IslandSide;
  start: number;
  end: number;
  edge: number;
  thickness: number;
  radius: number;
  flare: number;
}

export interface IslandBody {
  start: number;
  end: number;
  depth: number;
}

export interface IslandCorners {
  row: number;
  open: number;
  fillet: number;
}

export interface IslandOutline {
  fill: string;
  rim: string;
  box: { x: number; y: number; width: number; height: number };
  corner: number;
}

const K = 1 - ARC;
const OPENS_BY = 160;

export function islandPath(
  row: IslandRow,
  body: IslandBody,
  corners: IslandCorners,
  local = false,
  seenFrom?: readonly [number, number],
  needRim = true,
): IslandOutline {
  const t = row.thickness;
  const f = row.flare;
  const depth = Math.max(0, body.depth);
  const shut = depth <= 0;
  const left = shut ? row.start : Math.min(row.start, body.start);
  const right = shut ? row.end : Math.max(row.end, body.end);
  const bottom = t + depth;
  const rt = f > 0 ? 0 : Math.min(row.radius, t / 2, (right - left) / 2);
  const edgeCorner = Math.min(corners.row, f > 0 ? t - 1 : t - rt, (right - left) / 2);
  const middle = (left + right) / 2;
  const b0 = shut ? middle : Math.max(left, Math.min(body.start, right));
  const b1 = shut ? middle : Math.max(b0, Math.min(body.end, right));
  const stepL = b0 - left;
  const stepR = right - b1;
  const aL = Math.min(edgeCorner, shut ? Infinity : stepL / 2);
  const aR = Math.min(edgeCorner, shut ? Infinity : stepR / 2);
  const flL = Math.min(corners.fillet, Math.max(0, stepL - aL), depth / 2);
  const flR = Math.min(corners.fillet, Math.max(0, stepR - aR), depth / 2);
  const grown = corners.row + (corners.open - corners.row) * Math.min(1, depth / OPENS_BY);
  const halfB = (b1 - b0) / 2;
  const bL = Math.max(0, Math.min(grown, halfB, depth - flL));
  const bR = Math.max(0, Math.min(grown, halfB, depth - flR));
  const side = row.side;
  const edge = row.edge;
  const x0 = side === "top" || side === "bottom" ? left - f : edge;
  const y0 = side === "top" || side === "bottom" ? edge : left - f;
  const x1 = side === "top" || side === "bottom" ? right + f : side === "left" ? edge + bottom : edge - bottom;
  const y1 = side === "top" ? edge + bottom : side === "bottom" ? edge - bottom : right + f;
  const box = { x: Math.min(x0, x1), y: Math.min(y0, y1), width: Math.abs(x1 - x0), height: Math.abs(y1 - y0) };
  const ox = local ? box.x : 0;
  const oy = local ? box.y : 0;
  const sx = seenFrom ? seenFrom[0] : 0;
  const sy = seenFrom ? seenFrom[1] : 0;
  const hasShift = seenFrom !== undefined;

  const at = (u: number, v: number): string => {
    let px: number;
    let py: number;
    if (side === "top") {
      px = u;
      py = edge + v;
    } else if (side === "bottom") {
      px = u;
      py = edge - v;
    } else if (side === "left") {
      px = edge + v;
      py = u;
    } else {
      px = edge - v;
      py = u;
    }
    const rx = +(px - ox).toFixed(2);
    const ry = +(py - oy).toFixed(2);
    if (hasShift) return `${+(rx - sx).toFixed(2)} ${+(ry - sy).toFixed(2)}`;
    return `${rx} ${ry}`;
  };

  const turn = (fu: number, fv: number, cu: number, cv: number, tu: number, tv: number): string =>
    `C${at(fu + (cu - fu) * K, fv + (cv - fv) * K)} ${at(tu + (cu - tu) * K, tv + (cv - tv) * K)} ${at(tu, tv)}`;

  const sides =
    `L${at(right, t - aR)} ${turn(right, t - aR, right, t, right - aR, t)} `
    + `L${at(b1 + flR, t)} ${turn(b1 + flR, t, b1, t, b1, t + flR)} `
    + `L${at(b1, bottom - bR)} ${turn(b1, bottom - bR, b1, bottom, b1 - bR, bottom)} `
    + `L${at(b0 + bL, bottom)} ${turn(b0 + bL, bottom, b0, bottom, b0, bottom - bL)} `
    + `L${at(b0, t + flL)} ${turn(b0, t + flL, b0, t, b0 - flL, t)} `
    + `L${at(left + aL, t)} ${turn(left + aL, t, left, t, left, t - aL)}`;

  if (f > 0) {
    const bodySegment = `${sides} L${at(left, f)}`;
    const fill = `M${at(left - f, 0)} L${at(right + f, 0)} ${turn(right + f, 0, right, 0, right, f)} ${bodySegment} ${turn(left, f, left, 0, left - f, 0)} Z`;
    const rim = needRim ? `M${at(right, f)} ${bodySegment}` : "";
    return { fill, rim, box, corner: Math.min(bL, bR) };
  }
  const fill = `M${at(left + rt, 0)} L${at(right - rt, 0)} ${turn(right - rt, 0, right, 0, right, rt)} ${sides} L${at(left, rt)} ${turn(left, rt, left, 0, left + rt, 0)} Z`;
  return { fill, rim: needRim ? fill : "", box, corner: Math.min(bL, bR) };
}

export function islandBody(row: Pick<IslandRow, "start" | "end">, span: { start: number; end: number }, snap: number): { start: number; end: number } {
  return {
    start: span.start - row.start < snap ? Math.min(span.start, row.start) : span.start,
    end: row.end - span.end < snap ? Math.max(span.end, row.end) : span.end,
  };
}
