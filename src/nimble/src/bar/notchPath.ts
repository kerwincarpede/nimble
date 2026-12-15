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

/** An island's row, in its bar's points: its span along the bar, the line it stands on nearest the screen edge, its thickness and corners. */
export interface IslandRow {
  side: IslandSide;
  start: number;
  end: number;
  edge: number;
  thickness: number;
  /** The row's ends: a floating pill's half thickness, or 0 for a housing flush with the screen edge. */
  radius: number;
  /** The concave shoulders a camera housing flares into the screen edge with, or 0. */
  flare: number;
}

/** The details growing out of the row: their span along the bar and how far they reach out from it. */
export interface IslandBody {
  start: number;
  end: number;
  depth: number;
}

export interface IslandCorners {
  /** The row's own outer corners where they turn into the body. */
  row: number;
  /** The body's corners once it has opened fully. */
  open: number;
  /** The concave fillets where a narrower body meets the row. */
  fillet: number;
}

export interface IslandOutline {
  /** The whole outline, closed, for a clip path. */
  fill: string;
  /** The edge the rim draws: the whole outline on a floating island, everything off the screen edge on a housing. */
  rim: string;
  box: { x: number; y: number; width: number; height: number };
  /** The body's outer corners as drawn. */
  corner: number;
}

const K = 1 - ARC;
const OPENS_BY = 160;

/**
 * The outline of an island and the details it holds: one shape whose body
 * hangs from the row as a T with concave fillets, or one slab when the body
 * is as wide as the row. Every pose has the same commands, with zero-length
 * segments while the body is shut, so frames can be drawn one after another.
 */
/** With `local`, the paths are drawn from the outline's own top-left corner, for an element the size of `box`. */
export function islandPath(row: IslandRow, body: IslandBody, corners: IslandCorners, local = false): IslandOutline {
  const t = row.thickness;
  const f = row.flare;
  const depth = Math.max(0, body.depth);
  const left = Math.min(row.start, body.start);
  const right = Math.max(row.end, body.end);
  const b0 = Math.max(left, Math.min(body.start, right));
  const b1 = Math.max(b0, Math.min(body.end, right));
  const bottom = t + depth;
  const rt = f > 0 ? 0 : Math.min(row.radius, t / 2, (right - left) / 2);
  const step = [b0 - left, right - b1];
  const shoulder = step.map((room) => Math.min(corners.row, room / 2, f > 0 ? t - 1 : t - rt));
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
  const at = (u: number, v: number) => map(u, v).map((value, axis) => +(value - origin[axis]).toFixed(2)).join(" ");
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

/** Where details spanning `span` settle under a row: as drawn, or one slab with the row on a side they come within `snap` of. Details wider than the row widen it instead. */
export function islandBody(row: Pick<IslandRow, "start" | "end">, span: { start: number; end: number }, snap: number): { start: number; end: number } {
  return {
    start: span.start - row.start < snap ? Math.min(span.start, row.start) : span.start,
    end: row.end - span.end < snap ? Math.max(span.end, row.end) : span.end,
  };
}
