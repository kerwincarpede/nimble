import type { PresetBar } from "../bar/api";

/** How far tiled windows stay from each edge, in screen pixels, for the bars on a display. */
export function roomFor(bars: { bar: PresetBar; side: string }[], gap = 8): Record<"top" | "bottom" | "left" | "right", number> {
  const room = { top: gap, bottom: gap, left: gap, right: gap };
  for (const { bar, side } of bars) {
    if (!(side in room)) continue;
    const vertical = side === "left" || side === "right";
    const thickness = bar.thickness ?? (vertical ? 44 : 36);
    const margin = bar.length === "full" ? 0 : bar.margin ?? 8;
    room[side as keyof typeof room] = thickness + margin * 2 + gap;
  }
  return room;
}
