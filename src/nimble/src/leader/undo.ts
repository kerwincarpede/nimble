import type { Leader, MenuItem } from "./types";
import { stable } from "./useLeaders";

const same = (a: unknown, b: unknown) => stable(a ?? null) === stable(b ?? null);

const at = (items: MenuItem[], key: string) => items.find((item) => item.key === key);

export function undoItems(now: MenuItem[], before: MenuItem[], after: MenuItem[]): MenuItem[] | null {
  if (same(now, after)) return before;
  let next = now;
  for (const key of new Set([...before, ...after].map((item) => item.key))) {
    const old = at(before, key);
    const made = at(after, key);
    if (same(old, made)) continue;
    const here = at(next, key);
    let back = old;
    if (!same(here, made)) {
      if (old?.type !== "submenu" || made?.type !== "submenu" || here?.type !== "submenu") return null;
      const items = undoItems(here.items, old.items, made.items);
      if (!items) return null;
      back = { ...here, items };
    }
    if (here) next = next.flatMap((item) => (item !== here ? [item] : back ? [back] : []));
    else if (back) {
      const index = before.indexOf(back);
      next = [...next.slice(0, index), back, ...next.slice(index)];
    }
  }
  return next;
}

export function undoLeaders(now: Leader[], before: Leader[], after: Leader[]): Leader[] | null {
  let next = now;
  for (const made of after) {
    const old = before.find(({ id }) => id === made.id);
    if (old && same(old.items, made.items)) continue;
    const here = next.find(({ id }) => id === made.id);
    const items = here && undoItems(here.items, old?.items ?? [], made.items);
    if (!items) return null;
    next = !old && !items.length ? next.filter((leader) => leader !== here) : next.map((leader) => (leader === here ? { ...leader, items } : leader));
  }
  return next;
}
