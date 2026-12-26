import type { Platform } from "../runtime/types";
import type { ShortcutValue, TilingSettings, WorkspaceLayer } from "./tiling";

export type KeyCell =
  | { kind: "switch" | "send" | "bring"; workspace: string }
  | { kind: "previous" | "next" | "back" | "sendPrevious" | "sendNext" }
  | { kind: "window"; command: WindowCommand };

export const PANEL_COMMANDS = ["bar-panel ai", "bar-panel cpu", "bar-panel memory", "bar-panel network", "bar-panel bluetooth", "bar-panel teams", "bar-panel github", "bar-panel battery", "bar-panel volume", "bar-panel clock", "bar-panel overview"] as const;

export const WINDOW_COMMANDS = [
  ...PANEL_COMMANDS,
  "focus left", "focus down", "focus up", "focus right",
  "move left", "move down", "move up", "move right",
  "join left", "join down", "join up", "join right",
  "previous", "next", "resize shrink", "resize grow", "balance",
  "toggle-layout", "cycle-layout", "choose-layout", "toggle-float", "toggle-fullscreen", "flatten", "rotate-split", "make-main", "more-in-main", "fewer-in-main", "close-window", "close-others", "undo", "redo", "bar-focus",
  "toggle-display-awake", "toggle-nimble", "show-keys", "rule-from-window", "service",
  "toggle-pointer-focus", "toggle-pointer-focus on", "toggle-pointer-focus off",
  "focus-display next", "focus-display previous", "focus-display left", "focus-display right", "focus-display up", "focus-display down",
  "send-to-display next", "send-to-display previous", "send-to-display left", "send-to-display right", "send-to-display up", "send-to-display down",
  "workspace-move-to-display next", "workspace-move-to-display previous", "workspace-move-to-display left", "workspace-move-to-display right", "workspace-move-to-display up", "workspace-move-to-display down",
  "workspace-swap-displays next", "workspace-swap-displays previous", "workspace-swap-displays left", "workspace-swap-displays right", "workspace-swap-displays up", "workspace-swap-displays down",
  "layout tiles", "layout split", "layout main-and-stack", "layout accordion", "layout scrolling", "layout zones", "layout float",
  "column take-in", "column take-out", "column cycle-width", "column maximise", "column centre",
  "snap left", "snap right", "snap top", "snap bottom",
  "snap top-left", "snap top-right", "snap bottom-left", "snap bottom-right",
  "snap left-third", "snap middle-third", "snap right-third", "snap left-two-thirds", "snap right-two-thirds",
  "snap maximise", "snap centre", "snap shrink", "snap grow", "snap restore",
  "snap previous-display", "snap next-display",
] as const;
export type WindowCommand = typeof WINDOW_COMMANDS[number];

export const WINDOW_NAMES: Record<WindowCommand, string> = {
  "bar-panel ai": "Show AI usage",
  "bar-panel cpu": "Show CPU",
  "bar-panel memory": "Show Memory",
  "bar-panel network": "Show Network",
  "bar-panel bluetooth": "Show Bluetooth",
  "bar-panel teams": "Show Teams",
  "bar-panel github": "Show GitHub",
  "bar-panel battery": "Show Battery",
  "bar-panel volume": "Show Volume",
  "bar-panel clock": "Show Clock",
  "bar-panel overview": "Show Workspaces overview",
  "focus left": "Focus left", "focus down": "Focus down", "focus up": "Focus up", "focus right": "Focus right",
  "move left": "Move left", "move down": "Move down", "move up": "Move up", "move right": "Move right",
  "join left": "Join left", "join down": "Join down", "join up": "Join up", "join right": "Join right",
  previous: "Previous window", next: "Next window", "resize shrink": "Shrink", "resize grow": "Grow",
  "choose-layout": "Choose Workspace layout", "cycle-layout": "Cycle Workspace layout",
  balance: "Even out sizes", "toggle-layout": "Tiles or Accordion", "toggle-float": "Float or tile",
  "toggle-fullscreen": "Fill the display", flatten: "Flatten the layout",
  "rotate-split": "Rotate split", "make-main": "Make main", "more-in-main": "More in main", "fewer-in-main": "Fewer in main",
  "close-window": "Close window", "close-others": "Close other windows",
  undo: "Undo layout change", redo: "Redo layout change",
  "bar-focus": "Focus the Workspace bar", "toggle-display-awake": "Keep the display awake",
  "toggle-nimble": "Show or hide Nimble", "show-keys": "Show your keys", "rule-from-window": "New rule from this window", service: "Service mode",
  "toggle-pointer-focus": "Focus follows the pointer", "toggle-pointer-focus on": "Focus follows the pointer: on",
  "toggle-pointer-focus off": "Focus follows the pointer: off",
  "focus-display next": "Focus next display", "focus-display previous": "Focus previous display",
  "focus-display left": "Focus display left", "focus-display right": "Focus display right",
  "send-to-display next": "Send to next display and follow", "send-to-display previous": "Send to previous display and follow",
  "send-to-display left": "Send to display left", "send-to-display right": "Send to display right",
  "focus-display up": "Focus display above", "focus-display down": "Focus display below",
  "send-to-display up": "Send to display above", "send-to-display down": "Send to display below",
  "workspace-move-to-display next": "Move Workspace to next display", "workspace-move-to-display previous": "Move Workspace to previous display",
  "workspace-move-to-display left": "Move Workspace to display left", "workspace-move-to-display right": "Move Workspace to display right",
  "workspace-move-to-display up": "Move Workspace to display above", "workspace-move-to-display down": "Move Workspace to display below",
  "workspace-swap-displays next": "Swap Workspaces with next display", "workspace-swap-displays previous": "Swap Workspaces with previous display",
  "workspace-swap-displays left": "Swap Workspaces with display left", "workspace-swap-displays right": "Swap Workspaces with display right",
  "workspace-swap-displays up": "Swap Workspaces with display above", "workspace-swap-displays down": "Swap Workspaces with display below",
  "layout tiles": "Tiles", "layout split": "Split", "layout main-and-stack": "Main and stack", "layout accordion": "Accordion", "layout scrolling": "Scrolling", "layout zones": "Zones", "layout float": "Float",
  "column take-in": "Take into column", "column take-out": "Take out of column", "column cycle-width": "Cycle widths",
  "column maximise": "Maximise column", "column centre": "Centre column",
  "snap left": "Left half", "snap right": "Right half", "snap top": "Top half", "snap bottom": "Bottom half",
  "snap top-left": "Top left", "snap top-right": "Top right", "snap bottom-left": "Bottom left", "snap bottom-right": "Bottom right",
  "snap left-third": "Left third", "snap middle-third": "Middle third", "snap right-third": "Right third",
  "snap left-two-thirds": "Left two-thirds", "snap right-two-thirds": "Right two-thirds",
  "snap maximise": "Maximise", "snap centre": "Centre", "snap shrink": "Make smaller", "snap grow": "Make larger",
  "snap restore": "Restore size", "snap previous-display": "Move to previous display", "snap next-display": "Move to next display",
};

export const WINDOW_HINTS: Partial<Record<WindowCommand, string>> = {
  previous: "In layout order", next: "In layout order", "resize shrink": "By 50 points", "resize grow": "By 50 points",
  "choose-layout": "Opens the layouts on the Workspace bar",
  "cycle-layout": "Switches the whole Workspace to the next layout",
  "toggle-layout": "For the focused window’s group", "toggle-float": "Takes it out of the layout, or puts it back",
  "toggle-fullscreen": "Inside the edge gaps; press again to go back", flatten: "Puts every window back in one row",
  "bar-focus": "Arrows move, Return switches, Esc leaves",
  "toggle-display-awake": "Press again to let the display sleep",
  "toggle-pointer-focus": "Saves the change; on Wayland your desktop decides",
  "toggle-pointer-focus on": "Saves the change; on Wayland your desktop decides",
  "toggle-pointer-focus off": "Saves the change; on Wayland your desktop decides",
  "toggle-nimble": "Works with management off",
  "show-keys": "Works with management off", "rule-from-window": "Opens Add rule, filled from the focused window", service: "The next key runs a service mode command",
  "column cycle-width": "Half, two-thirds, then your setting",
  undo: "Steps the Workspace back through its last 50 layout changes", redo: "Steps forward again after Undo", "snap restore": "Back to where it was before Snap",
};

/** A window command's hint, with what only macOS adds. */
export function windowHint(command: WindowCommand, platform: Platform): string | undefined {
  if (command === "toggle-nimble" && platform === "macos") return "Built in on macOS, and works with management off";
  if (command === "resize grow" || command === "resize shrink") return platform === "macos" ? "By 50 points" : "By 50 pixels";
  if (command === "bar-focus") return `Arrows move, ${platform === "macos" ? "Return" : "Enter"} switches, Esc leaves`;
  return WINDOW_HINTS[command];
}

export interface DeskBinding {
  prefix: "workspace-" | "desk-";
  verb: "switch" | "next" | "previous" | "back" | "send" | "send-and-follow" | "send-next" | "send-previous" | "move-all-then-switch" | "move-to-display";
  workspace?: string;
  noWrap: boolean;
  /** `workspace-switch --toggle`: a second press goes back. */
  toggle?: boolean;
}

const NAMED = new Set(["switch", "send", "send-and-follow", "move-all-then-switch"]);

let namesById = new Map<string, string>();
let idsByName = new Map<string, string>();

/** Remembers the Workspaces' IDs, so bindings that refer to an ID show and match the Workspace's current name. */
export function rememberWorkspaceIds(workspaces: readonly { id?: string; name: string }[]) {
  namesById = new Map(workspaces.flatMap(({ id, name }): [string, string][] => (id ? [[id, name]] : [])));
  idsByName = new Map(workspaces.flatMap(({ id, name }): [string, string][] => (id ? [[name, id]] : [])));
}

/** The current name of the Workspace an ID or name refers to. */
export function workspaceName(reference: string): string {
  return namesById.get(reference) ?? reference;
}

/** What a binding should store for a Workspace: its ID when known, else its name. */
export function workspaceRef(name: string): string {
  return idsByName.get(name) ?? name;
}
const STEPS = new Set(["next", "previous", "send-next", "send-previous"]);

export function parseDesk(text: string): DeskBinding | null {
  const trimmed = text.trim();
  const space = trimmed.search(/\s/);
  const word = space < 0 ? trimmed : trimmed.slice(0, space);
  const rest = space < 0 ? "" : trimmed.slice(space).trim();
  const match = /^(workspace-|desk-)(.+)$/.exec(word);
  if (!match) return null;
  const verb = match[2] as DeskBinding["verb"];
  const prefix = match[1] as DeskBinding["prefix"];
  if (verb === "move-to-display") {
    const here = /^here\s+(\S.*)$/.exec(rest);
    return here ? { prefix, verb, workspace: workspaceName(here[1]), noWrap: false } : null;
  }
  const toggled = verb === "switch" ? /^--toggle\s+(\S.*)$/.exec(rest) : null;
  if (toggled) return { prefix, verb, workspace: workspaceName(toggled[1]), noWrap: false, toggle: true };
  if (NAMED.has(verb)) return rest && rest !== "--toggle" ? { prefix, verb, workspace: workspaceName(rest), noWrap: false } : null;
  if (STEPS.has(verb)) {
    if (!rest) return { prefix, verb, noWrap: false };
    return rest === "--no-wrap" ? { prefix, verb, noWrap: true } : null;
  }
  return verb === "back" && !rest ? { prefix, verb, noWrap: false } : null;
}

const MODIFIER_ALIASES: Record<string, string> = {
  control: "control", ctrl: "control", alt: "alt", option: "alt", shift: "shift",
  super: "super", meta: "super", cmd: "super", command: "super", cmdorctrl: "super", commandorcontrol: "super",
};
export const MODIFIER_ORDER = ["control", "alt", "shift", "super"];
const SHORT_KEYS: Record<string, string> = { comma: ",", period: ".", slash: "/", semicolon: ";", quote: "'", minus: "-", equal: "=", bracketleft: "[", bracketright: "]", backslash: "\\", backquote: "`", return: "enter" };

function mainKey(key: string): string {
  const lower = key.toLowerCase();
  const letter = /^key([a-z])$/.exec(lower);
  if (letter) return letter[1];
  const digit = /^digit([0-9])$/.exec(lower);
  if (digit) return digit[1];
  return SHORT_KEYS[lower] ?? lower;
}

export function chordId(chord: string): string {
  const parts = chord.split("+").map((part) => part.trim()).filter(Boolean);
  const main = parts.pop() ?? "";
  const mods = new Set<string>();
  for (const part of parts) {
    const lower = part.toLowerCase();
    if (lower === "hyper") MODIFIER_ORDER.forEach((mod) => mods.add(mod));
    else mods.add(MODIFIER_ALIASES[lower] ?? lower);
  }
  return [...MODIFIER_ORDER.filter((mod) => mods.has(mod)), ...[...mods].filter((mod) => !MODIFIER_ORDER.includes(mod)).sort(), mainKey(main)].join("+");
}

export function shortChord(recorded: string): string {
  const parts = recorded.split("+");
  const main = parts.pop() ?? "";
  const short = /^Key([A-Z])$/.exec(main)?.[1] ?? /^Digit([0-9])$/.exec(main)?.[1] ?? main;
  return [...parts, short].join("+");
}

/** Whether a chord holds a modifier that leaves typing alone: Shift with a letter, digit, punctuation or Space only types. */
function hasModifier(chord: string): boolean {
  const parts = chordId(chord).split("+");
  const main = parts.pop() ?? "";
  if (!parts.length) return false;
  return parts.some((mod) => mod !== "shift") || !/^(?:[a-z0-9]|[,./;'\-=[\]\\`]|space)$/.test(main);
}

export const RESERVED: Record<Platform, Record<string, string>> = {
  macos: {
    "super+tab": "⌘ Tab", "shift+super+tab": "⌘ ⇧ Tab", "super+space": "⌘ Space", "control+space": "⌃ Space",
    "super+q": "⌘ Q", "super+h": "⌘ H", "super+m": "⌘ M", "super+w": "⌘ W", "alt+super+escape": "⌥ ⌘ Esc",
    "control+super+q": "⌃ ⌘ Q", "shift+super+3": "⌘ ⇧ 3", "shift+super+4": "⌘ ⇧ 4", "shift+super+5": "⌘ ⇧ 5",
  },
  windows: {
    "alt+tab": "Alt+Tab", "shift+alt+tab": "Alt+Shift+Tab", "alt+f4": "Alt+F4", "alt+space": "Alt+Space", "control+alt+delete": "Ctrl+Alt+Delete",
    "super+l": "Win+L", "super+d": "Win+D", "super+tab": "Win+Tab", "control+shift+escape": "Ctrl+Shift+Esc",
  },
  linux: {
    "alt+tab": "Alt+Tab", "shift+alt+tab": "Alt+Shift+Tab", "alt+f4": "Alt+F4", "alt+space": "Alt+Space", "control+alt+delete": "Ctrl+Alt+Delete",
    "super+l": "Super+L", "control+alt+t": "Ctrl+Alt+T",
  },
};

export function reservedBy(chord: string, platform: Platform): string | null {
  const id = chordId(chord);
  if (platform === "windows" && !(id in RESERVED.windows) && id.split("+").includes("super")) return "Windows keeps Windows-key shortcuts. Pick another.";
  if (!(id in RESERVED[platform])) return null;
  return { macos: "macOS", windows: "Windows", linux: "Your desktop" }[platform] + ` keeps ${RESERVED[platform][id]}. Pick another.`;
}

export function workspaceLayer(settings: TilingSettings | null): WorkspaceLayer {
  return { enabled: true, modifier: "Alt", items: [], ...settings?.shortcuts?.workspaceLayer };
}

export function inWorkspaceLayer(chord: string, modifier: WorkspaceLayer["modifier"]): boolean {
  const mods = chordId(chord).split("+").slice(0, -1);
  return mods.includes(modifier.toLowerCase()) && mods.every((mod) => mod === modifier.toLowerCase() || mod === "shift");
}

export function workspaceActionChords(settings: TilingSettings | null): Set<string> {
  const layer = workspaceLayer(settings);
  return new Set(layer.items.map((item) => chordId(`${layer.modifier}+${item.key}`)));
}

export function directKeys(settings: TilingSettings | null, platform: Platform = "macos"): Record<string, ShortcutValue> {
  const direct = settings?.shortcuts?.direct ?? {};
  if (platform !== "macos") return direct;
  const cycle = chordId(DEFAULT_CYCLE_LAYOUT);
  const names = (value: unknown) => typeof value === "string" && value.trim() === "cycle-layout";
  if (Object.values(direct).some(names) || Object.values(settings?.shortcuts?.service ?? {}).some(names)) return direct;
  const legacy = Object.entries(direct).find(([key, value]) => chordId(key) === cycle
    && typeof value === "string" && ["toggle-layout", "choose-layout"].includes(value.trim()));
  return legacy ? { ...direct, [legacy[0]]: "cycle-layout" } : direct;
}

function fits(cell: Exclude<KeyCell, { kind: "window" }>, binding: DeskBinding): boolean {
  switch (cell.kind) {
    case "switch":
      return binding.verb === "switch" && binding.workspace === cell.workspace;
    case "send":
      return binding.verb === "send-and-follow" && binding.workspace === cell.workspace;
    case "bring":
      return binding.verb === "move-to-display" && binding.workspace === cell.workspace;
    case "sendPrevious":
      return binding.verb === "send-previous";
    case "sendNext":
      return binding.verb === "send-next";
    default:
      return binding.verb === cell.kind;
  }
}

function holds(cell: KeyCell, value: ShortcutValue): boolean {
  if (typeof value !== "string") return false;
  if (cell.kind === "window") return value.trim().replace(/\s+/g, " ") === cell.command;
  const binding = parseDesk(value);
  return !!binding && fits(cell, binding);
}

export function chordsFor(settings: TilingSettings | null, cell: KeyCell, platform: Platform = "macos"): string[] {
  return Object.entries(directKeys(settings, platform))
    .filter(([, value]) => holds(cell, value))
    .map(([chord]) => chord);
}

export function commandPrefix(settings: TilingSettings | null, platform: Platform = "macos"): DeskBinding["prefix"] {
  const bindings = [...Object.values(directKeys(settings, platform)), ...Object.values(settings?.shortcuts?.service ?? {})]
    .filter((value): value is string => typeof value === "string")
    .map(parseDesk);
  const legacy = bindings.some((binding) => binding?.prefix === "desk-");
  const current = bindings.some((binding) => binding?.prefix === "workspace-");
  return legacy && !current ? "desk-" : "workspace-";
}

export function wrapState(settings: TilingSettings | null, platform: Platform = "macos"): "stop" | "wrap" | "mixed" | null {
  const steps = Object.values(directKeys(settings, platform))
    .map((value) => (typeof value === "string" ? parseDesk(value) : null))
    .filter((binding): binding is DeskBinding => !!binding && STEPS.has(binding.verb));
  if (!steps.length) return null;
  if (steps.every((binding) => binding.noWrap)) return "stop";
  return steps.some((binding) => binding.noWrap) ? "mixed" : "wrap";
}

/** Whether named Workspace keys stay or go back on a second press. */
export function toggleState(settings: TilingSettings | null, platform: Platform = "macos"): "stay" | "back" | "mixed" | null {
  const switches = Object.values(directKeys(settings, platform))
    .map((value) => (typeof value === "string" ? parseDesk(value) : null))
    .filter((binding): binding is DeskBinding => binding?.verb === "switch");
  if (!switches.length) return null;
  if (switches.every((binding) => binding.toggle)) return "back";
  return switches.some((binding) => binding.toggle) ? "mixed" : "stay";
}

export function setToggle(settings: TilingSettings | null, back: boolean, platform: Platform = "macos"): TilingSettings {
  return withDirect(settings, Object.fromEntries(Object.entries(directKeys(settings, platform)).map(([chord, value]) => {
    const binding = typeof value === "string" ? parseDesk(value) : null;
    if (binding?.verb !== "switch" || !binding.workspace) return [chord, value];
    return [chord, `${binding.prefix}switch ${back ? "--toggle " : ""}${workspaceRef(binding.workspace)}`];
  })));
}

export function commandFor(cell: KeyCell, prefix: DeskBinding["prefix"], stop: boolean, back = false): string {
  switch (cell.kind) {
    case "window":
      return cell.command;
    case "switch":
      return `${prefix}switch ${back ? "--toggle " : ""}${workspaceRef(cell.workspace)}`;
    case "send":
      return `${prefix}send-and-follow ${workspaceRef(cell.workspace)}`;
    case "bring":
      return `${prefix}move-to-display here ${workspaceRef(cell.workspace)}`;
    case "back":
      return `${prefix}back`;
    case "sendPrevious":
      return `${prefix}send-previous${stop ? " --no-wrap" : ""}`;
    case "sendNext":
      return `${prefix}send-next${stop ? " --no-wrap" : ""}`;
    default:
      return `${prefix}${cell.kind}${stop ? " --no-wrap" : ""}`;
  }
}

const WINDOW_WORDS: Record<string, string> = {
  "bar-panel ai": "opens the AI usage panel",
  "bar-panel cpu": "opens the CPU panel",
  "bar-panel memory": "opens the Memory panel",
  "bar-panel network": "opens the Network panel",
  "bar-panel bluetooth": "opens the Bluetooth panel",
  "bar-panel teams": "opens the Teams panel",
  "bar-panel github": "opens the GitHub panel",
  "bar-panel battery": "opens the Battery panel",
  "bar-panel volume": "opens the Volume panel",
  "bar-panel clock": "opens the Clock panel",
  "bar-panel overview": "opens the Workspaces overview panel",
  next: "focuses the next window", previous: "focuses the previous window", "resize grow": "makes the window bigger",
  "resize shrink": "makes the window smaller", balance: "evens out window sizes", flatten: "flattens the layout",
  "rotate-split": "rotates the focused window's split", "make-main": "makes the window main",
  "more-in-main": "puts one more window in the main area", "fewer-in-main": "puts one fewer window in the main area",
  "choose-layout": "opens the Workspace layout picker",
  "cycle-layout": "switches the Workspace to the next layout",
  "toggle-layout": "switches between Tiles and Accordion", "toggle-float": "floats or tiles the window",
  "toggle-fullscreen": "makes the window fill the display", "close-window": "closes the window", "close-others": "closes the other windows",
  undo: "undoes the last layout change", redo: "redoes the layout change you undid",
  reload: "reloads the tiling rules", service: "starts service mode", "bar-focus": "moves the keyboard to the Workspace bar",
  "toggle-display-awake": "keeps the display awake or lets it sleep", "toggle-nimble": "shows or hides Nimble",
  "toggle-pointer-focus": "turns focus following the pointer on or off",
  "toggle-pointer-focus on": "turns on focus following the pointer", "toggle-pointer-focus off": "turns off focus following the pointer",
  "show-keys": "shows your keys", "rule-from-window": "opens Add rule for the focused window", pause: "pauses window management",
  "column take-in": "takes a window into the column", "column take-out": "takes the window out of the column",
  "column cycle-width": "changes the column width", "column maximise": "makes the column fill the display", "column centre": "centres the column",
};
const DIRECTION_WORDS: Record<string, string> = { left: "to the left", right: "to the right", up: "above", down: "below" };

export function describe(value: ShortcutValue): string {
  if (typeof value !== "string") return "runs a command";
  const desk = parseDesk(value);
  if (desk) {
    switch (desk.verb) {
      case "switch": return desk.toggle ? `switches to ${desk.workspace}, or goes back when already there` : `switches to ${desk.workspace}`;
      case "send": return `sends the window to ${desk.workspace}`;
      case "send-and-follow": return `sends the window to ${desk.workspace} and follows`;
      case "move-all-then-switch": return `moves every window to ${desk.workspace}`;
      case "move-to-display": return `brings ${desk.workspace} to the focused display`;
      case "next": return "goes to the next Workspace";
      case "previous": return "goes to the previous Workspace";
      case "back": return "goes back to the last Workspace";
      case "send-next": return "sends the window to the next Workspace and follows";
      case "send-previous": return "sends the window to the previous Workspace and follows";
    }
  }
  if (WINDOW_WORDS[value]) return WINDOW_WORDS[value];
  const [verb, direction] = value.split(" ");
  const where = DIRECTION_WORDS[direction];
  if (where && verb === "focus") return `focuses the window ${where}`;
  if (where && verb === "move") return `moves the window ${where}`;
  if (where && verb === "join") return `joins the window ${where}`;
  if (verb === "focus-display") return `focuses the ${where ? "display" : direction} ${where ?? "display"}`;
  if (verb === "send-to-display") return `sends the window to the ${where ? "display" : direction} ${where ?? "display"}`;
  if (verb === "layout") return `switches the Workspace to ${WINDOW_NAMES[value as WindowCommand] ?? direction}`;
  if (verb === "snap") return `snaps the window: ${(WINDOW_NAMES[value as WindowCommand] ?? direction).toLowerCase()}`;
  return `runs ${value}`;
}

export const DEFAULT_TOGGLE_NIMBLE = "Alt+Backquote";

export function defaultToggleActive(settings: TilingSettings | null, platform: Platform): boolean {
  if (platform !== "macos") return false;
  const named = (value: ShortcutValue) => typeof value === "string" && value.trim() === "toggle-nimble";
  const id = chordId(DEFAULT_TOGGLE_NIMBLE);
  return !Object.values(directKeys(settings)).some(named)
    && !Object.values(settings?.shortcuts?.service ?? {}).some(named)
    && !Object.keys(directKeys(settings)).some((chord) => chordId(chord) === id);
}

export const DEFAULT_CYCLE_LAYOUT = "Alt+T";

export function defaultCycleActive(settings: TilingSettings | null, platform: Platform): boolean {
  if (platform !== "macos") return false;
  const direct = directKeys(settings);
  const id = chordId(DEFAULT_CYCLE_LAYOUT);
  const cycles = (value: ShortcutValue) => typeof value === "string" && value.trim() === "cycle-layout";
  return !Object.values(direct).some(cycles)
    && !Object.values(settings?.shortcuts?.service ?? {}).some(cycles)
    && !Object.keys(direct).some((key) => chordId(key) === id)
    && !(workspaceLayer(settings).enabled && workspaceActionChords(settings).has(id));
}

export type Assessment =
  | { kind: "ok" }
  | { kind: "same" }
  | { kind: "refused"; message: string }
  | { kind: "clash"; chord: string; does: string };

export function assess(
  settings: TilingSettings | null,
  cell: KeyCell,
  chord: string,
  leaderKeys: { name: string; key: string }[],
  platform: Platform,
): Assessment {
  if (!hasModifier(chord)) return { kind: "refused", message: `Keys need a modifier, such as ${platform === "macos" ? "⌥ or ⌃" : "Alt or Ctrl"}.` };
  const reserved = reservedBy(chord, platform);
  if (reserved) return { kind: "refused", message: reserved };
  const id = chordId(chord);
  const leader = leaderKeys.find((leader) => chordId(leader.key) === id);
  if (leader) return { kind: "refused", message: `The ${leader.name} Leader Cut opens with this key. Pick another.` };
  if (workspaceActionChords(settings).has(id)) {
    return { kind: "refused", message: "Workspace shortcuts in Leader Cuts already use this key. Pick another." };
  }
  const held = Object.entries(directKeys(settings, platform)).find(([existing]) => chordId(existing) === id);
  if (!held) {
    const toggle = cell.kind === "window" && cell.command === "toggle-nimble";
    if (!toggle && id === chordId(DEFAULT_TOGGLE_NIMBLE) && defaultToggleActive(settings, platform)) {
      return { kind: "clash", chord: DEFAULT_TOGGLE_NIMBLE, does: describe("toggle-nimble") };
    }
    const cycle = cell.kind === "window" && cell.command === "cycle-layout";
    if (!cycle && id === chordId(DEFAULT_CYCLE_LAYOUT) && defaultCycleActive(settings, platform)) {
      return { kind: "clash", chord: DEFAULT_CYCLE_LAYOUT, does: describe("cycle-layout") };
    }
    return { kind: "ok" };
  }
  if (holds(cell, held[1])) return { kind: "same" };
  return { kind: "clash", chord: held[0], does: describe(held[1]) };
}

function withDirect(settings: TilingSettings | null, direct: Record<string, ShortcutValue>): TilingSettings {
  const base = settings ?? {};
  return { ...base, shortcuts: { ...base.shortcuts, direct } };
}

export function bind(settings: TilingSettings | null, cell: KeyCell, chord: string, stop = true, platform: Platform = "macos"): TilingSettings {
  const prefix = commandPrefix(settings, platform);
  const back = toggleState(settings, platform) === "back";
  const own = new Set(chordsFor(settings, cell, platform));
  const id = chordId(chord);
  const direct: Record<string, ShortcutValue> = {};
  let placed = false;
  for (const [existing, value] of Object.entries(directKeys(settings, platform))) {
    if (chordId(existing) === id) {
      if (!placed) direct[existing] = commandFor(cell, prefix, keepStop(value, stop), back);
      placed = true;
    } else if (!own.has(existing)) {
      direct[existing] = value;
    }
  }
  if (!placed) direct[chord] = commandFor(cell, prefix, stop, back);
  return withDirect(settings, direct);
}

function keepStop(value: ShortcutValue, stop: boolean): boolean {
  const binding = typeof value === "string" ? parseDesk(value) : null;
  return binding && STEPS.has(binding.verb) ? binding.noWrap : stop;
}

export function unbind(settings: TilingSettings | null, cell: KeyCell, platform: Platform = "macos"): TilingSettings {
  const own = new Set(chordsFor(settings, cell, platform));
  return withDirect(settings, Object.fromEntries(Object.entries(directKeys(settings, platform)).filter(([chord]) => !own.has(chord))));
}

export function setWrap(settings: TilingSettings | null, stop: boolean, platform: Platform = "macos"): TilingSettings {
  return withDirect(settings, Object.fromEntries(Object.entries(directKeys(settings, platform)).map(([chord, value]) => {
    const binding = typeof value === "string" ? parseDesk(value) : null;
    if (!binding || !STEPS.has(binding.verb)) return [chord, value];
    return [chord, `${binding.prefix}${binding.verb}${stop ? " --no-wrap" : ""}`];
  })));
}

export function cells(workspaces: string[]): KeyCell[] {
  return [
    ...workspaces.flatMap((workspace): KeyCell[] => [{ kind: "switch", workspace }, { kind: "send", workspace }, { kind: "bring", workspace }]),
    { kind: "previous" }, { kind: "next" }, { kind: "back" }, { kind: "sendPrevious" }, { kind: "sendNext" },
  ];
}

export function windowCells(): KeyCell[] {
  return WINDOW_COMMANDS.map((command) => ({ kind: "window", command }));
}

export function workspaceKeyCount(settings: TilingSettings | null, workspaces: string[], platform: Platform = "macos"): number {
  return cells(workspaces).reduce((count, cell) => count + chordsFor(settings, cell, platform).length, 0);
}

export function clearAll(settings: TilingSettings | null, workspaces: string[], platform: Platform = "macos"): TilingSettings {
  return cells(workspaces).reduce<TilingSettings | null>((next, cell) => unbind(next, cell, platform), settings) ?? {};
}

export interface Planned {
  cell: KeyCell;
  chord: string;
  skipped?: string;
}

const WINDOW_SUGGESTIONS: [WindowCommand, string][] = [
  ["focus left", "Alt+H"], ["focus down", "Alt+J"], ["focus up", "Alt+K"], ["focus right", "Alt+L"],
  ["move left", "Alt+Shift+H"], ["move down", "Alt+Shift+J"], ["move up", "Alt+Shift+K"], ["move right", "Alt+Shift+L"],
  ["previous", "Alt+BracketLeft"], ["next", "Alt+BracketRight"],
  ["resize shrink", "Alt+Minus"], ["resize grow", "Alt+Equal"], ["balance", "Alt+0"],
  ["toggle-layout", "Alt+Slash"], ["toggle-float", "Alt+X"], ["toggle-fullscreen", "Alt+F"],
  ["rotate-split", "Alt+V"], ["make-main", "Alt+Shift+Enter"], ["close-window", "Alt+Shift+Q"],
  ["bar-focus", "Alt+B"], ["toggle-display-awake", "Alt+C"],
];

export const BACK_KEYS: Record<Platform, string> = { macos: "Tab", windows: "Backquote", linux: "D" };

/** Whether a window command does anything here: some commands need a Workspace bar that takes the keyboard. */
export function offered(command: WindowCommand, barTakesKeys: boolean): boolean {
  return barTakesKeys || (!command.startsWith("bar-panel ") && command !== "bar-focus" && command !== "choose-layout");
}

export function suggestions(
  settings: TilingSettings | null,
  workspaces: string[],
  leaderKeys: { name: string; key: string }[],
  platform: Platform,
  group: "workspace" | "window" = "workspace",
  labels = placeLabels(workspaces),
  barTakesKeys = platform !== "windows",
): Planned[] {
  const spare = freeDigits(settings, leaderKeys, platform).filter((digit) => !labels.includes(digit));
  const keyFor = (workspace: string, index: number): string | null => {
    const label = labels[index];
    if (!differsFromPlace(label, index)) return index < 9 ? label : null;
    if (isKey(label) && !keyBlocker(settings, leaderKeys, platform, workspace, label)) return label;
    const set = (["switch", "send"] as const).some((kind) => chordsFor(settings, { kind, workspace }, platform).length);
    return set ? null : spare.shift() ?? null;
  };
  const wanted: [KeyCell, string][] = group === "window"
    ? WINDOW_SUGGESTIONS.filter(([command]) => offered(command, barTakesKeys)).map(([command, chord]) => [{ kind: "window", command }, chord])
    : [
      ...workspaces.flatMap((workspace, index): [KeyCell, string][] => {
        const key = keyFor(workspace, index);
        return key ? keyCells(workspace, key, PLAIN_MODIFIERS) : [];
      }),
      [{ kind: "previous" }, "Alt+Comma"],
      [{ kind: "next" }, "Alt+Period"],
      [{ kind: "back" }, `Alt+${BACK_KEYS[platform]}`],
    ];
  return wanted
    .filter(([cell]) => !chordsFor(settings, cell, platform).length)
    .map(([cell, chord]) => {
      const verdict = assessWorkspaceKey(settings, cell, chord, leaderKeys, platform);
      if (verdict.kind === "refused") return { cell, chord, skipped: verdict.message };
      if (verdict.kind === "clash") return { cell, chord, skipped: `Already ${verdict.does}.` };
      return { cell, chord };
    });
}

function yieldsToWorkspace(value: ShortcutValue): boolean {
  return typeof value === "string" && (PANEL_COMMANDS as readonly string[]).includes(value.trim().replace(/\s+/g, " "));
}

function assessWorkspaceKey(settings: TilingSettings | null, cell: KeyCell, chord: string, leaderKeys: { name: string; key: string }[], platform: Platform): Assessment {
  const verdict = assess(settings, cell, chord, leaderKeys, platform);
  if (verdict.kind !== "clash" || (cell.kind !== "switch" && cell.kind !== "send")) return verdict;
  const held = directKeys(settings, platform)[verdict.chord];
  return held !== undefined && yieldsToWorkspace(held) ? { kind: "ok" } : verdict;
}

export function applyPlan(settings: TilingSettings | null, plan: Planned[], stop: boolean, leaderKeys: { name: string; key: string }[], platform: Platform): TilingSettings {
  return plan.reduce((next, { cell, chord, skipped }) => {
    if (skipped || chordsFor(next, cell, platform).length || assessWorkspaceKey(next, cell, chord, leaderKeys, platform).kind !== "ok") return next;
    return bind(next, cell, chord, stop, platform);
  }, settings ?? {});
}

export interface KeyModifiers {
  go: string;
  send: string;
}

const PLAIN_MODIFIERS: KeyModifiers = { go: "Alt", send: "Alt+Shift" };

/** Digits 1 to 9, then 0, offered as Workspace keys. */
export const DIGITS = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"];

const isKey = (label: string) => /^[A-Z0-9]$/.test(label);

function differsFromPlace(label: string, index: number): boolean {
  return label !== String(index + 1);
}

function placeLabels(workspaces: string[]): string[] {
  return workspaces.map((_, index) => String(index + 1));
}

function digitKeys(settings: TilingSettings | null, workspace: string, digits: RegExp, platform: Platform) {
  return (["switch", "send"] as const).flatMap((kind) => {
    const cell: KeyCell = { kind, workspace };
    return chordsFor(settings, cell, platform).flatMap((chord) => {
      const parts = chord.split("+");
      const main = parts.pop() ?? "";
      const digit = digits.exec(main)?.[1];
      return digit ? [{ cell, chord, digit, to: (key: string) => [...parts, /^Digit/i.test(main) && /\d/.test(key) ? `Digit${key}` : key].join("+") }] : [];
    });
  });
}

function renumberMoves(settings: TilingSettings | null, workspaces: string[], platform: Platform, labels: string[], leaderKeys: { name: string; key: string }[]) {
  const held = workspaces.map((workspace, index) =>
    digitKeys(settings, workspace, differsFromPlace(labels[index], index) ? /^(?:Digit)?([0-9])$/i : /^(?:Digit)?([1-9])$/i, platform));
  const movable = new Set(held.flat().map(({ chord }) => chordId(chord)));
  const fixed = new Map(Object.entries(directKeys(settings, platform)).map(([chord, value]) => [chordId(chord), value]).filter(([id]) => !movable.has(id as string)) as [string, ShortcutValue][]);
  const actions = workspaceActionChords(settings);
  const leaders = new Set(leaderKeys.map(({ key }) => chordId(key)));
  const open = (keys: (typeof held)[number], key: string) => keys.every(({ cell, to }) => {
    const id = chordId(to(key));
    const value = fixed.get(id);
    return (value === undefined || holds(cell, value) || yieldsToWorkspace(value)) && !actions.has(id) && !leaders.has(id) && !reservedBy(to(key), platform)
      && !(id === chordId(DEFAULT_TOGGLE_NIMBLE) && defaultToggleActive(settings, platform))
      && !(id === chordId(DEFAULT_CYCLE_LAYOUT) && defaultCycleActive(settings, platform));
  });
  const wanted = new Set(labels);
  const targets = held.map((keys, index) => {
    const label = labels[index];
    if (!keys.length || !differsFromPlace(label, index)) return index < 9 ? label : null;
    if (isKey(label) && open(keys, label)) return label;
    const free = [keys[0].digit, ...DIGITS].find((digit) => !wanted.has(digit) && open(keys, digit));
    if (free) wanted.add(free);
    return free ?? null;
  });
  return held.flatMap((keys, index) => {
    const target = targets[index];
    if (target === null) return [];
    return keys.filter(({ cell, digit, to }) => {
      const value = fixed.get(chordId(to(target)));
      return digit !== target && !(value !== undefined && holds(cell, value));
    }).map(({ cell, chord, to }) => ({ cell, from: chord, to: to(target) }));
  });
}

export function renumber(settings: TilingSettings | null, workspaces: string[], platform: Platform = "macos", labels = placeLabels(workspaces), leaderKeys: { name: string; key: string }[] = []): { settings: TilingSettings; skipped: Planned[] } {
  const prefix = commandPrefix(settings, platform);
  const back = toggleState(settings, platform) === "back";
  const original = Object.entries(directKeys(settings, platform));
  const layerChords = workspaceActionChords(settings);
  const skipped: Planned[] = [];
  let proposed = renumberMoves(settings, workspaces, platform, labels, leaderKeys);
  for (;;) {
    const moving = new Set(proposed.map(({ from }) => from));
    const direct = Object.fromEntries(original.filter(([chord]) => !moving.has(chord)));
    const survivors = proposed.filter(({ cell, to }) => {
      const id = chordId(to);
      const held = Object.keys(direct).find((key) => chordId(key) === id);
      if (held && yieldsToWorkspace(direct[held])) delete direct[held];
      const taken = held && held in direct ? held : undefined;
      if (taken || layerChords.has(id)) {
        skipped.push({ cell, chord: to, skipped: taken ? `Already ${describe(direct[taken])}.` : "Used by an action in Workspace shortcuts." });
        return false;
      }
      direct[to] = commandFor(cell, prefix, true, back);
      return true;
    });
    if (survivors.length === proposed.length) return { settings: withDirect(settings, direct), skipped };
    proposed = survivors;
  }
}

export function digitsOutOfOrder(settings: TilingSettings | null, workspaces: string[], platform: Platform = "macos", labels = placeLabels(workspaces), leaderKeys: { name: string; key: string }[] = []): boolean {
  return renumberMoves(settings, workspaces, platform, labels, leaderKeys).length > 0;
}

export function refusedChords(error: string | null | undefined): string[] {
  const match = /^Cannot register (\S+(?:, \S+)*):/.exec(error ?? "");
  return match ? match[1].split(", ").map(chordId) : [];
}

function keyCells(workspace: string, key: string, { go, send }: KeyModifiers): [KeyCell, string][] {
  return [[{ kind: "switch", workspace }, `${go}+${key}`], [{ kind: "send", workspace }, `${send}+${key}`]];
}

export function keyBlocker(
  settings: TilingSettings | null, leaderKeys: { name: string; key: string }[], platform: Platform, workspace: string, key: string, modifiers = PLAIN_MODIFIERS,
): { chord: string; does: string } | null {
  for (const [cell, chord] of keyCells(workspace, key, modifiers)) {
    if (!isKey(key)) return { chord, does: "isn’t a key Nimble can use" };
    const verdict = assessWorkspaceKey(settings, cell, chord, leaderKeys, platform);
    if (verdict.kind === "clash") return { chord, does: `already ${verdict.does}` };
    if (verdict.kind === "ok" || verdict.kind === "same") continue;
    const leader = leaderKeys.find((leader) => chordId(leader.key) === chordId(chord));
    return { chord, does: leader ? `already opens the ${leader.name} Leader Cut` : reservedBy(chord, platform) ? "is kept by your system" : "is already used by an action in Workspace shortcuts" };
  }
  return null;
}

export function hasKeys(settings: TilingSettings | null, workspace: string, key: string, platform: Platform, modifiers = PLAIN_MODIFIERS): boolean {
  return keyCells(workspace, key, modifiers).every(([cell, chord]) => chordsFor(settings, cell, platform).some((held) => chordId(held) === chordId(chord)));
}

export function freeDigits(settings: TilingSettings | null, leaderKeys: { name: string; key: string }[], platform: Platform, workspace = "\u0000new", modifiers = PLAIN_MODIFIERS): string[] {
  return DIGITS.filter((digit) => keyCells(workspace, digit, modifiers).every(([cell, chord]) => assess(settings, cell, chord, leaderKeys, platform).kind === "ok"));
}

/** Binds a Workspace's switch and send keys to one letter or digit. */
export function bindKey(settings: TilingSettings | null, workspace: string, key: string, platform: Platform, modifiers = PLAIN_MODIFIERS): TilingSettings {
  return keyCells(workspace, key, modifiers).reduce<TilingSettings>((next, [cell, chord]) => bind(next, cell, chord, true, platform), settings ?? {});
}

export function workspaceKey(settings: TilingSettings | null, workspace: string, platform: Platform, { go }: KeyModifiers = PLAIN_MODIFIERS): string | null {
  for (const chord of chordsFor(settings, { kind: "switch", workspace }, platform)) {
    const key = chordId(chord).split("+").pop()?.toUpperCase() ?? "";
    if (isKey(key) && chordId(`${go}+${key}`) === chordId(chord)) return key;
  }
  return null;
}

const BINDING_SCOPES = ["direct", "service", "gestures"] as const;

interface WorkspaceBinding {
  scope: typeof BINDING_SCOPES[number];
  chord: string;
  command: string;
}

const NAMED_COMMAND = /^(\S+(?: --toggle| here)?) (.+)$/;

export function workspaceBindings(settings: TilingSettings | null, { id, name }: { id?: string; name: string }): WorkspaceBinding[] {
  return BINDING_SCOPES.flatMap((scope) => Object.entries((scope === "gestures" ? settings?.gestures : settings?.shortcuts?.[scope]) ?? {}).flatMap(([chord, value]) => {
    const [, command, target] = (typeof value === "string" && NAMED_COMMAND.exec(value.trim())) || [];
    return command && (target === name || target === id) ? [{ scope, chord, command: `${command} ${name}` }] : [];
  }));
}

export function restoreBindings(settings: TilingSettings, bindings: WorkspaceBinding[]): TilingSettings {
  return bindings.reduce((next, { scope, chord, command }) => {
    const keys = (scope === "gestures" ? next.gestures : next.shortcuts?.[scope]) ?? {};
    if (Object.keys(keys).some((taken) => chordId(taken) === chordId(chord))) return next;
    if (scope === "gestures") return { ...next, gestures: { ...keys, [chord]: command } };
    return { ...next, shortcuts: { ...next.shortcuts, [scope]: { ...keys, [chord]: command } } };
  }, settings);
}

export function bindingAt(settings: TilingSettings | null, chord: string): ShortcutValue | null {
  const id = chordId(chord);
  const found = Object.entries(directKeys(settings)).find(([existing]) => chordId(existing) === id);
  return found ? found[1] : null;
}

export function unbindKey(settings: TilingSettings | null, workspace: string, platform: Platform): TilingSettings {
  return unbind(unbind(settings, { kind: "switch", workspace }, platform), { kind: "send", workspace }, platform);
}

export function switchDigit(tiling: TilingSettings | null, workspace: string): string | null {
  return digitFor(tiling, workspace, "switch");
}

export function digitFor(tiling: TilingSettings | null, workspace: string, kind: "switch" | "send"): string | null {
  for (const chord of chordsFor(tiling, { kind, workspace })) {
    const key = chord.split("+").pop()?.trim() ?? "";
    if (/^\d$/.test(key)) return key;
  }
  return null;
}
