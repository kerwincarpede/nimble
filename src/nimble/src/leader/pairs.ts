import type { Platform } from "../runtime/types";
import { isNamedKey, keyCap } from "./menuKeys";

const ONE_COLUMN = 5;
export const ROWS_SHOWN = 8;
export const ROW_HEIGHT = 40;

/** One column up to five keys, then two balanced ones, each read downwards. */
export function pairColumns<T>(items: readonly T[]): T[][] {
  if (items.length <= ONE_COLUMN) return [[...items]];
  const rows = Math.ceil(items.length / 2);
  return [items.slice(0, rows), items.slice(rows)];
}

export interface Legend {
  text: string;
  className: string | undefined;
}

/** A key's legend, and the class that gives its column one width. */
export function legendOf(key: string, platform: Platform): Legend {
  const text = keyCap(key, platform);
  const length = [...text].length;
  const symbol = platform === "macos" && isNamedKey(key) && length === 1;
  return {
    text,
    className: symbol ? "ov-symbol"
      : length > 5 ? "ov-wide ov-widest"
      : length > 3 ? "ov-wide"
      : length === 3 ? "ov-three"
      : undefined,
  };
}
