import type { DisplayRect, Placement, SavedLayout, WorkspaceDisplay } from "./api";
import { displayLabel, presetOf } from "./layouts";

export const WINDOW_TITLE_HEIGHT = 16;

export function closestSetup(layouts: SavedLayout[], connectedIds: string[]): number | null {
  const connected = new Set(connectedIds);
  const ranked = layouts.map((layout, index) => {
    const saved = new Set(layout.displays);
    const missing = [...saved].filter((id) => !connected.has(id)).length;
    const extra = [...connected].filter((id) => !saved.has(id)).length;
    return { index, distance: missing + extra };
  }).sort((left, right) => left.distance - right.distance);
  const [first, second] = ranked;
  return first && first.distance !== second?.distance ? first.index : null;
}

export function displayGeometry(layout: SavedLayout, live: WorkspaceDisplay[]) {
  const known = layout.displays.map((id) => live.find((display) => display.id === id && display.workArea.width > 0 && display.workArea.height > 0));
  const exact = known.every(Boolean);
  let nextX = 0;
  const screens = layout.displays.map((id, index) => {
    const physical = known[index]?.workArea;
    const size = physical ?? { x: 0, y: 0, width: 1600, height: 1000 };
    const rect = exact ? size : { ...size, x: nextX, y: 0 };
    nextX += rect.width + 120;
    return { id, name: displayLabel(id, layout, live), rect, connected: !!known[index] };
  });
  const left = Math.min(...screens.map(({ rect }) => rect.x), Infinity);
  const top = Math.min(...screens.map(({ rect }) => rect.y), Infinity);
  const width = Math.max(1, ...screens.map(({ rect }) => rect.x + rect.width - left));
  const height = Math.max(1, ...screens.map(({ rect }) => rect.y + rect.height - top));
  return {
    exact,
    width,
    height,
    screens: screens.map(({ rect, ...screen }) => ({
      ...screen,
      ratio: rect.width / rect.height,
      bounds: { x: (rect.x - left) * 100 / width, y: (rect.y - top) * 100 / height, width: rect.width * 100 / width, height: rect.height * 100 / height },
    })),
  };
}

export function rectStyle(rect: DisplayRect) {
  return { left: `${rect.x}%`, top: `${rect.y}%`, width: `${rect.width}%`, height: `${rect.height}%` };
}

export function positionName(rect: Placement["rect"]) {
  return presetOf(rect)?.name ?? `Custom position (${rect.x}%, ${rect.y}% · ${rect.width}% × ${rect.height}%)`;
}

export function placementLabel(placement: Placement, layout: SavedLayout, live: WorkspaceDisplay[]) {
  return [placement.desk, displayLabel(placement.displayId, layout, live), positionName(placement.rect)].filter(Boolean).join(" · ");
}

export function windowStacks(placements: Placement[], screenHeight: number) {
  const spots = new Map<string, Placement[]>();
  for (const placement of placements) {
    const { x, y, width, height } = placement.rect;
    const key = [x, y, width, height].join(",");
    const group = spots.get(key) ?? [];
    group.push(placement);
    spots.set(key, group);
  }
  const groups = [...spots.entries()].map(([key, windows]) => ({ key, windows, rect: windows[0].rect, offset: 0 }));
  groups.sort((a, b) => b.rect.width * b.rect.height - a.rect.width * a.rect.height);
  groups.forEach((group, index) => {
    const { rect } = group;
    const titleY = rect.y * screenHeight / 100;
    const room = Math.max(0, rect.height * screenHeight / 100 - WINDOW_TITLE_HEIGHT - 6);
    const across = groups.slice(0, index).filter(({ rect: other }) => other.x < rect.x + rect.width && rect.x < other.x + other.width);
    while (group.offset + WINDOW_TITLE_HEIGHT <= room && across.some((other) => {
      const otherY = other.rect.y * screenHeight / 100 + other.offset;
      return Math.abs(titleY + group.offset - otherY) < WINDOW_TITLE_HEIGHT;
    })) {
      group.offset += WINDOW_TITLE_HEIGHT;
    }
  });
  return groups;
}
