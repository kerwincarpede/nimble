import { stable } from "./useLeaders";

type Fields = Record<string, unknown>;

const CLASH = Symbol("clash");

const same = (a: unknown, b: unknown) => stable(a ?? null) === stable(b ?? null);
const isFields = (value: unknown): value is Fields => !!value && typeof value === "object" && !Array.isArray(value);
const isKeyed = (value: unknown): value is { key: string }[] => Array.isArray(value)
  && value.every((entry) => isFields(entry) && typeof entry.key === "string")
  && new Set(value.map(({ key }: { key: string }) => key)).size === value.length;
const byKey = (entries: { key: string }[]): Fields => Object.fromEntries(entries.map((entry) => [entry.key, entry]));

function mergeFields(base: Fields, edited: Fields, current: Fields): Fields | typeof CLASH {
  const merged: Fields = {};
  for (const name of new Set([...Object.keys(edited), ...Object.keys(current)])) {
    const value = merge(base[name], edited[name], current[name]);
    if (value === CLASH) return CLASH;
    if (value !== undefined) merged[name] = value;
  }
  return merged;
}

function merge(base: unknown, edited: unknown, current: unknown): unknown {
  if (same(edited, base)) return current;
  if (same(current, base) || same(current, edited)) return edited;
  if (isFields(edited) && isFields(current)) return mergeFields(isFields(base) ? base : {}, edited, current);
  if (isKeyed(edited) && isKeyed(current) && (base === undefined || isKeyed(base))) {
    const merged = mergeFields(byKey(base ?? []), byKey(edited), byKey(current));
    if (merged === CLASH) return CLASH;
    const order = new Set([...edited, ...current].map(({ key }) => key));
    return [...order].flatMap((key) => merged[key] ?? []);
  }
  return CLASH;
}

export function mergeEdits<T extends object>(base: T, edited: T, current: T): T | null {
  const merged = merge(base, edited, current);
  return merged === CLASH ? null : merged as T;
}
