import type { Platform } from "../runtime/types";
import { keyCap, keySpoken } from "./menuKeys";

export type Zone = "function" | "typing" | "navigation" | "numpad";

export interface Slot {
  code: string;
  key: string | null;
  cap: string;
  name: string;
  x: number;
  y: number;
  w: number;
  h: number;
  zone: Zone;
  reserved?: string;
}

export const LAYOUT_SIZE = { width: 22.5, height: 6.5 } as const;

export type Keyboard =
  | "macbook"
  | "magic"
  | "magic-numpad"
  | "laptop"
  | "sixty"
  | "sixty-five"
  | "seventy-five"
  | "tenkeyless"
  | "ninety-six"
  | "full";

export type KeyboardGroup = "Apple" | "Generic";

export interface KeyboardChoice {
  id: Keyboard;
  name: string;
  short?: string;
  about: string;
  group?: KeyboardGroup;
}

const GENERIC: KeyboardChoice[] = [
  { id: "sixty", name: "60%", about: "Typing keys only, Esc in place of `" },
  { id: "sixty-five", name: "65%", about: "Adds arrows and a navigation column" },
  { id: "seventy-five", name: "75%", about: "Adds a function row, packed tight" },
  { id: "tenkeyless", name: "Tenkeyless (80%)", short: "Tenkeyless", about: "Function row, arrows and navigation keys" },
  { id: "ninety-six", name: "96%", about: "A packed keypad beside the arrows" },
  { id: "full", name: "Full size (100%)", short: "Full size", about: "Navigation keys and numpad" },
];

const PC: KeyboardChoice[] = [{ id: "laptop", name: "Laptop", about: "Function row and arrows" }, ...GENERIC];

export const KEYBOARDS: Record<Platform, KeyboardChoice[]> = {
  macos: [
    { id: "macbook", name: "MacBook keyboard", about: "Built in, with Touch ID", group: "Apple" },
    { id: "magic", name: "Magic Keyboard", about: "Function row, arrows and navigation keys", group: "Apple" },
    { id: "magic-numpad", name: "Magic Keyboard with Numeric Keypad", short: "Magic Keyboard + Keypad", about: "F1 to F19, navigation keys and keypad", group: "Apple" },
    ...GENERIC.map((choice): KeyboardChoice => ({ ...choice, group: "Generic" })),
  ],
  windows: PC,
  linux: PC,
};

const DEFAULT_KEYBOARD: Record<Platform, Keyboard> = { macos: "magic-numpad", windows: "full", linux: "full" };

export function defaultKeyboard(platform: Platform): Keyboard {
  return DEFAULT_KEYBOARD[platform];
}

export function keyboardFor(platform: Platform, stored: string | null): Keyboard {
  return KEYBOARDS[platform].find(({ id }) => id === stored)?.id ?? defaultKeyboard(platform);
}

type Spec = [code: string, key: string | null, x: number, w?: number, cap?: string, name?: string, h?: number];

const row = (y: number, zone: Zone, platform: Platform, specs: Spec[]): Slot[] =>
  specs.map(([code, key, x, w = 1, cap, name, h = 1]) => ({
    code,
    key,
    cap: cap ?? (key ? keyCap(key, platform) : code),
    name: name ?? (key ? keySpoken(key, platform) : cap ?? code),
    x,
    y,
    w,
    h,
    zone,
  }));

const chars = (codes: string[], keys: string, x: number): Spec[] => codes.map((code, i) => [code, keys[i], x + i]);

const letters = (keys: string, x: number): Spec[] => chars([...keys].map((ch) => `Key${ch.toUpperCase()}`), keys, x);

const fn = (n: number, x: number, h = 1): Spec => [`F${n}`, `F${n}`, x, 1, undefined, undefined, h];

function modifiers(platform: Platform) {
  const mac = platform === "macos";
  const meta = { macos: "⌘", windows: "Win", linux: "Super" }[platform];
  return {
    mac,
    meta,
    metaName: meta === "Win" ? "Windows" : "Super",
    alt: mac ? "⌥" : "Alt",
    ctrl: mac ? "⌃" : "Ctrl",
  };
}

function typingRows(platform: Platform, top: number): Slot[] {
  const { mac } = modifiers(platform);
  return [
    ...row(top, "typing", platform, [
      ...chars(["Backquote", "Digit1", "Digit2", "Digit3", "Digit4", "Digit5", "Digit6", "Digit7", "Digit8", "Digit9", "Digit0", "Minus", "Equal"], "`1234567890-=", 0),
      ["Backspace", "Backspace", 13, 2],
    ]),
    ...row(top + 1, "typing", platform, [
      ["Tab", "Tab", 0, 1.5],
      ...letters("qwertyuiop", 1.5),
      ...chars(["BracketLeft", "BracketRight", "Backslash"], "[]\\", 11.5),
    ]),
    ...row(top + 2, "typing", platform, [
      ["CapsLock", null, 0, 1.75, mac ? "⇪" : "Caps", "Caps Lock"],
      ...letters("asdfghjkl", 1.75),
      ...chars(["Semicolon", "Quote"], ";'", 10.75),
      ["Enter", "Enter", 12.75, 2.25],
    ]),
    ...row(top + 3, "typing", platform, [
      ["ShiftLeft", null, 0, 2.25, mac ? "⇧" : "Shift", "Shift"],
      ...letters("zxcvbnm", 2.25),
      ...chars(["Comma", "Period", "Slash"], ",./", 9.25),
      ["ShiftRight", null, 12.25, 2.75, mac ? "⇧" : "Shift", "Right Shift"],
    ]),
  ];
}

function keep(slots: Slot[]): Slot[] {
  return slots.map((slot) =>
    slot.key === "Escape" ? { ...slot, key: null, reserved: "Close" } : slot.key === "Backspace" ? { ...slot, key: null, reserved: "Back" } : slot,
  );
}

export function keyboardLayout(platform: Platform): Slot[] {
  return keep([...deskBoard(platform), ...numpad(platform)]);
}

export interface Board {
  slots: Slot[];
  width: number;
  height: number;
}

export function keyboardBoard(platform: Platform, keyboard: Keyboard): Board {
  switch (keyboardFor(platform, keyboard)) {
    case "macbook":
    case "laptop":
      return { slots: keep(laptopBoard(platform)), width: 15, height: LAPTOP_HEIGHT };
    case "magic":
      return { slots: keep(deskBoard(platform)), width: 18.25, height: LAYOUT_SIZE.height };
    case "sixty":
      return { slots: keep(sixtyBoard(platform)), width: 15, height: 5 };
    case "sixty-five":
      return { slots: keep(sixtyFiveBoard(platform)), width: 16, height: 5 };
    case "seventy-five":
      return { slots: keep(seventyFiveBoard(platform)), width: 16, height: COMPACT_TOP + 5 };
    case "tenkeyless":
      return { slots: keep(deskBoard(platform, true)), width: 18.25, height: LAYOUT_SIZE.height };
    case "ninety-six":
      return { slots: keep(ninetySixBoard(platform)), width: 19, height: COMPACT_TOP + 5 };
    case "full":
      return platform === "macos" ? { slots: keep([...deskBoard(platform, true), ...numpad(platform, true)]), ...LAYOUT_SIZE } : { slots: keyboardLayout(platform), ...LAYOUT_SIZE };
    default:
      return { slots: keyboardLayout(platform), ...LAYOUT_SIZE };
  }
}

const COMPACT_TOP = 1.25;

/** The number row on a 60% or 65% board starts with Esc where ` sits on larger ones. */
function escapeFirst(slots: Slot[], platform: Platform): Slot[] {
  return slots.map((slot) => (slot.code === "Backquote" ? row(slot.y, "typing", platform, [["Escape", "Escape", 0]])[0] : slot));
}

/** Shortens right Shift so the up arrow fits beside it, as compact ANSI boards do. */
function shortShift(slots: Slot[]): Slot[] {
  return slots.map((slot) => (slot.code === "ShiftRight" ? { ...slot, w: 1.75 } : slot));
}

/** The ANSI bottom row: eight 1.25 keys around the space bar, or three narrow keys on the right when arrows follow. */
function ansiBottom(platform: Platform, y: number, compact: boolean): Slot[] {
  const { mac, meta, metaName, alt, ctrl } = modifiers(platform);
  const left: Spec[] = mac
    ? [
        ["ControlLeft", null, 0, 1.25, ctrl, "Control"],
        ["AltLeft", null, 1.25, 1.25, alt, "Option"],
        ["MetaLeft", null, 2.5, 1.25, meta, "Command"],
      ]
    : [
        ["ControlLeft", null, 0, 1.25, ctrl, "Control"],
        ["MetaLeft", null, 1.25, 1.25, meta, metaName],
        ["AltLeft", null, 2.5, 1.25, alt, "Alt"],
      ];
  const fnKey: Spec = ["Fn", null, 0, 1, mac ? "fn" : "Fn", "Fn"];
  const right: Spec[] = compact
    ? [
        [mac ? "MetaRight" : "AltRight", null, 10, 1, mac ? meta : alt, mac ? "Right Command" : "Right Alt"],
        [fnKey[0], null, 11, 1, fnKey[4], fnKey[5]],
        ["ControlRight", null, 12, 1, ctrl, "Right Control"],
      ]
    : mac
      ? [
          ["MetaRight", null, 10, 1.25, meta, "Right Command"],
          ["AltRight", null, 11.25, 1.25, alt, "Right Option"],
          [fnKey[0], null, 12.5, 1.25, fnKey[4], fnKey[5]],
          ["ControlRight", null, 13.75, 1.25, ctrl, "Right Control"],
        ]
      : [
          ["AltRight", null, 10, 1.25, alt, "Right Alt"],
          ["MetaRight", null, 11.25, 1.25, meta, `Right ${metaName}`],
          ["ContextMenu", null, 12.5, 1.25, "Menu", "Menu"],
          ["ControlRight", null, 13.75, 1.25, ctrl, "Right Control"],
        ];
  return row(y, "typing", platform, [...left, ["Space", "Space", 3.75, 6.25], ...right]);
}

function arrowKeys(platform: Platform, y: number, x: number): Slot[] {
  return [
    ...row(y, "navigation", platform, [["ArrowUp", "ArrowUp", x + 1]]),
    ...row(y + 1, "navigation", platform, [["ArrowLeft", "ArrowLeft", x], ["ArrowDown", "ArrowDown", x + 1], ["ArrowRight", "ArrowRight", x + 2]]),
  ];
}

function sixtyBoard(platform: Platform): Slot[] {
  return [...escapeFirst(typingRows(platform, 0), platform), ...ansiBottom(platform, 4, false)];
}

function sixtyFiveBoard(platform: Platform): Slot[] {
  return [
    ...shortShift(escapeFirst(typingRows(platform, 0), platform)),
    ...ansiBottom(platform, 4, true),
    ...row(0, "navigation", platform, [["Delete", "Delete", 15]]),
    ...row(1, "navigation", platform, [["PageUp", "PageUp", 15]]),
    ...row(2, "navigation", platform, [["PageDown", "PageDown", 15]]),
    ...row(3, "navigation", platform, [["End", "End", 15]]),
    ...arrowKeys(platform, 3, 13),
  ];
}

function compactFunctionRow(platform: Platform): Slot[] {
  return row(0, "function", platform, [["Escape", "Escape", 0], ...Array.from({ length: 12 }, (_, i) => fn(i + 1, 1.25 + i))]);
}

function seventyFiveBoard(platform: Platform): Slot[] {
  const top = COMPACT_TOP;
  return [
    ...compactFunctionRow(platform),
    ...row(0, "navigation", platform, [["Delete", "Delete", 15]]),
    ...shortShift(typingRows(platform, top)),
    ...ansiBottom(platform, top + 4, true),
    ...row(top, "navigation", platform, [["Home", "Home", 15]]),
    ...row(top + 1, "navigation", platform, [["PageUp", "PageUp", 15]]),
    ...row(top + 2, "navigation", platform, [["PageDown", "PageDown", 15]]),
    ...row(top + 3, "navigation", platform, [["End", "End", 15]]),
    ...arrowKeys(platform, top + 3, 13),
  ];
}

function ninetySixBoard(platform: Platform): Slot[] {
  const top = COMPACT_TOP;
  const num = (code: string, x: number, cap: string, h = 1): Spec => [code, code, x, 1, cap, undefined, h];
  return [
    ...compactFunctionRow(platform),
    ...row(0, "navigation", platform, [["Insert", "Insert", 14], ["Delete", "Delete", 15], ["Home", "Home", 16], ["End", "End", 17], ["PageUp", "PageUp", 18]]),
    ...shortShift(typingRows(platform, top)),
    ...ansiBottom(platform, top + 4, true),
    ...arrowKeys(platform, top + 3, 13),
    ...row(top, "numpad", platform, [["NumLock", null, 15, 1, "Num", "Num Lock"], num("NumpadDivide", 16, "÷"), num("NumpadMultiply", 17, "×"), num("NumpadSubtract", 18, "−")]),
    ...row(top + 1, "numpad", platform, [num("Numpad7", 15, "7"), num("Numpad8", 16, "8"), num("Numpad9", 17, "9"), num("NumpadAdd", 18, "+", 2)]),
    ...row(top + 2, "numpad", platform, [num("Numpad4", 15, "4"), num("Numpad5", 16, "5"), num("Numpad6", 17, "6")]),
    ...row(top + 3, "numpad", platform, [num("Numpad1", 15, "1"), num("Numpad2", 16, "2"), num("Numpad3", 17, "3"), num("NumpadEnter", 18, "Enter", 2)]),
    ...row(top + 4, "numpad", platform, [num("Numpad0", 16, "0"), num("NumpadDecimal", 17, ".")]),
  ];
}

const LAPTOP_FN = 0.7;
const LAPTOP_TOP = 0.95;
const LAPTOP_HEIGHT = LAPTOP_TOP + 5;

function laptopBoard(platform: Platform): Slot[] {
  const { mac, meta, metaName, alt, ctrl } = modifiers(platform);
  const y = LAPTOP_TOP + 4;
  const half = 0.5;
  const arrows: Spec[] = [
    ["ArrowLeft", "ArrowLeft", 12, 1, undefined, undefined, half],
    ["ArrowDown", "ArrowDown", 13, 1, undefined, undefined, half],
    ["ArrowRight", "ArrowRight", 14, 1, undefined, undefined, half],
  ];
  return [
    ...row(0, "function", platform, mac
      ? [
          ["Escape", "Escape", 0, 1.5, undefined, undefined, LAPTOP_FN],
          ...Array.from({ length: 12 }, (_, i) => fn(i + 1, 1.5 + i, LAPTOP_FN)),
          ["TouchID", null, 13.5, 1.5, "Touch ID", "Touch ID", LAPTOP_FN],
        ]
      : [
          ["Escape", "Escape", 0, 1, undefined, undefined, LAPTOP_FN],
          ...Array.from({ length: 12 }, (_, i) => fn(i + 1, 1 + i, LAPTOP_FN)),
          ["Insert", "Insert", 13, 1, undefined, undefined, LAPTOP_FN],
          ["Delete", "Delete", 14, 1, undefined, undefined, LAPTOP_FN],
        ]),
    ...typingRows(platform, LAPTOP_TOP),
    ...row(y, "typing", platform, mac
      ? [
          ["Fn", null, 0, 1, "fn", "Fn"],
          ["ControlLeft", null, 1, 1, ctrl, "Control"],
          ["AltLeft", null, 2, 1, alt, "Option"],
          ["MetaLeft", null, 3, 1.25, meta, "Command"],
          ["Space", "Space", 4.25, 5.25],
          ["MetaRight", null, 9.5, 1.25, meta, "Right Command"],
          ["AltRight", null, 10.75, 1, alt, "Right Option"],
        ]
      : [
          ["ControlLeft", null, 0, 1, ctrl, "Control"],
          ["Fn", null, 1, 1, "Fn", "Fn"],
          ["MetaLeft", null, 2, 1, meta, metaName],
          ["AltLeft", null, 3, 1, alt, "Alt"],
          ["Space", "Space", 4, 5.5],
          ["AltRight", null, 9.5, 1, alt, "Right Alt"],
          ["ControlRight", null, 10.5, 1.25, ctrl, "Right Control"],
        ]),
    ...row(y, "navigation", platform, [["ArrowUp", "ArrowUp", 13, 1, undefined, undefined, half]]),
    ...row(y + half, "navigation", platform, arrows),
  ];
}

function deskBoard(platform: Platform, generic = false): Slot[] {
  const { meta, metaName, alt, ctrl } = modifiers(platform);
  const mac = platform === "macos" && !generic;
  if (generic && platform === "macos") {
    return [...deskBoard("linux").filter((slot) => slot.y !== 5.5 || slot.zone !== "typing").map((slot) => withCaps(slot, platform)), ...ansiBottom(platform, 5.5, false)];
  }
  return [
    ...row(0, "function", platform, [
      ["Escape", "Escape", 0],
      ...[1, 2, 3, 4].map((n, i) => fn(n, 2 + i)),
      ...[5, 6, 7, 8].map((n, i) => fn(n, 6.5 + i)),
      ...[9, 10, 11, 12].map((n, i) => fn(n, 11 + i)),
    ]),
    ...row(
      0,
      "navigation",
      platform,
      mac
        ? [fn(13, 15.25), fn(14, 16.25), fn(15, 17.25)]
        : [["PrintScreen", null, 15.25, 1, "PrtSc", "Print Screen"], ["ScrollLock", null, 16.25, 1, "ScrLk", "Scroll Lock"], ["Pause", null, 17.25, 1, "Pause"]],
    ),
    ...typingRows(platform, 1.5),
    ...row(
      5.5,
      "typing",
      platform,
      mac
        ? [
            ["ControlLeft", null, 0, 1.25, ctrl, "Control"],
            ["AltLeft", null, 1.25, 1.25, alt, "Option"],
            ["MetaLeft", null, 2.5, 1.25, meta, "Command"],
            ["Space", "Space", 3.75, 6.25],
            ["MetaRight", null, 10, 1.25, meta, "Right Command"],
            ["AltRight", null, 11.25, 1.25, alt, "Right Option"],
            ["ControlRight", null, 12.5, 1.25, ctrl, "Right Control"],
          ]
        : [
            ["ControlLeft", null, 0, 1.25, ctrl, "Control"],
            ["MetaLeft", null, 1.25, 1.25, meta, metaName],
            ["AltLeft", null, 2.5, 1.25, alt, "Alt"],
            ["Space", "Space", 3.75, 6.25],
            ["AltRight", null, 10, 1.25, alt, "Right Alt"],
            ["MetaRight", null, 11.25, 1.25, meta, `Right ${metaName}`],
            ["ContextMenu", null, 12.5, 1.25, "Menu", "Menu"],
            ["ControlRight", null, 13.75, 1.25, ctrl, "Right Control"],
          ],
    ),
    ...row(1.5, "navigation", platform, [
      mac ? ["Fn", null, 15.25, 1, "fn", "Fn"] : ["Insert", "Insert", 15.25],
      ["Home", "Home", 16.25],
      ["PageUp", "PageUp", 17.25],
    ]),
    ...row(2.5, "navigation", platform, [["Delete", "Delete", 15.25], ["End", "End", 16.25], ["PageDown", "PageDown", 17.25]]),
    ...row(4.5, "navigation", platform, [["ArrowUp", "ArrowUp", 16.25]]),
    ...row(5.5, "navigation", platform, [["ArrowLeft", "ArrowLeft", 15.25], ["ArrowDown", "ArrowDown", 16.25], ["ArrowRight", "ArrowRight", 17.25]]),
  ];
}

/** Puts this platform's cap and spoken name on a key laid out for another platform. */
function withCaps(slot: Slot, platform: Platform): Slot {
  if (slot.zone === "typing" && (slot.code.startsWith("Shift") || slot.code === "CapsLock")) {
    const typing = typingRows(platform, slot.y).find((other) => other.code === slot.code);
    return typing ? { ...slot, cap: typing.cap, name: typing.name } : slot;
  }
  return slot.key ? { ...slot, cap: keyCap(slot.key, platform), name: keySpoken(slot.key, platform) } : slot;
}

function numpad(platform: Platform, generic = false): Slot[] {
  if (generic && platform === "macos") return numpad("linux");
  const num = (code: string, x: number, cap: string, w = 1, h = 1): Spec => [code, code, x, w, cap, undefined, h];
  const digits = (y: number, from: number): Slot[] =>
    row(y, "numpad", platform, [0, 1, 2].map((i) => num(`Numpad${from + i}`, 18.5 + i, String(from + i))));
  const bottom = [
    ...digits(3.5, 4),
    ...digits(4.5, 1),
    ...row(5.5, "numpad", platform, [num("Numpad0", 18.5, "0", 2), num("NumpadDecimal", 20.5, ".")]),
  ];
  if (platform === "macos" && !generic) {
    return [
      ...row(0, "numpad", platform, [16, 17, 18, 19].map((n, i): Spec => [`F${n}`, `F${n}`, 18.5 + i])),
      ...row(1.5, "numpad", platform, [
        ["NumLock", null, 18.5, 1, "clear", "Clear"],
        num("NumpadEqual", 19.5, "="),
        num("NumpadDivide", 20.5, "/"),
        num("NumpadMultiply", 21.5, "*"),
      ]),
      ...digits(2.5, 7),
      ...row(2.5, "numpad", platform, [num("NumpadSubtract", 21.5, "−")]),
      ...row(3.5, "numpad", platform, [num("NumpadAdd", 21.5, "+")]),
      ...row(4.5, "numpad", platform, [num("NumpadEnter", 21.5, "↩", 1, 2)]),
      ...bottom,
    ];
  }
  return [
    ...row(1.5, "numpad", platform, [
      ["NumLock", null, 18.5, 1, "Num", "Num Lock"],
      num("NumpadDivide", 19.5, "÷"),
      num("NumpadMultiply", 20.5, "×"),
      num("NumpadSubtract", 21.5, "−"),
    ]),
    ...digits(2.5, 7),
    ...row(2.5, "numpad", platform, [num("NumpadAdd", 21.5, "+", 1, 2)]),
    ...row(4.5, "numpad", platform, [num("NumpadEnter", 21.5, "Enter", 1, 2)]),
    ...bottom,
  ];
}

export function triggerCode(trigger: string): string {
  const main = trigger.split("+").filter(Boolean).pop() ?? "";
  if (/^[A-Za-z]$/.test(main)) return `Key${main.toUpperCase()}`;
  if (/^[0-9]$/.test(main)) return `Digit${main}`;
  return main;
}
