import type { DisplayRect, Placement, SavedLayout, WorkspaceDisplay } from "./api";
import { displayLabel, LAYOUT_PRESETS, presetOf } from "./layouts";

export const WINDOW_TITLE_HEIGHT = 17;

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
  const screens = layout.displays.map((id) => {
    const display = live.find((other) => other.id === id && other.workArea.width > 0 && other.workArea.height > 0);
    const { x, y, width, height } = display?.workArea ?? { x: Infinity, y: 0, width: 1600, height: 1000 };
    return {
      id, name: displayLabel(id, layout, live), x, y, height, ratio: width / height, connected: !!display,
      builtIn: !!display?.builtIn, resolution: display?.resolution?.join(" × ") ?? null,
    };
  }).sort((left, right) => left.x === right.x ? left.y - right.y : left.x - right.x);
  const tallest = Math.max(1, ...screens.map(({ height }) => height));
  const scaled = screens.map(({ height, ...screen }) => ({ ...screen, scale: height / tallest }));
  return {
    exact: scaled.every(({ connected }) => connected),
    span: scaled.reduce((total, { scale, ratio }) => total + scale * ratio, 0),
    screens: scaled,
  };
}

const SHORT_POSITIONS: Record<string, string> = {
  "Left half": "Left ½", "Right half": "Right ½", "Top half": "Top ½", "Bottom half": "Bottom ½",
  "Left third": "Left ⅓", "Centre third": "Centre ⅓", "Right third": "Right ⅓", "Left two-thirds": "Left ⅔", "Right two-thirds": "Right ⅔",
  "Top-left quarter": "Top left ¼", "Top-right quarter": "Top right ¼", "Bottom-left quarter": "Bottom left ¼", "Bottom-right quarter": "Bottom right ¼",
};

export function shortPosition(rect: Placement["rect"]) {
  const name = presetOf(rect)?.name;
  return name ? SHORT_POSITIONS[name] ?? name : "Custom";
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

export function dropPosition(x: number, y: number): { name: string; rect: Placement["rect"] } {
  const across = x < 0.25 ? "left" : x > 0.75 ? "right" : "";
  const down = y < 0.25 ? "Top" : y > 0.75 ? "Bottom" : "";
  const name = across && down ? `${down}-${across} quarter` : across ? `${across === "left" ? "Left" : "Right"} half` : down ? `${down} half` : "Full";
  return LAYOUT_PRESETS.find((preset) => preset.name === name)!;
}
