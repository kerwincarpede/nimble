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

export function islandPath(row: IslandRow, body: IslandBody, corners: IslandCorners, local = false, seenFrom?: readonly [number, number]): IslandOutline {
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
  const step = [b0 - left, right - b1];
  const shoulder = step.map((room) => Math.min(edgeCorner, shut ? Infinity : room / 2));
  const fillet = step.map((room, index) => Math.min(corners.fillet, Math.max(0, room - shoulder[index]), depth / 2));
  const grown = corners.row + (corners.open - corners.row) * Math.min(1, depth / OPENS_BY);
  const foot = fillet.map((size) => Math.max(0, Math.min(grown, (b1 - b0) / 2, depth - size)));
  const [aL, aR] = shoulder;
  const [flL, flR] = fillet;
  const [bL, bR] = foot;
  const map = (u: number, v: number): [number, number] => {
    if (row.side === "top") return [u, row.edge + v];
    if (row.side === "bottom") return [u, row.edge - v];
    if (row.side === "left") return [row.edge + v, u];
    return [row.edge - v, u];
  };
  const [x0, y0] = map(left - f, 0);
  const [x1, y1] = map(right + f, bottom);
  const box = { x: Math.min(x0, x1), y: Math.min(y0, y1), width: Math.abs(x1 - x0), height: Math.abs(y1 - y0) };
  const origin = local ? [box.x, box.y] : [0, 0];
  const at = (u: number, v: number) => map(u, v).map((value, axis) => {
    const point = +(value - origin[axis]).toFixed(2);
    return seenFrom ? +(point - seenFrom[axis]).toFixed(2) : point;
  }).join(" ");
  const parts: string[] = [];
  const move = (u: number, v: number) => parts.push(`M${at(u, v)}`);
  const line = (u: number, v: number) => parts.push(`L${at(u, v)}`);
  const turn = (from: [number, number], corner: [number, number], to: [number, number]) => parts.push(
    `C${at(from[0] + (corner[0] - from[0]) * K, from[1] + (corner[1] - from[1]) * K)} `
    + `${at(to[0] + (corner[0] - to[0]) * K, to[1] + (corner[1] - to[1]) * K)} ${at(to[0], to[1])}`,
  );
  const sides = () => {
    line(right, t - aR); turn([right, t - aR], [right, t], [right - aR, t]);
    line(b1 + flR, t); turn([b1 + flR, t], [b1, t], [b1, t + flR]);
    line(b1, bottom - bR); turn([b1, bottom - bR], [b1, bottom], [b1 - bR, bottom]);
    line(b0 + bL, bottom); turn([b0 + bL, bottom], [b0, bottom], [b0, bottom - bL]);
    line(b0, t + flL); turn([b0, t + flL], [b0, t], [b0 - flL, t]);
    line(left + aL, t); turn([left + aL, t], [left, t], [left, t - aL]);
  };
  let rim: string;
  if (f > 0) {
    move(left - f, 0); line(right + f, 0); turn([right + f, 0], [right, 0], [right, f]);
    const from = parts.length;
    sides(); line(left, f);
    rim = [`M${at(right, f)}`, ...parts.slice(from)].join(" ");
    turn([left, f], [left, 0], [left - f, 0]); parts.push("Z");
  } else {
    move(left + rt, 0); line(right - rt, 0); turn([right - rt, 0], [right, 0], [right, rt]);
    sides(); line(left, rt); turn([left, rt], [left, 0], [left + rt, 0]); parts.push("Z");
    rim = parts.join(" ");
  }
  return { fill: parts.join(" "), rim, box, corner: Math.min(bL, bR) };
}

export function islandBody(row: Pick<IslandRow, "start" | "end">, span: { start: number; end: number }, snap: number): { start: number; end: number } {
  return {
    start: span.start - row.start < snap ? Math.min(span.start, row.start) : span.start,
    end: row.end - span.end < snap ? Math.max(span.end, row.end) : span.end,
  };
}
