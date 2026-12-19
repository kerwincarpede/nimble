import { opens } from "../onboarding/setup";
import type { InstalledApp } from "../workspace/api";
import { insertAt, removeAt, updateAt } from "./keymap";
import { isNamedKey } from "./menuKeys";
import type { MenuItem } from "./types";

const HYPER_PUNCTUATION = new Set(";=,-./`[\\]'".split(""));

export function hyperKey(key: string): string | null {
  if (isNamedKey(key)) return key;
  const lower = key.toLowerCase();
  return /^[a-z0-9]$/.test(lower) || HYPER_PUNCTUATION.has(key) ? lower : null;
}

export function pathsTo(items: MenuItem[], app: InstalledApp, above: string[] = []): string[][] {
  const here = items.filter((item) => opens(item, app)).map((item) => [...above, item.key]);
  const deeper = items.flatMap((item) => (item.type === "submenu" ? pathsTo(item.items, app, [...above, item.key]) : []));
  return [...here, ...deeper];
}

export function shortestFirst(paths: string[][]): string[][] {
  return [...paths].sort((a, b) => a.length - b.length);
}

export function samePath(a: readonly string[], b: readonly string[]): boolean {
  return a.length === b.length && a.every((key, index) => key === b[index]);
}

export function placeItem(items: MenuItem[], from: string[] | null, menu: string[], item: MenuItem, displaced: string | null): MenuItem[] {
  let next = displaced === null ? items : removeAt(items, [...menu, displaced])[0];
  if (from && samePath(from.slice(0, -1), menu)) return updateAt(next, from, item);
  if (from) next = removeAt(next, from)[0];
  return insertAt(next, menu, item);
}
