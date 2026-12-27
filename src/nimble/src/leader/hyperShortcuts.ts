import { isNamedKey } from "./menuKeys";

export function hyperShortcutKey(key: string): string | null {
  if (/^[a-z]$/i.test(key)) return `Key${key.toUpperCase()}`;
  if (/^[0-9]$/.test(key)) return `Digit${key}`;
  if (isNamedKey(key)) return key;
  const punctuation: Record<string, string> = {
    ";": "Semicolon", "=": "Equal", ",": "Comma", "-": "Minus",
    ".": "Period", "/": "Slash", "`": "Backquote", "[": "BracketLeft",
    "\\": "Backslash", "]": "BracketRight", "'": "Quote",
  };
  return punctuation[key] ?? null;
}

const PUNCTUATION = new Set(";=,-./`[\\]'".split(""));

export function hyperKey(key: string): string | null {
  if (isNamedKey(key)) return key;
  const lower = key.toLowerCase();
  return /^[a-z0-9]$/.test(lower) || PUNCTUATION.has(key) ? lower : null;
}
