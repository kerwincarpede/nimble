import { keyName } from "../app/keys";
import type { KeyLayout, Platform } from "../runtime/types";
import { chordId, commandFor, describe, directKeys, MODIFIER_ORDER, parseDesk, RESERVED, workspaceActionChords, workspaceLayer, WINDOW_NAMES, type KeyCell, type WindowCommand } from "./keyBindings";
import type { ShortcutValue, TilingSettings } from "./tiling";

export type TilingStyle = "nimble" | "vim" | "scrolling";
export type StyleId = TilingStyle | "snap" | "none";
export type StyleModifier = "Alt" | "Control+Alt" | "Control+Alt+Super";
export type KeyGroup = "Windows" | "Workspaces" | "Displays" | "Layouts & modes" | "Service mode" | "Other";

export const HYPER: StyleModifier = "Control+Alt+Super";
export const GROUPS: KeyGroup[] = ["Windows", "Workspaces", "Displays", "Layouts & modes", "Service mode", "Other"];
export const TILING_STYLES: TilingStyle[] = ["nimble", "vim", "scrolling"];

export const STYLE_NAMES: Record<StyleId, string> = {
  nimble: "Nimble", vim: "Vim", scrolling: "Scrolling", snap: "Snap keys", none: "No keys",
};

export const STYLE_HINTS: Record<StyleId, string> = {
  nimble: "I J K L, shaped like arrow keys",
  vim: "H J K L, on the home row",
  scrolling: "H J K L, with windows in columns",
  snap: "Halves, corners and thirds",
  none: "Place windows yourself",
};

export const NO_LAYOUT: KeyLayout = { labels: {}, missing: [], modifierTypes: false, question: null, gnome: false };

export interface StyleContext {
  platform: Platform;
  layout: KeyLayout;
  portal: boolean;
  workspaces: string[];
  leaderKeys: { name: string; key: string }[];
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

const DIRECTIONS = ["left", "down", "up", "right"] as const;
export type StyleDirection = typeof DIRECTIONS[number];

export const ACCENT_KEYS = ["I", "U", "E", "N", "Backquote"];

export function defaultModifier(platform: Platform, layout: KeyLayout, style: StyleId = "nimble"): StyleModifier {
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
    : style === "nimble" ? ["J", "K", "I", "L"] : ["H", "J", "K", "L"];
  return Object.fromEntries(DIRECTIONS.map((direction, index) => [direction, keys[index]])) as Record<StyleDirection, string>;
}

export function shownDirections(style: StyleId): StyleDirection[] {
  return style === "nimble" ? ["up", "left", "down", "right"] : [...DIRECTIONS];
}

function usesGnomeSnap({ platform, layout }: Pick<StyleContext, "platform" | "layout">): boolean {
  return platform === "linux" && layout.gnome;
}

export function moveModifier({ style, modifier }: StyleChoice, platform: Platform): string {
  const usesControl = style === "scrolling" && platform !== "windows" && !modifier.includes("Control");
  return `${modifier}+${usesControl ? "Control" : "Shift"}`;
}

export function snapLetterModifier(key: string, { platform, layout }: Pick<StyleContext, "platform" | "layout">): string {
  const shifted = (platform === "windows" && layout.modifierTypes) || (platform === "linux" && key === "T");
  return shifted ? "Control+Alt+Shift" : "Control+Alt";
}

function questionKey(style: StyleId, layout: KeyLayout): string {
  const taken = style === "snap" ? [] : ["Comma", "Period", "Equal", "Semicolon"];
  return layout.question && !taken.includes(layout.question) ? layout.question : "Slash";
}

export function isQuestion(chord: string, layout: KeyLayout): boolean {
  const parts = chord.split("+");
  return parts.includes("Shift") && parts[parts.length - 1] === (layout.question ?? "Slash");
}

const SNAP_LETTERS: [string, WindowCommand][] = [
  ["U", "snap top-left"], ["I", "snap top-right"], ["J", "snap bottom-left"], ["K", "snap bottom-right"],
  ["D", "snap left-third"], ["F", "snap middle-third"], ["G", "snap right-third"],
  ["E", "snap left-two-thirds"], ["T", "snap right-two-thirds"], ["C", "snap centre"],
];

export function styleKeys(choice: StyleChoice, context: StyleContext): StyleKey[] {
  const { style, modifier } = choice;
  if (style === "none") return [];
  const { platform, layout, workspaces } = context;
  const keys: StyleKey[] = [];
  const put = (group: KeyGroup, chord: string, command: string, label: string) =>
    keys.push({ group, chord: joinChord(chord), command, label });
  const window = (group: KeyGroup, chord: string, command: WindowCommand, label = WINDOW_NAMES[command]) => put(group, chord, command, label);
  const directions = directionKeys(style, context);
  const shifted = `${modifier}+Shift`;
  const help = () => window("Other", `${shifted}+${questionKey(style, layout)}`, "show-keys", "Show my keys");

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
    return keys;
  }

  const scrolling = style === "scrolling";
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
  if (style === "nimble") {
    window("Windows", `${modifier}+T`, "toggle-layout");
    window("Windows", `${modifier}+0`, "balance");
    window("Windows", `${modifier}+X`, "toggle-float");
    window("Windows", `${modifier}+F`, "toggle-fullscreen", "Full screen");
  } else {
    if (!scrolling) window("Windows", `${modifier}+Slash`, "toggle-layout");
    window("Windows", `${shifted}+Equal`, "balance");
    window("Windows", `${shifted}+Space`, "toggle-float");
    window("Windows", `${shifted}+F`, "toggle-fullscreen", "Full screen");
  }
  const workspace = (chord: string, cell: KeyCell, label: string) => put("Workspaces", chord, commandFor(cell, "workspace-", true), label);
  workspaces.slice(0, 9).forEach((name, index) => {
    workspace(`${modifier}+${index + 1}`, { kind: "switch", workspace: name }, `Go to ${name}`);
    workspace(`${move}+${index + 1}`, { kind: "send", workspace: name }, `Send to ${name} and follow`);
  });
  if (workspaces.length) {
    const [previous, next] = !scrolling ? ["Comma", "Period"]
      : platform === "macos" && modifier === "Alt" ? ["PageUp", "PageDown"] : ["U", "I"];
    workspace(`${modifier}+${previous}`, { kind: "previous" }, "Previous Workspace");
    workspace(`${modifier}+${next}`, { kind: "next" }, "Next Workspace");
    workspace(`${shifted}+Comma`, { kind: "sendPrevious" }, "Send to previous and follow");
    workspace(`${shifted}+Period`, { kind: "sendNext" }, "Send to next and follow");
    workspace(platform === "macos" ? `${modifier}+Tab` : "Alt+Backquote", { kind: "back" }, "Last Workspace");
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
  window("Layouts & modes", `${modifier}+${style === "nimble" ? "Slash" : "T"}`, "cycle-layout", "Next layout");
  if (platform !== "windows") window("Layouts & modes", `${shifted}+T`, "choose-layout", "Choose a layout");
  window("Layouts & modes", `${shifted}+Semicolon`, "service");
  for (const [key, command, label] of [
    ["T", "layout tiles"], ["A", "layout accordion"], ["S", "layout scrolling"], ["Z", "layout zones"],
    ["R", "balance"], ["F", "flatten", "Flatten"], ["Backspace", "close-others"],
  ] as [string, WindowCommand, string?][]) window("Service mode", key, command, label);
  for (const direction of DIRECTIONS) window("Service mode", directions[direction], `join ${direction}`, `Join group ${direction}`);
  put("Service mode", "P", "pause", "Pause management");
  put("Service mode", "Minus", "resize shrink --stay", "Shrink repeatedly");
  put("Service mode", "Equal", "resize grow --stay", "Grow repeatedly");
  if (platform !== "windows") window("Other", `${modifier}+B`, "bar-focus", "Focus Workspace bar");
  if (!scrolling) window("Other", `${modifier}+C`, "toggle-display-awake", "Keep display awake");
  if (platform === "macos") window("Other", `${modifier}+Backquote`, "toggle-nimble");
  help();
  return keys;
}

function desktopName({ platform, layout }: StyleContext): string {
  return platform === "macos" ? "macOS" : platform === "windows" ? "Windows" : layout.gnome ? "GNOME" : "Your desktop";
}

function unavailable(key: StyleKey, context: StyleContext, actions: Set<string>): Pick<SkippedKey, "reason" | "by"> | null {
  const id = chordId(key.chord);
  if (context.portal && (key.group === "Service mode" || key.command === "service")) {
    return { by: "desktop", reason: "Wayland doesn’t pass plain letters to Nimble" };
  }
  if (key.group === "Service mode") return null;
  const leader = context.leaderKeys.find((leader) => chordId(leader.key) === id);
  if (leader) return { by: "leader", reason: `Opens your ${leader.name} menu` };
  if (actions.has(id)) return { by: "leader", reason: "Used by an action in Workspace shortcuts" };
  if (id in RESERVED[context.platform]) return { by: "desktop", reason: `${desktopName(context)} already uses this key` };
  if (usesGnomeSnap(context) && id === "alt+`") return { by: "desktop", reason: "Switches windows of one app" };
  const main = key.chord.split("+").pop() ?? "";
  if (context.layout.missing.includes(main)) return { by: "keyboard", reason: "Your keyboard has no key for this" };
  return null;
}

function same(value: ShortcutValue, command: string): boolean {
  if (typeof value !== "string") return false;
  const [mine, theirs] = [parseDesk(value), parseDesk(command)];
  if (mine && theirs) return mine.verb === theirs.verb && mine.workspace === theirs.workspace;
  return value.trim().replace(/\s+/g, " ") === command;
}

export function ownLabel(value: ShortcutValue): string {
  if (typeof value !== "string") return "Run a command";
  const text = describe(value);
  return text.charAt(0).toUpperCase() + text.slice(1);
}

export function ownKeys(settings: TilingSettings | null, current: StyleChoice | null, context: StyleContext): [string, ShortcutValue][] {
  const styled = new Map((current ? styleKeys(current, context) : [])
    .filter((key) => key.group !== "Service mode").map((key) => [chordId(key.chord), key.command]));
  return Object.entries(directKeys(settings, context.platform)).filter(([chord, value]) => {
    const command = styled.get(chordId(chord));
    return command === undefined || !same(value, command);
  });
}

export function planStyle(
  choice: StyleChoice,
  context: StyleContext,
  settings: TilingSettings | null = null,
  current: StyleChoice | null = null,
  given: ReadonlySet<string> = new Set(),
): StylePlan {
  const own = new Map(ownKeys(settings, current, context).map(([chord, value]) => [chordId(chord), { chord, value }]));
  const actions = workspaceActionChords(settings);
  const bound: BoundKey[] = [];
  const skipped: SkippedKey[] = [];
  const clashes: Clash[] = [];
  const yielded: { chord: string; value: ShortcutValue; clash: Clash }[] = [];
  for (const key of styleKeys(choice, context)) {
    const id = chordId(key.chord);
    const blocked = unavailable(key, context, actions);
    if (blocked) {
      skipped.push({ ...key, ...blocked });
      continue;
    }
    const mine = key.group === "Service mode" ? undefined : own.get(id);
    if (mine && !same(mine.value, key.command)) {
      const clash: Clash = { chord: key.chord, label: key.label, own: ownLabel(mine.value) };
      clashes.push(clash);
      if (!given.has(id)) {
        skipped.push({ ...key, by: "own", reason: `Yours: ${clash.own}` });
        continue;
      }
      own.delete(id);
      yielded.push({ ...mine, clash });
    } else if (mine) {
      own.delete(id);
    }
    bound.push(key);
  }
  for (const { chord, value } of own.values()) {
    bound.push({ group: "Other", label: ownLabel(value), chord, command: typeof value === "string" ? value : "", own: true, value });
  }
  const used = new Set([...bound.filter((key) => key.group !== "Service mode"), ...skipped].map((key) => chordId(key.chord)));
  const letters = "ABCDEFGHIJKLMNOPQRSTUVWXYZ".split("");
  for (const { chord, value, clash } of yielded) {
    const main = chord.split("+").pop() ?? "";
    const accent = (next: string) => context.platform === "macos" && choice.modifier === "Alt"
      && !next.includes("Shift") && ACCENT_KEYS.includes(next.split("+").pop() ?? "");
    const label = ownLabel(value);
    const free = [`${choice.modifier}+Shift+${main}`, ...letters.map((letter) => `${choice.modifier}+${letter}`), ...letters.map((letter) => `${choice.modifier}+Shift+${letter}`)]
      .map((next) => joinChord(next))
      .find((next) => !used.has(chordId(next)) && !accent(next)
        && !unavailable({ group: "Other", label, chord: next, command: "" }, context, actions));
    if (!free) continue;
    used.add(chordId(free));
    clash.movedTo = free;
    bound.push({ group: "Other", label, chord: free, command: typeof value === "string" ? value : "", own: true, value });
  }
  return { bound, skipped, clashes };
}

export function applyStyle(settings: TilingSettings | null, plan: StylePlan, current: StyleChoice | null, context: StyleContext): TilingSettings {
  const base = settings ?? {};
  const before = new Map(Object.keys(directKeys(settings, context.platform)).map((chord) => [chordId(chord), chord]));
  const direct: Record<string, ShortcutValue> = {};
  for (const key of plan.bound.filter((key) => key.group !== "Service mode")) {
    direct[before.get(chordId(key.chord)) ?? key.chord] = key.value ?? key.command;
  }
  const old = new Map((current ? styleKeys(current, context) : [])
    .filter((key) => key.group === "Service mode").map((key) => [chordId(key.chord), key.command]));
  const service = Object.fromEntries(Object.entries(base.shortcuts?.service ?? {})
    .filter(([chord, value]) => !same(value, old.get(chordId(chord)) ?? "")));
  const kept = new Set(Object.keys(service).map(chordId));
  for (const key of plan.bound.filter((key) => key.group === "Service mode")) {
    if (!kept.has(chordId(key.chord))) service[key.chord] = key.command;
  }
  const layered = !workspaceLayer(settings).enabled && plan.bound.some((key) => !key.own && key.group === "Workspaces");
  return {
    ...base,
    shortcuts: {
      ...base.shortcuts, direct, service,
      ...(layered && { workspaceLayer: { ...base.shortcuts?.workspaceLayer, enabled: true } }),
    },
  };
}

export function currentStyle(settings: TilingSettings | null, context: StyleContext): StyleChoice | null {
  const direct = new Map(Object.entries(directKeys(settings, context.platform)).map(([chord, value]) => [chordId(chord), value]));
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
  for (const key of current ? styleKeys(current, context) : []) {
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
    ...read("direct", Object.entries(directKeys(settings, context.platform))),
    ...read("service", Object.entries(settings?.shortcuts?.service ?? {})),
  ];
}

function groupOf(command: string): KeyGroup {
  if (/^(workspace|desk)-/.test(command)) return "Workspaces";
  if (/display /.test(command) || /-display$/.test(command)) return "Displays";
  if (/^(layout |cycle-layout|choose-layout|service)/.test(command)) return "Layouts & modes";
  if (/^(focus|move|join|resize|snap|column) /.test(command) || ["previous", "next", "balance", "toggle-layout", "toggle-float", "toggle-fullscreen", "flatten", "close-others"].includes(command)) return "Windows";
  return "Other";
}

const MODIFIER_CAPS: Record<Platform, Record<string, string>> = {
  macos: { control: "⌃", alt: "⌥", shift: "⇧", super: "⌘", hyper: "Hyper" },
  windows: { control: "Ctrl", alt: "Alt", shift: "Shift", super: "Win", hyper: "Hyper" },
  linux: { control: "Ctrl", alt: "Alt", shift: "Shift", super: "Super", hyper: "Hyper" },
};

const KEY_CAPS: Record<string, string> = {
  arrowleft: "←", arrowdown: "↓", arrowup: "↑", arrowright: "→", pageup: "PgUp", pagedown: "PgDn", enter: "Enter", return: "Enter",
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
  if (key === "Enter" && platform === "macos") return "↩";
  if (key === "Backspace") return platform === "macos" ? "⌫" : "Back";
  if (key === "Tab" && platform === "macos") return "⇥";
  return KEY_CAPS[key.toLowerCase()] ?? keyName(key, platform);
}

export function chordCaps(chord: string, platform: Platform, layout: KeyLayout, hyper = false): string[] {
  const parts = chord.split("+");
  const main = parts.pop() ?? "";
  if (isQuestion(chord, layout)) return [...modifierCaps(parts.filter((part) => part !== "Shift").join("+"), platform, hyper), "?"];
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

export function accentNote({ style, modifier }: StyleChoice, { platform, layout }: StyleContext): string | null {
  if (platform !== "macos" || modifier !== "Alt" || layout.modifierTypes || style === "none" || style === "snap") return null;
  if (style === "nimble") return "⌥I and ⌥` normally start accents. Nimble uses them to focus up and to show its window.";
  if (style === "scrolling") return "⌥` normally starts an accent, and so do ⌥U and ⌥I. Nimble uses ⌥` to show its window, and Page Up and Page Down for previous and next Workspace.";
  return "⌥` normally starts an accent. Nimble uses it to show or hide its window.";
}

export function styleNotes(choice: StyleChoice, context: StyleContext): { tone: "info" | "warn"; text: string }[] {
  const { style, modifier } = choice;
  const { platform, layout } = context;
  const notes: { tone: "info" | "warn"; text: string }[] = [];
  if (style === "none") return notes;
  const accent = accentNote(choice, context);
  if (accent) notes.push({ tone: "info", text: accent });
  if (platform === "macos" && layout.modifierTypes && style !== "snap") {
    notes.push(modifier === "Alt"
      ? { tone: "warn", text: "Your keyboard types @ and brackets with Option, and these keys would replace them. Choose Control + Option or Hyper to keep them." }
      : { tone: "info", text: `Your keyboard types @ and brackets with Option, so Nimble suggests ${modifier === HYPER ? "Hyper" : "⌃⌥"}.` });
  }
  if (modifier === HYPER) notes.push({ tone: "info", text: "Hold Caps Lock for ⌃⌥⌘." });
  if (modifier === "Alt" && platform !== "macos") {
    notes.push({ tone: "info", text: "Some apps open menus with Alt and a letter. These keys control windows instead." });
  }
  if (style === "snap" && platform === "windows" && layout.modifierTypes) {
    notes.push({ tone: "info", text: "Ctrl and Alt type characters such as € on your keyboard, so every letter adds Shift." });
  }
  if (style === "snap" && platform === "linux") {
    notes.push({ tone: "info", text: `${layout.gnome ? "GNOME uses Ctrl, Alt and the arrows, so halves use other keys. " : ""}Ctrl+Alt+T opens a terminal on many desktops, so that key adds Shift.` });
  }
  return notes;
}

export function helpCaps(modifier: string, platform: Platform): string[] {
  return [...modifierCaps(modifier, platform, modifier === HYPER), "?"];
}
