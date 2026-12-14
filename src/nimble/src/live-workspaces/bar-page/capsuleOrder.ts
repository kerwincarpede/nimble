import type { CapsuleId, WhatShows } from "../../bar/api";

/** Puts `block` in its new order back into `ids`, in the places its capsules held, so every other capsule keeps its place. */
export function withBlockOrder(ids: CapsuleId[], block: CapsuleId[]): CapsuleId[] {
  const slots = ids.flatMap((id, index) => block.includes(id) ? [index] : []);
  const next = [...ids];
  slots.forEach((slot, index) => { next[slot] = block[index]; });
  return next;
}

/** Moves `id` one step within `block`, or returns null when it is already at that end. */
export function stepped(block: CapsuleId[], id: CapsuleId, step: -1 | 1): CapsuleId[] | null {
  const from = block.indexOf(id);
  const to = from + step;
  if (from < 0 || to < 0 || to >= block.length) return null;
  const next = [...block];
  [next[from], next[to]] = [next[to], next[from]];
  return next;
}

/** Where `id` now sits, in words: above the capsule after it, or else below the one before it. */
export function movedText(block: CapsuleId[], id: CapsuleId, name: (id: CapsuleId) => string): string {
  const at = block.indexOf(id);
  const after = block[at + 1];
  return after ? `${name(id)} moved above ${name(after)}.` : `${name(id)} moved below ${name(block[at - 1])}.`;
}

/** The capsules that can trade places: rows in one group that the preset also puts in the same zone. */
export function blocksOf(rows: WhatShows[]): CapsuleId[][] {
  const blocks: CapsuleId[][] = [];
  for (const row of rows) {
    const last = blocks[blocks.length - 1];
    const previous = rows[rows.indexOf(row) - 1];
    if (last && previous?.zone === row.zone) last.push(row.id);
    else blocks.push([row.id]);
  }
  return blocks;
}
