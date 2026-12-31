import type { SnippetGroup } from "./snippetFilter";

export const ROW = 34;
export const TITLE = 26;
export const PAGE = 6;
const END = 6;
export const ONE_ROW = TITLE + ROW + END;
const QUIET_ROOM = TITLE + 5 * ROW + END;
const VIEW = 300;
const PEEK = 14;

export interface GroupPlace {
  title: string;
  first: number;
  top: number;
  height: number;
}

export function placesOf(groups: SnippetGroup[]): { places: GroupPlace[]; count: number; height: number } {
  let count = 0;
  let height = 0;
  const places = groups.map(({ title, snippets }) => {
    const place = { title, first: count, top: height, height: TITLE + snippets.length * ROW };
    count += snippets.length;
    height += place.height;
    return place;
  });
  return { places, count, height: height && height + END };
}

export function roomFor(resting: SnippetGroup[], elsewhere: number): number {
  const everything = placesOf(resting).height + (elsewhere ? TITLE + elsewhere * ROW : 0);
  return Math.max(placesOf(resting).height, Math.min(everything, QUIET_ROOM));
}

export function rowTop(places: GroupPlace[], at: number): number {
  const place = [...places].reverse().find(({ first }) => first <= at);
  return place ? place.top + TITLE + (at - place.first) * ROW : 0;
}

export function drawnRows(places: GroupPlace[], count: number, at: number, scrolled: number): number[] {
  const chosen = rowTop(places, at);
  const spans = [[scrolled - VIEW, scrolled + 2 * VIEW], [chosen - VIEW, chosen + VIEW]];
  const drawn = new Set<number>();
  for (const { first, top, height } of places) {
    const last = first + (height - TITLE) / ROW - 1;
    for (const [from, to] of spans) {
      const start = Math.max(first, first + Math.floor((from - top - TITLE) / ROW));
      const end = Math.min(last, first + Math.ceil((to - top - TITLE) / ROW));
      for (let row = start; row <= end; row += 1) drawn.add(row);
    }
  }
  return [...drawn].filter((row) => row < count).sort((one, other) => one - other);
}

export function scrollFor(places: GroupPlace[], count: number, at: number, scrolled: number, view: number): number {
  const top = rowTop(places, at);
  const opensGroup = places.some(({ first }) => first === at);
  const above = at === 0 ? 0 : top - TITLE - (opensGroup ? 0 : PEEK);
  const below = at === count - 1 ? top + ROW + END : top + ROW + PEEK;
  if (above < scrolled) return Math.max(0, above);
  return below > scrolled + view ? below - view : scrolled;
}

export function heading(places: GroupPlace[], scrolled: number): { title: string; held: number; fade: number } {
  const title = [...places].reverse().find(({ top }) => top <= scrolled)?.title ?? "";
  const next = places.find(({ top }) => top > scrolled);
  const gap = next ? next.top - scrolled : Infinity;
  const held = Math.min(TITLE, gap);
  return { title, held, fade: Math.min(1, (gap - held) / PEEK) };
}

export function rowInView(places: GroupPlace[], count: number, at: number, scrolled: number, view: number): number {
  const middle = rowTop(places, at) + ROW / 2;
  const top = scrolled + (scrolled > 1 ? TITLE : 0);
  if (middle >= top && middle <= scrolled + view) return at;
  const step = middle < top ? 1 : -1;
  for (let row = at + step; row >= 0 && row < count; row += step) {
    if (Math.abs(scrollFor(places, count, row, scrolled, view) - scrolled) <= 1) return row;
  }
  return at;
}
