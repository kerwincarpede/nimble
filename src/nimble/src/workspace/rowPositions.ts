export interface RowPosition {
  top: number;
  height: number;
}

export function settledRows(list: HTMLElement): RowPosition[] {
  const origin = list.getBoundingClientRect().top - list.offsetTop;
  return [...list.querySelectorAll<HTMLElement>(":scope > [data-k]")].map((row) => ({ top: origin + row.offsetTop, height: row.offsetHeight }));
}

export function dropIndex(rows: RowPosition[], from: number, y: number): number {
  const to = rows.findIndex(({ top, height }) => y < top + height / 2);
  if (to < 0) return rows.length - 1;
  return to > from ? to - 1 : to;
}
