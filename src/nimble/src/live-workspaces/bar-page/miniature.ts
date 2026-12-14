import type { BarDisplay, BarPreview, BarSide } from "../../bar/api";
import { barRoom } from "../map/layout";

export type Size = [number, number];

export const TILE_ASPECT: Size = [16, 10];
export const TILE_CANVAS: Size = [720, 450];
export const BAND_CANVAS: Size = [680, 680];
export const BAND_VIEW: Size = [680, 190];
const WINDOW_GAP = 10;

export function edgeOf(display: BarDisplay): BarSide {
  if (display.layout === "rail-left") return "left";
  if (display.layout === "rail-right") return "right";
  if (display.layout === "bottom") return "bottom";
  return display.shape?.side ?? "top";
}

function along(start: number, length: number, total: number, next: number): [number, number] {
  if (start <= 0 && length >= total - 1) return [0, next];
  if (start <= 0) return [0, length];
  if (start + length >= total - 1) return [next - length, length];
  return [(start + length / 2) * next / total - length / 2, length];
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

export function bandEdge(bars: BarPreview[]): "top" | "bottom" {
  return bars.length > 0 && bars.every(({ display }) => edgeOf(display) === "bottom") ? "bottom" : "top";
}

export function placeBand(box: { width: number; height: number }, [width, height]: Size, edge: "top" | "bottom") {
  if (!box.width) return { scale: 0, x: 0, y: 0 };
  const scale = box.width / width;
  return { scale, x: 0, y: edge === "bottom" ? box.height - height * scale : 0 };
}

export function bandWindow([width, height]: Size, bars: BarPreview[]): { x: number; y: number; width: number; height: number } {
  const size = { width, height };
  let [left, top, right, bottom] = [0, 0, 0, 0];
  for (const bar of bars) {
    const room = barRoom(bar, size);
    if (!room.width || !room.height) continue;
    if (bar.display.layout === "rail-left") left = Math.max(left, room.x + room.width);
    else if (bar.display.layout === "rail-right") right = Math.max(right, width - room.x);
    else if (bar.display.layout === "bottom") bottom = Math.max(bottom, room.height);
    else top = Math.max(top, room.y + room.height);
  }
  const x = left + WINDOW_GAP;
  const y = top + WINDOW_GAP;
  return { x, y, width: Math.max(0, width - right - WINDOW_GAP - x), height: Math.max(0, height - bottom - WINDOW_GAP - y) };
}
