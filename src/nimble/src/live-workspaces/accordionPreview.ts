import type { Rect } from "./map/layout";

export const SAMPLE_WINDOWS = ["1", "2", "3"] as const;
export type SampleWindow = typeof SAMPLE_WINDOWS[number];

export function accordionPreview(area: Rect, offset: number, front: SampleWindow) {
  const vertical = area.height > area.width;
  const padding = Math.max(0, Math.min(offset, Math.floor((vertical ? area.height : area.width) / 4)));
  const ordered = [...SAMPLE_WINDOWS.filter((window) => window !== front), front];
  return ordered.map((window) => {
    const [before, after] = window === "1" ? [0, padding] : window === "3" ? [padding, 0]
      : front === "3" ? [0, 2 * padding] : front === "1" ? [2 * padding, 0] : [padding, padding];
    const frame = vertical
      ? { ...area, y: area.y + before, height: area.height - before - after }
      : { ...area, x: area.x + before, width: area.width - before - after };
    return { window, frame };
  });
}
