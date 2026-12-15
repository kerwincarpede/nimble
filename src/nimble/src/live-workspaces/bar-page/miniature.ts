import type { BarDisplay, BarPreview, BarSide } from "../../bar/api";

export type Size = [number, number];

export const TILE_ASPECT: Size = [16, 10];
export const TILE_CANVAS: Size = [720, 450];

export function edgeOf(display: BarDisplay): BarSide {
  if (display.layout === "rail-left") return "left";
  if (display.layout === "rail-right") return "right";
  if (display.layout === "bottom") return "bottom";
  return display.shape?.side ?? "top";
}

const NEAR_EDGE = 32;

function along(start: number, length: number, total: number, next: number): [number, number] {
  const end = total - start - length;
  const atStart = start <= NEAR_EDGE;
  const atEnd = end <= NEAR_EDGE;
  if (atStart && atEnd) return [start, Math.max(0, next - start - end)];
  if (atStart) return [start, Math.min(length, next - start)];
  const fits = Math.min(length, next);
  if (atEnd) return [next - end - Math.min(length, next - end), Math.min(length, next - end)];
  const middle = (start + length / 2) * next / total - fits / 2;
  return [Math.min(Math.max(0, middle), next - fits), fits];
}

/** Redraws bars on a canvas no larger than `limit`: bars that span a side shrink along it, and every bar keeps its thickness and its edge. */
export function fitCanvas(size: Size, bars: BarPreview[], limit: Size = TILE_CANVAS): { size: Size; bars: BarPreview[] } {
  const [width, height] = size;
  const next: Size = [Math.min(width, limit[0]), Math.min(height, limit[1])];
  if (next[0] === width && next[1] === height) return { size, bars };
  return {
    size: next,
    bars: bars.map((bar) => {
      const [x, y, w, h] = bar.frame;
      const [left, across] = along(x, w, width, next[0]);
      const [top, down] = along(y, h, height, next[1]);
      return { ...bar, frame: [left, top, across, down] };
    }),
  };
}

/** Where a `size` display sits in `box`: fitted to its width, or for a tile, covering it and kept to the bar's edge. */
export function placeIn(box: { width: number; height: number }, [width, height]: Size, edge: BarSide | null) {
  if (!box.width) return { scale: 0, x: 0, y: 0 };
  if (!edge) return { scale: box.width / width, x: 0, y: 0 };
  const scale = Math.max(box.width / width, box.height / height);
  const spareX = box.width - width * scale;
  const spareY = box.height - height * scale;
  return {
    scale,
    x: edge === "left" ? 0 : edge === "right" ? spareX : spareX / 2,
    y: edge === "top" ? 0 : edge === "bottom" ? spareY : spareY / 2,
  };
}
