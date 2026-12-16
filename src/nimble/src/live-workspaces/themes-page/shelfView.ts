export const SHELF_GAP = 10;

export interface ShelfView {
  first: number;
  last: number;
  shown: number;
  fits: boolean;
}

export function shelfView({ count, scroll, width, card }: { count: number; scroll: number; width: number; card: number }): ShelfView {
  if (!width || !card) return { first: 1, last: count, shown: count, fits: true };
  const step = card + SHELF_GAP;
  const shown = Math.max(1, Math.floor((width + SHELF_GAP) / step + .05));
  if (count <= shown) return { first: 1, last: count, shown, fits: true };
  const first = Math.min(Math.max(Math.round(scroll / step), 0), count - shown) + 1;
  return { first, last: first + shown - 1, shown, fits: false };
}

export function scrollToShow({ index, view, card }: { index: number; view: ShelfView; card: number }): number | null {
  if (view.fits || (index + 1 >= view.first && index + 1 <= view.last)) return null;
  const first = index + 1 < view.first ? index : index - view.shown + 1;
  return first * (card + SHELF_GAP);
}
