import { expect, it } from "vitest";
import { islandBody, islandPath, notchPath, type IslandRow } from "./notchPath";

const commands = (path: string) => path.replace(/[^MLCZ]/g, "");
const numbers = (path: string) => (path.match(/-?[\d.]+/g) ?? []).map(Number);

it("draws the body and both flares as one outline", () => {
  const path = notchPath(120, { width: 100, height: 40, corner: 12, flare: 10 });
  expect(path).toMatch(/^path\("M0 0 L0 0 C.* 10 10 L10 28 .* L110 10 C.* 120 0 L120 0 Z"\)$/);
});

it("keeps the same commands in every pose so the outline can animate", () => {
  const closed = notchPath(268, { width: 0, height: 0, corner: 18, flare: 10 });
  const open = notchPath(268, { width: 248, height: 94, corner: 18, flare: 10 });
  expect(commands(closed)).toBe(commands(open));
  expect(numbers(closed)).toHaveLength(numbers(open).length);
  expect(numbers(closed).every((value) => value === 0 || value === 134)).toBe(true);
});

it("starts the flares below the overlap with the extension above", () => {
  expect(notchPath(118, { width: 100, height: 36, corner: 13, flare: 9 }, 1)).toContain("M0 0 L0 1 C");
});

const floating: IslandRow = { side: "top", start: 0, end: 578, edge: 8, thickness: 34, radius: 17, flare: 0 };
const housing: IslandRow = { side: "top", start: 400, end: 1100, edge: 0, thickness: 32, radius: 17, flare: 10 };
const FLOATING = { row: 17, open: 22, fillet: 14 };
const HOUSING = { row: 14, open: 24, fillet: 14 };
const points = (path: string) => {
  const values = numbers(path);
  return values.flatMap((value, index) => index % 2 ? [] : [[value, values[index + 1]]]);
};

it("hangs narrower details from a floating island as a T, its fillets where they meet the row", () => {
  const { fill, rim, box } = islandPath(floating, { start: 89, end: 489, depth: 300 }, FLOATING);
  expect(rim).toBe(fill);
  expect(fill).toContain("L503 42");
  expect(fill).toContain("489 56");
  expect(fill).toContain("L111 342");
  expect(fill).toContain("89 48.27 82.73 42 75 42 L17 42");
  expect(box).toEqual({ x: 0, y: 8, width: 578, height: 334 });
});

it("joins details as wide as the row into one slab, with no fillets", () => {
  const { fill } = islandPath(floating, { start: 0, end: 578, depth: 200 }, FLOATING);
  expect(fill).toContain("L578 42");
  expect(points(fill).filter(([, y]) => y === 42).every(([x]) => x === 0 || x === 578)).toBe(true);
  expect(fill).toContain("L578 220");
  const wider = islandPath(floating, { start: -71, end: 649, depth: 400 }, FLOATING);
  expect(wider.box).toEqual({ x: -71, y: 8, width: 720, height: 434 });
  expect(wider.fill).toMatch(/^M-54 8 L632 8/);
});

it("keeps one set of commands from shut to open, floating and at the camera", () => {
  for (const [row, corners] of [[floating, FLOATING], [housing, HOUSING]] as const) {
    const shut = islandPath(row, { start: 200, end: 400, depth: 0 }, corners);
    const open = islandPath(row, { start: 89, end: 789, depth: 540 }, corners);
    expect(commands(shut.fill)).toBe(commands(open.fill));
    expect(numbers(shut.fill)).toHaveLength(numbers(open.fill).length);
    expect(commands(shut.rim)).toBe(commands(open.rim));
    expect(shut.box.height).toBe(row.edge === 0 ? 32 : 34);
  }
});

it("flares a camera housing into the screen edge and leaves its top edge out of the rim", () => {
  const { fill, rim, box } = islandPath(housing, { start: 550, end: 950, depth: 300 }, HOUSING);
  expect(fill).toMatch(/^M390 0 L1110 0 C.* 1100 10 L1100 18/);
  expect(rim).toMatch(/^M1100 10 L1100 18/);
  expect(rim).not.toContain("Z");
  expect(rim).not.toContain(" 0 ");
  expect(box).toEqual({ x: 390, y: 0, width: 720, height: 332 });
  expect(fill).toContain("L950 308");
  const shut = islandPath(housing, { start: 600, end: 900, depth: 0 }, HOUSING);
  expect(shut.fill).toContain("L1100 18");
});

it("grows the body's corners as it opens", () => {
  const corner = (depth: number) => {
    const fill = islandPath(housing, { start: 550, end: 950, depth }, HOUSING).fill;
    const foot = [...fill.matchAll(new RegExp(`L([\\d.]+) ${32 + depth} `, "g"))].map((match) => Number(match[1]));
    return Math.min(...foot) - 550;
  };
  expect(corner(40)).toBeCloseTo(14 + 10 * 40 / 160, 1);
  expect(corner(300)).toBe(24);
});

it("grows away from the edge it stands on", () => {
  const body = { start: 89, end: 489, depth: 300 };
  const bottom = islandPath({ ...floating, side: "bottom", edge: 1072 }, body, FLOATING);
  expect(bottom.box).toEqual({ x: 0, y: 1072 - 334, width: 578, height: 334 });
  expect(bottom.fill).toContain("L503 1038");
  const left = islandPath({ ...floating, side: "left", edge: 0, thickness: 44, radius: 14 }, body, FLOATING);
  expect(left.box).toEqual({ x: 0, y: 0, width: 344, height: 578 });
  expect(left.fill).toContain("L44 503");
  const right = islandPath({ ...floating, side: "right", edge: 344, thickness: 44, radius: 14 }, body, FLOATING);
  expect(right.box).toEqual({ x: 0, y: 0, width: 344, height: 578 });
  expect(right.fill).toContain("L300 503");
});

it("settles details within 20 pt of the row into a slab and widens the row for wider ones", () => {
  const row = { start: 100, end: 500 };
  expect(islandBody(row, { start: 150, end: 450 }, 20)).toEqual({ start: 150, end: 450 });
  expect(islandBody(row, { start: 110, end: 490 }, 20)).toEqual({ start: 100, end: 500 });
  expect(islandBody(row, { start: 40, end: 560 }, 20)).toEqual({ start: 40, end: 560 });
});

it("draws from its own corner for an element the size of its box", () => {
  const outline = islandPath(housing, { start: 550, end: 950, depth: 300 }, HOUSING, true);
  expect(outline.fill).toMatch(/^M0 0 L720 0 /);
  expect(outline.box).toEqual({ x: 390, y: 0, width: 720, height: 332 });
});

it("draws the outline as another element sees it, the same as moving each point of the path", () => {
  const moved = (path: string, [dx, dy]: [number, number]) => path.replace(/(-?[\d.]+) (-?[\d.]+)/g,
    (_, x: string, y: string) => `${+(Number(x) - dx).toFixed(2)} ${+(Number(y) - dy).toFixed(2)}`);
  const rows = [
    floating, housing,
    { ...floating, side: "bottom" as const, edge: 1072 },
    { ...floating, side: "left" as const, edge: 8, thickness: 44, radius: 14 },
    { ...floating, side: "right" as const, start: 0.125, edge: 344.375, thickness: 44, radius: 14 },
  ];
  let compared = 0;
  for (const row of rows) {
    const corners = row.flare ? HOUSING : FLOATING;
    for (const depth of [0, 0.125, 7.375, 163.625, 300, 541.3]) {
      const body = { start: row.start + 89.125 - depth / 7, end: row.end - 100.3 + depth / 3, depth };
      const seen = islandPath(row, body, corners);
      for (const from of [[0, 0], [1, 1], [499, 42], [-3, 870], [33, -12]] as [number, number][]) {
        expect(islandPath(row, body, corners, false, from).fill).toBe(moved(seen.fill, from));
        expect(islandPath(row, body, corners, false, from).box).toEqual(seen.box);
        compared += 1;
      }
    }
  }
  expect(compared).toBe(150);
  expect(islandPath(floating, { start: 89, end: 489, depth: 300 }, FLOATING, false, [499, 42]).fill).toMatch(/^M-482 -34 L62 -34 /);
  const tie = islandPath({ ...floating, start: 0.125 }, { start: 89, end: 489, depth: 300 }, FLOATING, false, [1, 0]).fill;
  expect(tie).toContain("C-0.87 ");
  expect(tie).not.toContain("C-0.88 ");
});

it("draws one closed silhouette with every corner rounded, wherever the shut body was", () => {
  for (const row of [floating, housing, { ...floating, side: "bottom" as const, edge: 1072 }, { ...floating, side: "left" as const, edge: 8, thickness: 44, radius: 14 }]) {
    const corners = row.flare ? HOUSING : FLOATING;
    const first = islandPath(row, { start: 0, end: 0, depth: 0 }, corners);
    const afterOverview = islandPath(row, { start: row.start - 71, end: row.end + 71, depth: 0 }, corners);
    const afterClock = islandPath(row, { start: row.start + 100, end: row.start + 300, depth: 0 }, corners);
    expect(afterOverview.fill).toBe(first.fill);
    expect(afterClock.fill).toBe(first.fill);
    expect(first.box.width).toBe(row.side === "left" ? row.thickness : row.end - row.start + 2 * row.flare);
  }
  const shut = islandPath(floating, { start: 0, end: 0, depth: 0 }, FLOATING).fill;
  expect(shut).not.toContain("L0 42 C0 42 0 42 0 42");
  expect(shut).toContain("L17 42 C7.61 42 0 34.39 0 25");
});
