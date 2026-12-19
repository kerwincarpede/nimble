import type { WorkspaceLayout } from "../../live-workspaces/api";

export interface Shape {
  x: number;
  y: number;
  width: number;
  height: number;
}

const GAP = 0.03;
const STACK_MOST = 5;
const SLIVERS_MOST = 6;
const SLIVER = 0.055;
const COLUMN = 0.44;
const ZONES_MOST = 4;
const EMPTY_SAMPLE = 3;

function row(count: number, from = 0, to = 1): Shape[] {
  const width = (to - from - GAP * (count - 1)) / count;
  return Array.from({ length: count }, (_, index) => ({ x: from + index * (width + GAP), y: 0, width, height: 1 }));
}

function tiles(count: number): Shape[] {
  if (count === 1) return [{ x: 0, y: 0, width: 1, height: 1 }];
  const stack = Math.min(count - 1, STACK_MOST);
  const half = (1 - GAP) / 2;
  const height = (1 - GAP * (stack - 1)) / stack;
  return [
    { x: 0, y: 0, width: half, height: 1 },
    ...Array.from({ length: stack }, (_, index) => ({ x: half + GAP, y: index * (height + GAP), width: half, height })),
  ];
}

function accordion(count: number): Shape[] {
  const slivers = Math.min(count - 1, SLIVERS_MOST);
  const open = 1 - slivers * (SLIVER + GAP);
  return [
    { x: 0, y: 0, width: open, height: 1 },
    ...Array.from({ length: slivers }, (_, index) => ({ x: open + GAP + index * (SLIVER + GAP), y: 0, width: SLIVER, height: 1 })),
  ];
}

function scrolling(count: number): Shape[] {
  if (count === 1) return [{ x: 0, y: 0, width: 1, height: 1 }];
  const shown = Math.min(count, 3);
  return Array.from({ length: shown }, (_, index) => {
    const x = index * (COLUMN + GAP);
    return { x, y: 0, width: Math.min(COLUMN, 1 - x), height: 1 };
  }).filter(({ width }) => width > GAP);
}

const FLOATING: Shape[] = [
  { x: 0.04, y: 0.08, width: 0.5, height: 0.56 },
  { x: 0.3, y: 0.38, width: 0.46, height: 0.54 },
  { x: 0.6, y: 0.04, width: 0.36, height: 0.44 },
];

export function silhouette(layout: WorkspaceLayout, windows: number): Shape[] {
  const count = windows > 0 ? windows : EMPTY_SAMPLE;
  switch (layout) {
    case "float": return FLOATING.slice(0, Math.min(count, FLOATING.length));
    case "accordion": return accordion(count);
    case "scrolling": return scrolling(count);
    case "zones": return row(Math.min(count, ZONES_MOST));
    default: return tiles(count);
  }
}
