// Where Nimble puts windows, for the docs' animations. These follow the engine in
// src/nimble/src-tauri/src/tiling (tree.rs for Tiles and Accordion), so keep them in step with it.
export interface Rect { x: number; y: number; w: number; h: number; z?: number }

/** Tiles: one row that shares the width by weight, or one column when the area is taller than it is wide. */
export function tiles(area: Rect, weights: number[], gap = 10, column = area.h > area.w): Rect[] {
	const length = (column ? area.h : area.w) - gap * (weights.length - 1);
	const total = weights.reduce((sum, weight) => sum + weight, 0);
	let at = column ? area.y : area.x;
	return weights.map((weight) => {
		const size = (length * weight) / total;
		const rect = column ? { ...area, y: at, h: size, z: 1 } : { ...area, x: at, w: size, z: 1 };
		at += size + gap;
		return rect;
	});
}

/** Accordion: the focused window in front, with one edge of the window on each side showing. */
export function accordion(area: Rect, count: number, focused: number, offset: number, column = area.h > area.w): Rect[] {
	return Array.from({ length: count }, (_, i) => {
		const [before, after] = count === 1 ? [0, 0]
			: i === 0 ? [0, offset]
			: i === count - 1 ? [offset, 0]
			: i + 1 === focused ? [0, 2 * offset]
			: i - 1 === focused ? [2 * offset, 0]
			: [offset, offset];
		const z = count - Math.abs(i - focused);
		return column ? { ...area, y: area.y + before, h: area.h - before - after, z } : { ...area, x: area.x + before, w: area.w - before - after, z };
	});
}

/** Scrolling: the focused window in the centre. The left one tucks behind it and the right one runs off the edge. */
export function strip(area: Rect, count: number, focused: number, peek = .12, gap = 10): Rect[] {
	const w = area.w * (1 - 2 * peek) - 2 * gap, centre = area.x + area.w * peek + gap;
	return Array.from({ length: count }, (_, i) => ({
		...area, w, z: count - Math.abs(i - focused),
		x: i === focused - 1 ? area.x : i === focused + 1 ? centre + w + gap : centre,
	}));
}

/** Equal parts of an area, such as `part(area, 1, 2)` for the right half. */
export const column = (area: Rect, index: number, count: number, gap = 10): Rect => tiles(area, Array(count).fill(1), gap, false)[index];
export const stacked = (area: Rect, index: number, count: number, gap = 10): Rect => tiles(area, Array(count).fill(1), gap, true)[index];
