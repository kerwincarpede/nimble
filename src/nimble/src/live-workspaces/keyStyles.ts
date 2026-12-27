import { keyName } from "../app/keys";
import type { KeyLayout, Platform } from "../runtime/types";
import { BACK_KEYS, chordId, commandFor, describe, directKeys, DIGITS, MODIFIER_ORDER, PANEL_COMMANDS, parseDesk, RESERVED, setToggle, toggleState, workspaceLayer, WINDOW_NAMES, type KeyCell, type KeyModifiers, type WindowCommand } from "./keyBindings";
import type { ShortcutValue, TilingSettings } from "./tiling";

export type TilingStyle = "vim" | "scrolling";
export type StyleId = TilingStyle | "snap" | "none";
export type StyleModifier = "Alt" | "Control+Alt" | "Control+Alt+Super";
export type KeyGroup = "Windows" | "Workspaces" | "Displays" | "Layouts & modes" | "Service mode" | "Mouse" | "Other";

export const HYPER: StyleModifier = "Control+Alt+Super";
export const GROUPS: KeyGroup[] = ["Windows", "Workspaces", "Displays", "Layouts & modes", "Service mode", "Mouse", "Other"];
export const TILING_STYLES: TilingStyle[] = ["vim", "scrolling"];
export const DEFAULT_STYLE: TilingStyle = "vim";

export const STYLE_NAMES: Record<StyleId, string> = {
  vim: "Vim", scrolling: "Scrolling", snap: "Snap keys", none: "No keys",
};

export const STYLE_HINTS: Record<StyleId, string> = {
  vim: "H J K L, on the home row",
  scrolling: "H J K L, with windows in columns",
  snap: "Halves, corners and thirds",
  none: "Place windows yourself",
};

export const STYLE_ABOUT: Record<StyleId, string> = {
  vim: "Nimble fits every window on the screen, side by side.",
  scrolling: "One window sits in the centre. Its neighbours show at each side.",
  snap: "Windows stay where you put them until you press a key.",
  none: "Window management stays off.",
};

export const NO_LAYOUT: KeyLayout = { labels: {}, missing: [], modifierTypes: false, question: null, gnome: false, places: {}, recorded: {} };

export interface StyleContext {
  platform: Platform;
  layout: KeyLayout;
  portal: boolean;
  workspaces: string[];
  labels?: string[];
  leaderKeys: { name: string; key: string }[];
  hyperKey?: string;
}

export interface StyleChoice {
  style: StyleId;
  modifier: StyleModifier;
}

export interface StyleKey {
  group: KeyGroup;
  label: string;
  chord: string;
  command: string;
  sharedWith?: string;
}

export interface BoundKey extends StyleKey {
  own?: boolean;
  value?: ShortcutValue;
}

export interface SkippedKey extends StyleKey {
  reason: string;
  by: "desktop" | "leader" | "own" | "keyboard";
}

export interface Clash {
  id: string;
  service?: boolean;
  chord: string;
  label: string;
  own: string;
  movedTo?: string;
}

export interface StylePlan {
  bound: BoundKey[];
  skipped: SkippedKey[];
  clashes: Clash[];
}

export const DIRECTIONS = ["left", "down", "up", "right"] as const;
export type StyleDirection = typeof DIRECTIONS[number];

export const ACCENT_KEYS = ["I", "U", "E", "N", "Backquote"];

export function defaultModifier(platform: Platform, layout: KeyLayout, style: StyleId = DEFAULT_STYLE): StyleModifier {
  return style === "snap" || (platform === "macos" && layout.modifierTypes) ? "Control+Alt" : "Alt";
}

export function modifiersFor(platform: Platform, style: StyleId): StyleModifier[] {
  if (style === "snap") return ["Control+Alt"];
  return platform === "macos" ? ["Alt", HYPER, "Control+Alt"] : ["Alt"];
}

export function joinChord(...parts: string[]): string {
  const all = parts.flatMap((part) => part.split("+")).filter(Boolean);
  const main = all.pop() ?? "";
  const held = new Set(all.map((part) => part.toLowerCase()));
  const names: Record<string, string> = { control: "Control", alt: "Alt", shift: "Shift", super: "Super" };
  return [...MODIFIER_ORDER.filter((part) => held.has(part)).map((part) => names[part]), main].join("+");
}

export function directionKeys(style: StyleId, context: Pick<StyleContext, "platform" | "layout">): Record<StyleDirection, string> {
  const keys = style === "snap"
    ? usesGnomeSnap(context) ? ["H", "PageDown", "PageUp", "L"] : ["ArrowLeft", "ArrowDown", "ArrowUp", "ArrowRight"]
    : ["H", "J", "K", "L"];
  return Object.fromEntries(DIRECTIONS.map((direction, index) => [direction, keys[index]])) as Record<StyleDirection, string>;
}

function usesGnomeSnap({ platform, layout }: Pick<StyleContext, "platform" | "layout">): boolean {
  return platform === "linux" && layout.gnome;
}

export function takesBarKeys({ platform, layout, portal }: Pick<StyleContext, "platform" | "layout" | "portal">): boolean {
  return platform !== "windows" && (!portal || layout.gnome);
}

export function moveModifier({ style, modifier }: StyleChoice, platform: Platform): string {
  const usesControl = style === "scrolling" && platform !== "windows" && !modifier.includes("Control");
  return `${modifier}+${usesControl ? "Control" : "Shift"}`;
}

export function workspaceModifiers(choice: StyleChoice | null, platform: Platform): KeyModifiers {
  const tiling: StyleChoice = choice && (TILING_STYLES as StyleId[]).includes(choice.style) ? choice : { style: DEFAULT_STYLE, modifier: "Alt" };
  return { go: tiling.modifier, send: joinChord(moveModifier(tiling, platform), "X").slice(0, -2) };
}

export function undoKey(style: StyleId, platform: Platform): string {
  if (platform !== "windows") return "Z";
  return style === "scrolling" ? "Y" : "U";
}

export function snapLetterModifier(key: string, { platform, layout }: Pick<StyleContext, "platform" | "layout">): string {
  const shifted = (platform === "windows" && layout.modifierTypes) || (platform === "linux" && key === "T");
  return shifted ? "Control+Alt+Shift" : "Control+Alt";
}

export function isQuestion(chord: string, command: string | undefined, layout: KeyLayout): boolean {
  const parts = chord.split("+");
  return command === "show-keys" && !!layout.question && parts.includes("Shift") && canonicalKey(chord) === canonicalKey(layout.question);
}

const placesByKey = new WeakMap<KeyLayout, Map<string, number>>();

export function placeId(chord: string, layout: KeyLayout): string {
  let places = placesByKey.get(layout);
  if (!places) {
    places = new Map(Object.entries(layout.places ?? {}).map(([key, place]) => [canonicalKey(key), place ?? 0]));
    placesByKey.set(layout, places);
  }
  const parts = chordId(chord).split("+");
  const place = places.get(parts[parts.length - 1]);
  return place === undefined ? parts.join("+") : [...parts.slice(0, -1), `#${place}`].join("+");
}

interface WantedKey extends StyleKey {
  or: string[];
}

function claimOrder({ chord, command }: StyleKey): number {
  if (command === "show-keys") return 3;
  const main = chord.split("+").pop() ?? "";
  if (main === "0") return 2;
  return PUNCTUATION.has(main) ? 1 : 0;
}

const PUNCTUATION = new Set(["Comma", "Period", "Slash", "Semicolon", "Quote", "Minus", "Equal", "BracketLeft", "BracketRight", "Backslash", "Backquote"]);

function settle(wanted: WantedKey[], layout: KeyLayout): StyleKey[] {
  const claimed = new Map<string, string>();
  const settled = new Map<WantedKey, StyleKey>();
  for (const key of [...wanted].sort((a, b) => claimOrder(a) - claimOrder(b))) {
    const { or, ...plain } = key;
    const place = (chord: string) => `${key.group === "Service mode"} ${placeId(chord, layout)}`;
    const free = [key.chord, ...or].find((chord) => !claimed.has(place(chord)) && !layout.missing.includes(chord.split("+").pop() ?? ""));
    const chord = free ?? key.chord;
    const sharedWith = claimed.get(place(chord));
    if (!sharedWith) claimed.set(place(chord), key.label);
    settled.set(key, { ...plain, chord, ...(sharedWith && { sharedWith }) });
  }
  return wanted.map((key) => settled.get(key)!);
}

const SNAP_LETTERS: [string, WindowCommand][] = [
  ["U", "snap top-left"], ["I", "snap top-right"], ["J", "snap bottom-left"], ["K", "snap bottom-right"],
  ["D", "snap left-third"], ["F", "snap middle-third"], ["G", "snap right-third"],
  ["E", "snap left-two-thirds"], ["T", "snap right-two-thirds"], ["C", "snap centre"],
];

const PANEL_KEYS: [string, WindowCommand][] = [
  ["A", "bar-panel ai"], ["P", "bar-panel cpu"], ["M", "bar-panel memory"], ["B", "bar-panel battery"], ["V", "bar-panel volume"], ["D", "bar-panel clock"], ["W", "bar-panel overview"],
];

const ARROW_KEYS: Record<StyleDirection, string> = { left: "ArrowLeft", down: "ArrowDown", up: "ArrowUp", right: "ArrowRight" };

type SavedKey = [string, ShortcutValue];

function opensPanel({ command }: Pick<StyleKey, "command">): boolean {
  return (PANEL_COMMANDS as readonly string[]).includes(command);
}

function labelKeys(choice: StyleChoice, context: StyleContext, settled: StyleKey[], saved: SavedKey[], present: SavedKey[]): Map<number, string> {
  const { layout, workspaces, labels = [] } = context;
  const { go, send } = workspaceModifiers(choice, context.platform);
  const claimed = new Set(settled.filter((key) => key.group !== "Service mode" && !opensPanel(key)).map((key) => placeId(key.chord, layout)));
  const held = new Map(saved.map(([chord, value]) => [placeId(chord, layout), value]));
  const now = new Map(present.map(([chord, value]) => [chordId(chord), value]));
  const chords = (name: string, key: string) => [
    { chord: joinChord(go, key), command: commandFor({ kind: "switch", workspace: name }, "workspace-", true) },
    { chord: joinChord(send, key), command: commandFor({ kind: "send", workspace: name }, "workspace-", true) },
  ];
  const free = (name: string, key: string) => chords(name, key).every(({ chord, command }) => {
    const value = held.get(placeId(chord, layout));
    return !claimed.has(placeId(chord, layout)) && (value === undefined || same(value, command))
      && !unavailable({ group: "Workspaces", label: "", chord, command }, context, new Set());
  });
  const bound = (name: string, key: string) => {
    const { chord, command } = chords(name, key)[0];
    const value = now.get(chordId(chord));
    return value !== undefined && same(value, command);
  };
  const keys = new Map<number, string>();
  const claim = (index: number, name: string, key: string) => {
    keys.set(index, key);
    for (const { chord } of chords(name, key)) claimed.add(placeId(chord, layout));
  };
  const waiting = workspaces.flatMap((name, index) => labels[index] !== undefined && labels[index] !== String(index + 1) ? [{ name, index, label: labels[index] }] : []);
  const displaced = waiting.filter(({ name, index, label }) => {
    if (!/^[A-Z0-9]$/.test(label) || !free(name, label)) return true;
    claim(index, name, label);
    return false;
  });
  for (const { name, index } of displaced) {
    const digits = DIGITS.filter((digit) => !labels.includes(digit) && free(name, digit));
    const digit = digits.find((each) => bound(name, each)) ?? digits[0];
    if (digit) claim(index, name, digit);
  }
  return keys;
}

export function styleKeys(choice: StyleChoice, context: StyleContext, saved: SavedKey[] = [], present = saved): StyleKey[] {
  const { style, modifier } = choice;
  if (style === "none") return [];
  const { platform, layout, workspaces, labels = [] } = context;
  const keys: WantedKey[] = [];
  const put = (group: KeyGroup, chord: string, command: string, label: string, or: string[] = []) =>
    keys.push({ group, chord: joinChord(chord), command, label, or: or.map((other) => joinChord(other)) });
  const window = (group: KeyGroup, chord: string, command: WindowCommand, label = WINDOW_NAMES[command], or: string[] = []) => put(group, chord, command, label, or);
  const directions = directionKeys(style, context);
  const shifted = `${modifier}+Shift`;
  const help = () => {
    const [first, ...others] = [...(layout.question && layout.question !== "Slash" ? [layout.question] : []), "Slash", "Backslash", "F1"];
    window("Other", `${shifted}+${first}`, "show-keys", "Show my keys", others.map((key) => `${shifted}+${key}`));
  };

  if (style === "snap") {
    const halves = { left: "snap left", down: "snap bottom", up: "snap top", right: "snap right" } as const;
    for (const direction of DIRECTIONS) window("Windows", `${modifier}+${directions[direction]}`, halves[direction]);
    window("Windows", `${modifier}+Enter`, "snap maximise");
    for (const [key, command] of SNAP_LETTERS) window("Windows", `${snapLetterModifier(key, context)}+${key}`, command);
    const types = platform === "windows" && layout.modifierTypes;
    window("Windows", `${modifier}+${types ? "PageDown" : "Minus"}`, "snap shrink", "Shrink");
    window("Windows", `${modifier}+${types ? "PageUp" : "Equal"}`, "snap grow", "Grow");
    window("Windows", `${modifier}+Backspace`, "snap restore", "Restore");
    const across = `${modifier}+${platform === "macos" ? "Super" : "Shift"}`;
    window("Displays", `${across}+${directions.left}`, "snap previous-display", "Previous display");
    window("Displays", `${across}+${directions.right}`, "snap next-display", "Next display");
    help();
    return settle(keys, layout);
  }

  const scrolling = style === "scrolling";
  const barKeys = takesBarKeys(context);
  const move = moveModifier(choice, platform);
  for (const direction of DIRECTIONS) window("Windows", `${modifier}+${directions[direction]}`, `focus ${direction}`);
  for (const direction of DIRECTIONS) window("Windows", `${move}+${directions[direction]}`, `move ${direction}`);
  if (scrolling) {
    window("Windows", `${modifier}+BracketLeft`, "column take-in");
    window("Windows", `${modifier}+BracketRight`, "column take-out");
    window("Windows", `${modifier}+Minus`, "resize shrink", "Narrow column");
    window("Windows", `${modifier}+Equal`, "resize grow", "Widen column");
    window("Windows", `${modifier}+R`, "column cycle-width");
    window("Windows", `${modifier}+F`, "column maximise");
    window("Windows", `${modifier}+C`, "column centre");
  } else {
    window("Windows", `${modifier}+BracketLeft`, "previous");
    window("Windows", `${modifier}+BracketRight`, "next");
    window("Windows", `${modifier}+Minus`, "resize shrink");
    window("Windows", `${modifier}+Equal`, "resize grow");
  }
  if (!scrolling) {
    window("Windows", `${modifier}+Slash`, "toggle-layout", WINDOW_NAMES["toggle-layout"], [`${modifier}+N`]);
    window("Windows", `${modifier}+V`, "rotate-split");
    window("Windows", `${shifted}+Enter`, "make-main");
  }
  window("Windows", `${modifier}+0`, "balance", WINDOW_NAMES.balance, [`${shifted}+0`]);
  window("Windows", `${modifier}+X`, "toggle-float");
  window("Windows", `${shifted}+Space`, "toggle-float");
  window("Windows", `${scrolling ? shifted : modifier}+F`, "toggle-fullscreen", "Full screen");
  window("Windows", `${shifted}+Q`, "close-window");
  const undo = undoKey(style, platform);
  window("Windows", `${modifier}+${undo}`, "undo");
  window("Windows", `${shifted}+${undo}`, "redo");
  const workspace = (chord: string, cell: KeyCell, label: string) => put("Workspaces", chord, commandFor(cell, "workspace-", true), label);
  const named = (name: string, key: string) => {
    workspace(`${modifier}+${key}`, { kind: "switch", workspace: name }, `Go to ${name}`);
    workspace(`${move}+${key}`, { kind: "send", workspace: name }, `Send to ${name} and follow`);
  };
  const keyed = keys.length;
  const placed = workspaces.map((_, index) => index < 9 && (labels[index] ?? String(index + 1)) === String(index + 1));
  workspaces.forEach((name, index) => { if (placed[index]) named(name, String(index + 1)); });
  if (workspaces.length) {
    const [previous, next] = !scrolling ? ["Comma", "Period"]
      : platform === "macos" && modifier === "Alt" ? ["PageUp", "PageDown"] : ["U", "I"];
    workspace(`${modifier}+${previous}`, { kind: "previous" }, "Previous Workspace");
    workspace(`${modifier}+${next}`, { kind: "next" }, "Next Workspace");
    workspace(`${shifted}+Comma`, { kind: "sendPrevious" }, "Send to previous and follow");
    workspace(`${shifted}+Period`, { kind: "sendNext" }, "Send to next and follow");
    workspace(`${modifier}+${BACK_KEYS[platform]}`, { kind: "back" }, "Last Workspace");
  }
  if (scrolling && move !== shifted) {
    window("Displays", `${shifted}+H`, "focus-display left");
    window("Displays", `${shifted}+L`, "focus-display right");
    window("Displays", `${shifted}+Control+H`, "send-to-display left");
    window("Displays", `${shifted}+Control+L`, "send-to-display right");
  } else {
    window("Displays", `${modifier}+O`, "focus-display next");
    window("Displays", `${shifted}+O`, "send-to-display next");
  }
  if (workspaces.length) window("Displays", `${shifted}+${platform === "macos" ? "Tab" : "N"}`, "workspace-move-to-display next");
  window("Layouts & modes", `${modifier}+T`, "cycle-layout", "Next layout", [`${modifier}+N`]);
  if (barKeys) window("Layouts & modes", `${shifted}+T`, "choose-layout", "Choose a layout");
  window("Layouts & modes", `${shifted}+Semicolon`, "service", WINDOW_NAMES.service, [`${shifted}+Quote`, `${shifted}+Backslash`]);
  if (context.portal) {
    for (const direction of DIRECTIONS) window("Windows", `${shifted}+${ARROW_KEYS[direction]}`, `join ${direction}`, `Join group ${direction}`);
    window("Windows", `${shifted}+R`, "flatten", "Flatten");
  }
  for (const [key, command, label] of [
    ["T", "layout tiles"], ["D", "layout split"], ["M", "layout main-and-stack"], ["A", "layout accordion"], ["S", "layout scrolling"], ["Z", "layout zones"],
    ["R", "flatten", "Flatten"], ["F", "toggle-float"], ["Backspace", "close-others"],
  ] as [string, WindowCommand, string?][]) window("Service mode", key, command, label);
  window("Service mode", "0", "balance", WINDOW_NAMES.balance, ["E"]);
  for (const direction of DIRECTIONS) window("Service mode", directions[direction], `join ${direction}`, `Join group ${direction}`);
  for (const direction of DIRECTIONS) window("Service mode", ARROW_KEYS[direction], `join ${direction}`, `Join group ${direction}`);
  put("Service mode", "P", "pause", "Pause management");
  put("Service mode", "Minus", "resize shrink --stay", "Shrink repeatedly");
  put("Service mode", "Equal", "resize grow --stay", "Grow repeatedly");
  if (barKeys) window("Other", `${modifier}+B`, "bar-focus", "Focus Workspace bar");
  if (!scrolling) window("Other", `${modifier}+C`, "toggle-display-awake", "Keep display awake");
  if (platform === "macos") window("Other", `${modifier}+Backquote`, "toggle-nimble");
  if (barKeys) for (const [key, command] of PANEL_KEYS) window("Other", `${shifted}+${key}`, command);
  help();
  const settled = settle(keys, layout);
  const chosen = labelKeys(choice, context, settled, saved, present);
  if (!chosen.size) return settled;
  const rest = keys.splice(keyed).slice(placed.filter(Boolean).length * 2);
  workspaces.forEach((name, index) => {
    const key = placed[index] ? String(index + 1) : chosen.get(index);
    if (key) named(name, key);
  });
  return settle([...keys, ...rest], layout);
}

function desktopName({ platform, layout }: StyleContext): string {
  return platform === "macos" ? "macOS" : platform === "windows" ? "Windows" : layout.gnome ? "GNOME" : "Your desktop";
}

function unavailable(key: StyleKey, context: StyleContext, actions: Set<string>): Pick<SkippedKey, "reason" | "by"> | null {
  const { layout } = context;
  if (context.portal && (key.group === "Service mode" || key.command === "service")) {
    return { by: "desktop", reason: "Wayland doesn’t pass plain letters to Nimble" };
  }
  const main = key.chord.split("+").pop() ?? "";
  if (layout.missing.includes(main)) return { by: "keyboard", reason: "Your keyboard has no key for this" };
  if (key.sharedWith && opensPanel(key)) return { by: "own", reason: `Used by ${key.sharedWith}` };
  if (key.sharedWith) return { by: "keyboard", reason: `Same key as ${key.sharedWith} on your keyboard` };
  if (key.group === "Service mode") return null;
  const place = placeId(key.chord, layout);
  const leader = context.leaderKeys.find((leader) => placeId(leader.key, layout) === place);
  if (leader) return { by: "leader", reason: `Opens your ${leader.name} menu` };
  if (actions.has(place)) return { by: "leader", reason: "Used by an action in Workspace shortcuts" };
  const id = chordId(key.chord);
  if (id in RESERVED[context.platform]) return { by: "desktop", reason: `${desktopName(context)} already uses this key` };
  return null;
}

function same(value: ShortcutValue, command: string): boolean {
  if (typeof value !== "string") return false;
  const [mine, theirs] = [parseDesk(value), parseDesk(command)];
  if (mine && theirs) return mine.verb === theirs.verb && mine.workspace === theirs.workspace;
  return value.trim().replace(/\s+/g, " ") === command;
}

export function ownLabel(value: ShortcutValue): string {
  if (typeof value !== "string") return `Run ${value.run.length > 40 ? `${value.run.slice(0, 39)}…` : value.run}`;
  const text = describe(value);
  return text.charAt(0).toUpperCase() + text.slice(1);
}

function unstyled(entries: SavedKey[], keys: StyleKey[]): SavedKey[] {
  const styled = new Map(keys.filter((key) => !key.sharedWith).map((key) => [chordId(key.chord), key.command]));
  return entries.filter(([chord, value]) => {
    const command = styled.get(chordId(chord));
    return command === undefined || !same(value, command);
  });
}

function withoutOldKeys(entries: SavedKey[], current: StyleChoice | null, { platform, workspaces, labels = [] }: StyleContext): SavedKey[] {
  if (!current) return entries;
  const { go, send } = workspaceModifiers(current, platform);
  const keys = new Set([...DIGITS, ...labels.filter((label) => /^[A-Z]$/.test(label))]);
  const old = new Map(workspaces.flatMap((name, index) => labels[index] === undefined || labels[index] === String(index + 1) ? [] : [...keys].flatMap((key) => [
    [`${chordId(`${go}+${key}`)} ${name}`, "switch"], [`${chordId(`${send}+${key}`)} ${name}`, "send-and-follow"],
  ] as [string, string][])));
  return entries.filter(([chord, value]) => {
    const binding = typeof value === "string" ? parseDesk(value) : null;
    return !binding || old.get(`${chordId(chord)} ${binding.workspace}`) !== binding.verb;
  });
}

function withoutOldUndo(entries: SavedKey[], current: StyleChoice | null, platform: Platform): SavedKey[] {
  if (!current || !TILING_STYLES.some((style) => style === current.style) || undoKey(current.style, platform) === "Z") return entries;
  const old = new Map([[chordId(`${current.modifier}+Z`), "undo"], [chordId(`${current.modifier}+Shift+Z`), "redo"]]);
  return entries.filter(([chord, value]) => {
    const command = old.get(chordId(chord));
    return command === undefined || !same(value, command);
  });
}

export function ownKeys(settings: TilingSettings | null, current: StyleChoice | null, context: StyleContext): Record<"direct" | "service", SavedKey[]> {
  const saved = Object.entries(directKeys(settings));
  const keys = current ? styleKeys(current, context, saved) : [];
  return {
    direct: unstyled(withoutOldUndo(withoutOldKeys(saved, current, context), current, context.platform), keys.filter((key) => key.group !== "Service mode")),
    service: unstyled(Object.entries(settings?.shortcuts?.service ?? {}), keys.filter((key) => key.group === "Service mode")),
  };
}

const LETTERS = "ABCDEFGHIJKLMNOPQRSTUVWXYZ".split("");

export function planStyle(
  choice: StyleChoice,
  context: StyleContext,
  settings: TilingSettings | null = null,
  current: StyleChoice | null = null,
  given: ReadonlySet<string> = new Set(),
  kept: ReadonlySet<string> = new Set(),
): StylePlan {
  const { platform, layout } = context;
  const { modifier } = choice;
  const owned = ownKeys(settings, current, context);
  const layer = workspaceLayer(settings);
  const actions = new Set(layer.items.map((item) => placeId(`${layer.modifier}+${item.key}`, layout)));
  const plan: StylePlan = { bound: [], skipped: [], clashes: [] };
  const place = (chord: string) => placeId(chord, layout);
  const accent = (chord: string) => platform === "macos" && modifier === "Alt"
    && !chord.includes("Shift") && ACCENT_KEYS.includes(chord.split("+").pop() ?? "");

  const fill = (keys: StyleKey[], service: boolean, spare: (main: string) => string[]) => {
    const own = new Map<string, { chord: string; value: ShortcutValue }[]>();
    for (const [chord, value] of service ? owned.service : owned.direct) own.set(place(chord), [...own.get(place(chord)) ?? [], { chord, value }]);
    const used = new Set<string>();
    const yielded: { chord: string; value: ShortcutValue; clash: Clash }[] = [];
    const mine = (chord: string, value: ShortcutValue) => plan.bound.push({
      group: service ? "Service mode" : "Other", label: ownLabel(value), chord, command: typeof value === "string" ? value : "", own: true, value,
    });
    for (const key of keys) {
      const id = place(key.chord);
      const blocked = unavailable(key, context, actions);
      if (blocked) {
        plan.skipped.push({ ...key, ...blocked });
        if (!key.sharedWith) used.add(id);
        continue;
      }
      const others = (own.get(id) ?? []).filter(({ value }) => !same(value, key.command));
      if (others.length) {
        const clash: Clash = { id: service ? `service ${id}` : id, chord: key.chord, label: key.label, own: ownLabel(others[0].value), ...(service && { service }) };
        plan.clashes.push(clash);
        if (!given.has(clash.id)) {
          plan.skipped.push({ ...key, by: "own", reason: `Yours: ${clash.own}` });
          continue;
        }
        yielded.push(...others.map((other) => ({ ...other, clash })));
      }
      own.delete(id);
      used.add(id);
      plan.bound.push(key);
    }
    for (const [id, keys] of own) {
      used.add(id);
      for (const { chord, value } of keys) mine(chord, value);
    }
    for (const { chord, value, clash } of yielded) {
      const free = spare(chord.split("+").pop() ?? "").map((next) => joinChord(next))
        .find((next) => !used.has(place(next)) && (service || (!accent(next) && !kept.has(place(next))
          && !unavailable({ group: "Other", label: "", chord: next, command: "" }, context, actions))));
      if (!free) continue;
      used.add(place(free));
      clash.movedTo ??= free;
      mine(free, value);
    }
  };

  const keys = styleKeys(choice, context, [
    ...owned.direct, ...layer.items.map((item): SavedKey => [`${layer.modifier}+${item.key}`, { run: "" }]),
  ], Object.entries(directKeys(settings)));
  fill(keys.filter((key) => key.group !== "Service mode"), false, (main) => [
    `${modifier}+Shift+${main}`, ...LETTERS.map((letter) => `${modifier}+${letter}`), ...LETTERS.map((letter) => `${modifier}+Shift+${letter}`),
  ]);
  const reachable = context.portal || plan.bound.some((key) => key.command === "service");
  const inside = keys.filter((key) => key.group === "Service mode");
  if (!reachable) plan.skipped.push(...inside.map((key) => ({ ...key, by: "keyboard" as const, reason: "Service mode has no key" })));
  fill(reachable ? inside : [], true, () => LETTERS);
  return plan;
}

export function applyStyle(settings: TilingSettings | null, plan: StylePlan): TilingSettings {
  const base = settings ?? {};
  const write = (service: boolean, saved: Record<string, ShortcutValue>) => {
    const before = new Map(Object.keys(saved).map((chord) => [chordId(chord), chord]));
    return Object.fromEntries(plan.bound.filter((key) => (key.group === "Service mode") === service)
      .map((key): [string, ShortcutValue] => [before.get(chordId(key.chord)) ?? key.chord, key.value ?? key.command]));
  };
  const layered = !workspaceLayer(settings).enabled && plan.bound.some((key) => !key.own && key.group === "Workspaces");
  // Same key again belongs to the user, not the style: Go back stays on every Switch to it key.
  const back = toggleState(settings) === "back";
  const styled: TilingSettings = {
    ...base,
    shortcuts: {
      ...base.shortcuts,
      direct: write(false, directKeys(settings)),
      service: write(true, base.shortcuts?.service ?? {}) as Record<string, string>,
      ...(layered && { workspaceLayer: { ...base.shortcuts?.workspaceLayer, enabled: true } }),
    },
  };
  return back ? setToggle(styled, true) : styled;
}

export function currentStyle(settings: TilingSettings | null, context: StyleContext): StyleChoice | null {
  const direct = new Map(Object.entries(directKeys(settings)).map(([chord, value]) => [chordId(chord), value]));
  if (!direct.size) return null;
  let best: { choice: StyleChoice; share: number } | null = null;
  for (const style of [...TILING_STYLES, "snap"] as StyleId[]) {
    for (const modifier of modifiersFor(context.platform, style)) {
      const choice = { style, modifier };
      const wanted = planStyle(choice, context).bound.filter((key) => key.group !== "Service mode");
      const found = wanted.filter((key) => {
        const value = direct.get(chordId(key.chord));
        return value !== undefined && same(value, key.command);
      });
      const share = found.length / wanted.length;
      if (share >= 0.6 && (!best || share > best.share)) best = { choice, share };
    }
  }
  return best?.choice ?? null;
}

export interface StyleChanges {
  added: BoundKey[];
  replaced: (BoundKey & { was: BoundKey })[];
  kept: BoundKey[];
  removed: BoundKey[];
}

export function compareKeys(before: BoundKey[], after: BoundKey[]): StyleChanges {
  const identical = (a: BoundKey, b: BoundKey) => chordId(a.chord) === chordId(b.chord)
    && (a.group === "Service mode") === (b.group === "Service mode") && (a.command ? same(a.command, b.command) : !b.command && a.label === b.label);
  const kept = after.filter((key) => before.some((old) => identical(old, key)));
  const left = before.filter((old) => !kept.some((key) => identical(old, key)));
  const added: BoundKey[] = [];
  const replaced: StyleChanges["replaced"] = [];
  for (const key of after.filter((key) => !kept.includes(key))) {
    const service = key.group === "Service mode";
    const alike = (test: (old: BoundKey) => boolean) => left.findIndex((old) => (old.group === "Service mode") === service && test(old));
    const byAction = alike((old) => !!old.command && same(old.command, key.command));
    const index = byAction >= 0 ? byAction : alike((old) => chordId(old.chord) === chordId(key.chord));
    if (index < 0) added.push(key);
    else replaced.push({ ...key, was: left.splice(index, 1)[0] });
  }
  return { added, replaced, kept, removed: left };
}

export function boundNow(settings: TilingSettings | null, current: StyleChoice | null, context: StyleContext): BoundKey[] {
  const named = new Map<string, StyleKey>();
  for (const key of current ? styleKeys(current, context, Object.entries(directKeys(settings))) : []) {
    named.set(`${key.group === "Service mode" ? "service" : "direct"} ${chordId(key.chord)} ${key.command}`, key);
  }
  const read = (scope: "direct" | "service", entries: [string, ShortcutValue][]) => entries.map(([chord, value]): BoundKey => {
    const command = typeof value === "string" ? value.trim().replace(/\s+/g, " ") : "";
    const known = named.get(`${scope} ${chordId(chord)} ${command}`);
    if (known) return { ...known, chord };
    return {
      chord, command, value, own: true, label: ownLabel(value), group: scope === "service" ? "Service mode" : groupOf(command),
    };
  });
  return [
    ...read("direct", Object.entries(directKeys(settings))),
    ...read("service", Object.entries(settings?.shortcuts?.service ?? {})),
  ];
}

function groupOf(command: string): KeyGroup {
  if (/^(workspace|desk)-/.test(command)) return "Workspaces";
  if (/display /.test(command) || /-display$/.test(command)) return "Displays";
  if (/^(layout |cycle-layout|choose-layout|service|rotate-split|make-main|more-in-main|fewer-in-main)/.test(command)) return "Layouts & modes";
  if (/^(focus|move|join|resize|snap|column) /.test(command) || ["previous", "next", "balance", "toggle-layout", "toggle-float", "toggle-fullscreen", "flatten", "close-window", "close-others"].includes(command)) return "Windows";
  return "Other";
}

const MODIFIER_CAPS: Record<Platform, Record<string, string>> = {
  macos: { control: "⌃", alt: "⌥", shift: "⇧", super: "⌘", hyper: "Hyper" },
  windows: { control: "Ctrl", alt: "Alt", shift: "Shift", super: "Win", hyper: "Hyper" },
  linux: { control: "Ctrl", alt: "Alt", shift: "Shift", super: "Super", hyper: "Hyper" },
};

const KEY_CAPS: Record<string, string> = {
  arrowleft: "←", arrowdown: "↓", arrowup: "↑", arrowright: "→", pageup: "PgUp", pagedown: "PgDn", enter: "Enter", return: "Enter",
  wheelup: "Wheel up", wheeldown: "Wheel down", wheelleft: "Wheel left", wheelright: "Wheel right",
  middleclick: "Middle click", button4: "Back button", button5: "Forward button",
  swipe3left: "3 fingers left", swipe3right: "3 fingers right", swipe3up: "3 fingers up", swipe3down: "3 fingers down",
  swipe4left: "4 fingers left", swipe4right: "4 fingers right", swipe4up: "4 fingers up", swipe4down: "4 fingers down",
};

export function modifierCaps(modifiers: string, platform: Platform, hyper = false): string[] {
  const aliases: Record<string, string> = { ctrl: "control", option: "alt", cmd: "super", command: "super", meta: "super" };
  const held = modifiers.split("+").filter(Boolean).map((part) => aliases[part.toLowerCase()] ?? part.toLowerCase())
    .flatMap((part) => (part === "hyper" ? MODIFIER_ORDER : [part]));
  const names = MODIFIER_CAPS[platform];
  const ordered = MODIFIER_ORDER.filter((part) => held.includes(part));
  const left = hyper && ["control", "alt", "super"].every((part) => ordered.includes(part))
    ? ["hyper", ...ordered.filter((part) => part === "shift")] : ordered;
  return left.map((part) => names[part]);
}

export function keyCapText(key: string, platform: Platform): string {
  if (key === "Backspace" || key === "Tab") return key;
  return KEY_CAPS[key.toLowerCase()] ?? keyName(key, platform);
}

export function chordCaps(chord: string, platform: Platform, layout: KeyLayout, hyper = false, command?: string): string[] {
  const parts = chord.split("+");
  const main = parts.pop() ?? "";
  if (isQuestion(chord, command, layout)) return [...modifierCaps(parts.filter((part) => part !== "Shift").join("+"), platform, hyper), "?"];
  return [...modifierCaps(parts.join("+"), platform, hyper), keyCapText(main, platform)];
}

export interface KeyLayer {
  id: string;
  service: boolean;
  keys: Map<string, BoundKey | SkippedKey>;
}

export function canonicalKey(chord: string): string {
  return chordId(chord).split("+").pop() ?? "";
}

export function keyLayers(plan: Pick<StylePlan, "bound" | "skipped">, modifier: string): KeyLayer[] {
  const layers = new Map<string, KeyLayer>();
  const add = (key: BoundKey | SkippedKey) => {
    const service = key.group === "Service mode";
    const id = service ? "service" : chordId(key.chord).split("+").slice(0, -1).join("+");
    const layer = layers.get(id) ?? { id, service, keys: new Map() };
    layers.set(id, layer);
    const main = canonicalKey(key.chord);
    const there = layer.keys.get(main);
    if (!there || "reason" in there) layer.keys.set(main, key);
  };
  plan.bound.forEach(add);
  plan.skipped.forEach(add);
  const home = chordId(`${modifier}+x`).split("+").slice(0, -1).join("+");
  const rank = ({ id, service }: KeyLayer) => (service ? 9 : id === home ? 0 : id.split("+").length);
  return [...layers.values()].sort((a, b) => rank(a) - rank(b));
}

export type NotePart = string | string[];

export interface StyleNote {
  id: string;
  tone: "info" | "warn";
  parts: NotePart[];
}

function accentNote({ style, modifier }: StyleChoice, { platform, layout }: StyleContext): NotePart[] | null {
  if (platform !== "macos" || modifier !== "Alt" || layout.modifierTypes || style === "none" || style === "snap") return null;
  const shown = [["⌥", "`"], " normally starts an accent. Nimble uses it to show or hide its window."];
  if (style !== "scrolling") return shown;
  return [...shown, " ", ["⌥", "U"], " and ", ["⌥", "I"], " also start accents, so previous and next Workspace use Page Up and Page Down."];
}

export function styleNotes(choice: StyleChoice, context: StyleContext): StyleNote[] {
  const { style, modifier } = choice;
  const { platform, layout } = context;
  const notes: StyleNote[] = [];
  const add = (id: string, tone: StyleNote["tone"], ...parts: NotePart[]) => notes.push({ id, tone, parts });
  if (style === "none") return notes;
  const accent = accentNote(choice, context);
  if (accent) add("accents", "info", ...accent);
  if (platform === "macos" && layout.modifierTypes && style !== "snap") {
    if (modifier === "Alt") add("types", "warn", "Option types @ and brackets on your keyboard, and these keys would replace them.");
    else add("types", "info", "Your keyboard types @ and brackets with Option, so Nimble suggests ", modifier === HYPER ? ["Hyper"] : ["⌃", "⌥"], ".");
  }
  if (modifier === HYPER) add("hyper", "info", "Hold ", [context.hyperKey ?? "Caps Lock"], " for ", ["⌃", "⌥", "⌘"], ".");
  if (modifier === "Alt" && platform !== "macos") {
    add("menus", "info", "Some apps open menus with Alt and a letter. These keys control windows instead.");
  }
  if (style === "snap" && platform === "windows" && layout.modifierTypes) {
    add("characters", "info", "Ctrl and Alt type characters such as € on your keyboard, so every letter adds Shift.");
  }
  if (style === "snap" && platform === "linux") {
    if (layout.gnome) add("gnome", "info", "GNOME uses Ctrl, Alt and the arrows, so halves use other keys.");
    add("terminal", "info", ["Ctrl", "Alt", "T"], " opens a terminal on many desktops, so that key adds Shift.");
  }
  return notes;
}

export function helpCaps(bound: BoundKey[], platform: Platform, layout: KeyLayout, modifier?: string): string[] | null {
  const key = bound.find(({ command }) => command === "show-keys");
  return key ? chordCaps(key.chord, platform, layout, modifier === HYPER, key.command) : null;
}

export function modifierName(modifier: string, platform: Platform): string {
  if (modifier === HYPER) return "Hyper";
  if (platform !== "macos") return modifierCaps(modifier, platform).join(" + ");
  return modifier === "Alt" ? "Option ⌥" : "Control + Option ⌃⌥";
}

export function styleSummary({ style, modifier }: StyleChoice, platform: Platform): string {
  return `${STYLE_NAMES[style]} · ${modifierName(modifier, platform)}`;
}

export interface KeyRow {
  name: string;
  caps: string[];
}

function rowCaps(bound: BoundKey[], commands: string[], platform: Platform, hyper: boolean): string[] | null {
  const chords = commands.flatMap((command) => bound.find((key) => key.group !== "Service mode" && !!key.command && same(key.command, command))?.chord ?? []);
  if (!chords.length) return null;
  const keys = chords.map((chord) => {
    const parts = chord.split("+");
    const main = parts.pop() ?? "";
    return { held: parts.join("+"), main };
  });
  const first = chordId(`${keys[0].held}+x`);
  const mains = keys.filter(({ held }) => chordId(`${held}+x`) === first).map(({ main }) => keyCapText(main, platform));
  const numbered = mains.length > 1 && mains.every((main, index) => main === String(index + 1));
  return [...modifierCaps(keys[0].held, platform, hyper), ...(numbered ? [`1–${mains.length}`] : mains)];
}

type RowContext = Pick<StyleContext, "platform" | "workspaces">;

function rowsFor(choice: StyleChoice | null, bound: BoundKey[], { platform, workspaces }: RowContext) {
  const named = (verb: string) => workspaces.map((name) => `workspace-${verb} ${name}`);
  const toward = (verb: string) => DIRECTIONS.map((direction) => `${verb} ${direction}`);
  const row = (name: string, commands: string[]) => ({ name, caps: rowCaps(bound, commands, platform, choice?.modifier === HYPER) });
  return {
    half: row("Snap to a half", ["snap left", "snap bottom", "snap top", "snap right"]),
    maximise: row("Maximise", ["snap maximise"]),
    corners: row("Corners", ["snap top-left", "snap top-right", "snap bottom-left", "snap bottom-right"]),
    focus: row(choice?.style === "scrolling" ? "Focus a column" : "Focus a window", toward("focus")),
    move: row("Move a window", toward("move")),
    go: row("Switch Workspaces", named("switch")),
    send: row("Send a window and follow it", named("send-and-follow")),
    column: row("Take into or out of a column", ["column take-in", "column take-out"]),
    group: row("Tiles or Accordion", ["toggle-layout"]),
    layout: row("Next layout", ["cycle-layout"]),
  };
}

export function previewRows(choice: StyleChoice, bound: BoundKey[], context: RowContext): { name: string; caps: string[] | null }[] {
  const rows = rowsFor(choice, bound, context);
  if (choice.style === "snap") return [rows.maximise, rows.corners];
  return [rows.move, ...(context.workspaces.length ? [rows.go] : []), choice.style === "scrolling" ? rows.column : rows.group];
}

export function summaryRows(choice: StyleChoice | null, bound: BoundKey[], context: RowContext): KeyRow[] {
  const rows = rowsFor(choice, bound, context);
  const wanted = choice?.style === "snap" ? [rows.half, rows.maximise]
    : [rows.focus, rows.move, rows.go, rows.send, choice?.style === "scrolling" ? rows.layout : rows.group];
  return wanted.flatMap(({ name, caps }) => (caps ? [{ name, caps }] : []));
}
