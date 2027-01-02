import type { KeyLayout, Platform } from "../runtime/types";

const MODIFIERS: Record<Platform, { control: string; alt: string; shift: string; meta: string; hyper: string; join: string }> = {
  macos: { control: "⌃", alt: "⌥", shift: "⇧", meta: "⌘", hyper: "✦", join: "" },
  windows: { control: "Ctrl", alt: "Alt", shift: "Shift", meta: "Win", hyper: "Hyper", join: "+" },
  linux: { control: "Ctrl", alt: "Alt", shift: "Shift", meta: "Super", hyper: "Hyper", join: "+" },
};

const ALIASES: Record<string, keyof (typeof MODIFIERS)["macos"]> = {
  control: "control",
  ctrl: "control",
  alt: "alt",
  option: "alt",
  shift: "shift",
  super: "meta",
  meta: "meta",
  cmd: "meta",
  command: "meta",
  hyper: "hyper",
};

export const HYPER_PARTS = ["Control", "Alt", "Shift", "Super"] as const;

let layoutLabels: Partial<Record<string, string>> = {};

let cutPlaces: NonNullable<KeyLayout["cutPlaces"]> = {};

export function rememberKeyLabels(labels: KeyLayout["labels"], places: KeyLayout["cutPlaces"] = {}) {
  layoutLabels = labels;
  cutPlaces = places;
}

export function cutPlace(code: string): string {
  const place = cutPlaces[code.replace(/^(Key|Digit)/, "")];
  if (!place) return code;
  if (/^[A-Z]$/.test(place)) return `Key${place}`;
  return /^[0-9]$/.test(place) ? `Digit${place}` : place;
}

let characters: NonNullable<KeyLayout["characters"]> = {};

export function rememberCharacters(typed: KeyLayout["characters"] = {}) {
  characters = typed;
}

const KEYBOARD_SIGNS: Record<string, string> = { "ˆ": "^", "˜": "~" };

export function characterOf(code: string, shifted: boolean): string | null {
  const typed = characters[code.replace(/^(Key|Digit)/, "")]?.[shifted ? 1 : 0];
  return typed ? KEYBOARD_SIGNS[typed] ?? typed : null;
}

let recordedKeys: KeyLayout["recorded"] = {};
let typedKeys: NonNullable<KeyLayout["typed"]> = {};

export function rememberRecordedKeys(recorded: KeyLayout["recorded"], typed: KeyLayout["typed"] = {}) {
  recordedKeys = recorded;
  typedKeys = typed;
}

export function recordedName(code: string, key: string): string | null | undefined {
  const layouts = typedKeys[code];
  if (!layouts?.length) return recordedKeys[code];
  return (layouts.find(({ types }) => types.includes(key)) ?? layouts[0]).name;
}

export function keyName(code: string, platform: Platform): string {
  const sided = /^(Meta|Alt|Control|Shift)(Left|Right)$/.exec(code);
  if (sided) {
    const modifier = sided[1].toLowerCase() as "meta" | "alt" | "control" | "shift";
    return `${sided[2]} ${MODIFIERS[platform][modifier]}`;
  }
  if (code === "ContextMenu") return "Menu";
  if (code === "ScrollLock") return "Scroll Lock";
  if (code === "CapsLock") return platform === "macos" ? "⇪ Caps Lock" : "Caps Lock";
  const letter = /^(?:Key)?([A-Z])$/.exec(code);
  if (letter) return layoutLabels[letter[1]] ?? letter[1];
  const digit = /^Digit([0-9])$/.exec(code);
  if (digit) return digit[1];
  if (layoutLabels[code]) return layoutLabels[code];
  if (code === "Comma") return ",";
  if (code === "Period") return ".";
  if (code === "Slash") return "/";
  if (code === "Semicolon") return ";";
  if (code === "Quote") return "'";
  if (code === "Minus") return "-";
  if (code === "Equal") return "=";
  if (code === "BracketLeft") return "[";
  if (code === "BracketRight") return "]";
  if (code === "Backquote") return "`";
  if (code === "Backslash") return "\\";
  return code;
}

export function keyLabel(key: string, platform: Platform): string {
  if (!key) return "No key";
  const all = key.split("+").filter(Boolean);
  const main = all.pop() ?? "";
  const lower: string[] = all.map((part) => ALIASES[part.toLowerCase()] ?? part);
  const four = lower.length === 4 && ["control", "alt", "shift", "meta"].every((mod) => lower.includes(mod));
  const parts = platform === "macos"
    ? (four ? ["hyper"] : all)
    : all.flatMap((part) => (part.toLowerCase() === "hyper" ? [...HYPER_PARTS] : [part]));
  const names = MODIFIERS[platform];
  const mods = parts.map((part) => {
    const alias = ALIASES[part.toLowerCase()];
    return alias ? names[alias] : part;
  });
  return [...mods, keyName(main, platform)].join(mods.length ? names.join : "");
}

export function keyParts(key: string, platform: Platform): string[] {
  const all = key.split("+").filter(Boolean);
  const main = all.pop() ?? "";
  return [...all.flatMap((part) => (part.toLowerCase() === "hyper" ? [...HYPER_PARTS] : [part]))
    .map((part) => modifierLabel(part, platform)), keyName(main, platform)];
}

export function keycapLabel(key: string, platform: Platform): string {
  return keyLabel(key, platform).replace("Caps Lock", "Caps");
}

export function modifierLabel(key: string, platform: Platform): string {
  return key.split("+").map((part) => {
    const alias = ALIASES[part.toLowerCase()];
    return alias ? MODIFIERS[platform][alias] : part;
  }).join(MODIFIERS[platform].join);
}

export function settingsShortcut(platform: Platform): string {
  return platform === "macos" ? "⌘ ," : "Ctrl+,";
}
