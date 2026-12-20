import { assess, bind, bindingAt, chordId, chordsFor, commandPrefix, DEFAULT_TOGGLE_NIMBLE, defaultToggleActive, describe, inWorkspaceLayer, parseDesk, reservedBy, suggestions, WINDOW_COMMANDS, WINDOW_NAMES, workspaceLayer, workspaceRef, type DeskBinding, type WindowCommand } from "../live-workspaces/keyBindings";
import { modifierLabel } from "../app/keys";
import type { ShortcutValue, TilingSettings, WorkspaceLayer, WorkspaceModifier } from "../live-workspaces/tiling";
import type { Platform } from "../runtime/types";
import { MENU_KEY_NAMES, isReservedKey } from "./menuKeys";
import type { MenuItem } from "./types";

export const WORKSPACE_LAYER_ID = "nimble:workspace-shortcuts";
export const WORKSPACE_LAYER_NAME = "Workspace shortcuts";

export const WORKSPACE_MODIFIERS: { value: WorkspaceModifier; name: string }[] = [
  { value: "Alt", name: "Option (⌥)" },
  { value: "Control", name: "Control (⌃)" },
  { value: "Super", name: "Command (⌘)" },
];

export function workspaceSetLabels(modifier: WorkspaceModifier, platform: Platform): { primary: string; shift: string } {
  const cap = modifierLabel(modifier, platform);
  if (platform !== "macos") return { primary: cap, shift: `${cap} + ${modifierLabel("Shift", platform)}` };
  const name = { Alt: "Option", Control: "Control", Super: "Command" }[modifier];
  return { primary: `${cap} ${name}`, shift: `${modifierLabel(`${modifier}+Shift`, platform)} with Shift` };
}

export interface WorkspaceBinding {
  chord: string;
  key: string;
  shifted: boolean;
  grouped: boolean;
  workspace: boolean;
  value: ShortcutValue;
  label: string;
  name: string;
}

type LeaderKeys = { name: string; key: string }[];
type Result = { settings: TilingSettings; skipped?: string[] } | { problem: string };

export function physicalMenuKey(code: string): string | null {
  const key = chordId(code);
  return MENU_KEY_NAMES.find((name) => name.toLowerCase() === key)
    ?? (key.length === 1 && !isReservedKey(key) ? key : null);
}

export function withWorkspaceLayer(settings: TilingSettings, layer: WorkspaceLayer, direct = settings.shortcuts?.direct): TilingSettings {
  return { ...settings, shortcuts: { ...settings.shortcuts, ...(direct && { direct }), workspaceLayer: layer } };
}

export const DESK_ACTIONS: { verb: DeskBinding["verb"]; name: string; named: boolean }[] = [
  { verb: "switch", name: "Switch to a Workspace", named: true },
  { verb: "send-and-follow", name: "Send window and follow", named: true },
  { verb: "send", name: "Send window", named: true },
  { verb: "move-all-then-switch", name: "Move all windows", named: true },
  { verb: "previous", name: "Previous Workspace", named: false },
  { verb: "next", name: "Next Workspace", named: false },
  { verb: "send-previous", name: "Send to previous and follow", named: false },
  { verb: "send-next", name: "Send to next and follow", named: false },
  { verb: "back", name: "Last Workspace", named: false },
];

export function windowCommandOf(value: ShortcutValue): WindowCommand | null {
  const text = typeof value === "string" ? value.trim().replace(/\s+/g, " ") : "";
  return WINDOW_COMMANDS.find((command) => command === text) ?? null;
}

export function shortcutName(value: ShortcutValue): string {
  if (typeof value !== "string") return value.run.trim() ? `Run ${value.run.trim()}` : "Run a command";
  const desk = parseDesk(value);
  switch (desk?.verb) {
    case undefined: break;
    case "switch": return `Switch to ${desk?.workspace}`;
    case "send": return `Send window to ${desk?.workspace}`;
    case "send-and-follow": return `Send window to ${desk?.workspace} and follow`;
    case "move-all-then-switch": return `Move all windows to ${desk?.workspace}`;
    default: return DESK_ACTIONS.find(({ verb }) => verb === desk?.verb)?.name ?? value;
  }
  const command = windowCommandOf(value);
  if (command) return WINDOW_NAMES[command];
  const words = describe(value);
  return words[0].toUpperCase() + words.slice(1);
}

function shortcutLabel(value: ShortcutValue): string {
  if (typeof value !== "string") return value.run.trim() || "Run a command";
  const desk = parseDesk(value);
  switch (desk?.verb) {
    case "switch": return desk.workspace ?? "";
    case "send":
    case "send-and-follow": return `Send to ${desk.workspace}`;
    case "move-all-then-switch": return `All to ${desk.workspace}`;
    default: return shortcutName(value);
  }
}

export function deskCommand(settings: TilingSettings, verb: DeskBinding["verb"], workspace: string, current?: ShortcutValue): string {
  const desk = typeof current === "string" ? parseDesk(current) : null;
  const prefix = desk?.prefix ?? commandPrefix(settings);
  const toggle = verb === "switch" && desk?.verb === "switch" && desk.toggle ? "--toggle " : "";
  if (DESK_ACTIONS.find((action) => action.verb === verb)?.named) return `${prefix}${verb} ${toggle}${workspaceRef(workspace)}`;
  if (verb === "back") return `${prefix}back`;
  const wraps = !!desk && /next$|previous$/.test(desk.verb) && !desk.noWrap;
  return `${prefix}${verb}${wraps ? "" : " --no-wrap"}`;
}

export function workspaceBindings(settings: TilingSettings): WorkspaceBinding[] {
  const { modifier } = workspaceLayer(settings);
  return Object.entries(settings.shortcuts?.direct ?? {}).map(([chord, saved]) => {
    const value = bindingAt(settings, chord) ?? saved;
    const parts = chordId(chord).split("+");
    const main = parts.pop() ?? "";
    return {
      chord, key: physicalMenuKey(main) ?? main, shifted: parts.includes("shift"), grouped: inWorkspaceLayer(chord, modifier),
      workspace: typeof value === "string" && !!parseDesk(value), value, label: shortcutLabel(value), name: shortcutName(value),
    };
  });
}

const CHORD_KEYS: Record<string, string> = {
  ",": "Comma", ".": "Period", "/": "Slash", ";": "Semicolon", "'": "Quote", "-": "Minus", "=": "Equal",
  "[": "BracketLeft", "]": "BracketRight", "\\": "Backslash", "`": "Backquote",
};

export function directChord(modifier: WorkspaceModifier, key: string, shifted: boolean): string {
  return workspaceChord(modifier, CHORD_KEYS[key] ?? (key.length === 1 ? key.toUpperCase() : key), shifted);
}

export function workspaceChord(modifier: WorkspaceModifier, key: string, shifted = false): string {
  return `${modifier}+${shifted ? "Shift+" : ""}${key}`;
}

function chordProblem(settings: TilingSettings, chord: string, leaderKeys: LeaderKeys, platform: Platform, ignoreIfDirect?: string): string | null {
  const id = chordId(chord);
  const otherLeader = leaderKeys.find(({ key }) => chordId(key) === id);
  if (otherLeader) return `${otherLeader.name} in Leader Cuts already uses this key.`;
  if (Object.keys(settings.shortcuts?.direct ?? {}).some((key) => key !== ignoreIfDirect && chordId(key) === id)) return "Another direct shortcut already uses this key.";
  if (defaultToggleActive(settings, platform) && id === chordId(DEFAULT_TOGGLE_NIMBLE)) return "Nimble uses this key to show or hide its window.";
  return reservedBy(chord, platform);
}

export function itemKeyProblem(settings: TilingSettings, key: string, leaderKeys: LeaderKeys, items: MenuItem[], platform: Platform): string | null {
  const chord = workspaceChord(workspaceLayer(settings).modifier, key);
  if (physicalMenuKey(key) !== key) return "Choose an unshifted letter, digit or key on the keyboard map.";
  if (items.some((item) => chordId(workspaceChord(workspaceLayer(settings).modifier, item.key)) === chordId(chord))) return "Another action already uses this key.";
  return chordProblem(settings, chord, leaderKeys, platform);
}

export function rebindWorkspaceShortcut(settings: TilingSettings, original: string, chord: string | null, leaderKeys: LeaderKeys, platform: Platform): Result {
  const direct = { ...settings.shortcuts?.direct };
  const command = direct[original];
  if (command === undefined) return { problem: "That shortcut has changed. Choose it again." };
  if (chord) {
    if (!chordId(chord).includes("+")) return { problem: `Hold a modifier, such as ${platform === "macos" ? "Option" : "Alt"}, while pressing the key.` };
    const layer = workspaceLayer(settings);
    if (layer.items.some(({ key }) => chordId(workspaceChord(layer.modifier, key)) === chordId(chord))) return { problem: "A Workspace shortcut action already uses this key." };
    const problem = chordProblem(settings, chord, leaderKeys, platform, original);
    if (problem) return { problem };
  }
  delete direct[original];
  if (chord) direct[chord] = command;
  return { settings: { ...settings, shortcuts: { ...settings.shortcuts, direct } } };
}

export function freeKeyProblem(settings: TilingSettings, key: string, shifted: boolean, leaderKeys: LeaderKeys, platform: Platform): string | null {
  const layer = workspaceLayer(settings);
  if (!shifted) return itemKeyProblem(settings, key, leaderKeys, layer.items, platform);
  if (physicalMenuKey(key) !== key) return "Choose an unshifted letter, digit or key on the keyboard map.";
  return chordProblem(settings, directChord(layer.modifier, key, true), leaderKeys, platform);
}

export function setShortcut(settings: TilingSettings, chord: string, value: ShortcutValue | null): TilingSettings {
  const direct = { ...settings.shortcuts?.direct };
  if (value === null) delete direct[chord];
  else direct[chord] = value;
  return { ...settings, shortcuts: { ...settings.shortcuts, direct } };
}

export function moveWorkspaceKey(settings: TilingSettings, from: string, to: string, shifted: boolean, leaderKeys: LeaderKeys, platform: Platform): Result {
  const layer = workspaceLayer(settings);
  const [source, target] = [from, to].map((key) => directChord(layer.modifier, key, shifted));
  const direct = settings.shortcuts?.direct ?? {};
  const taken = Object.keys(direct).some((chord) => chordId(chord) === chordId(target)) || (!shifted && layer.items.some(({ key }) => key === to));
  const problem = taken ? null : freeKeyProblem(settings, to, shifted, leaderKeys, platform);
  if (problem) return { problem };
  const swap = (chord: string) => (chordId(chord) === chordId(source) ? target : chordId(chord) === chordId(target) ? source : chord);
  const items = shifted ? layer.items : layer.items.map((item) => (item.key === from ? { ...item, key: to } : item.key === to ? { ...item, key: from } : item));
  return { settings: withWorkspaceLayer(settings, { ...layer, items }, Object.fromEntries(Object.entries(direct).map(([chord, value]) => [swap(chord), value]))) };
}

function withoutBindings(settings: TilingSettings, bindings: WorkspaceBinding[]): Record<string, ShortcutValue> {
  const direct = { ...settings.shortcuts?.direct };
  bindings.forEach(({ chord }) => { delete direct[chord]; });
  return direct;
}

export function changeWorkspaceModifier(settings: TilingSettings, modifier: WorkspaceModifier, leaderKeys: LeaderKeys, platform: Platform): Result {
  const layer = workspaceLayer(settings);
  const moving = workspaceBindings(settings).filter(({ grouped, workspace }) => grouped && workspace);
  const original = settings.shortcuts?.direct ?? {};
  const direct = withoutBindings(settings, moving);
  const next = withWorkspaceLayer(settings, { ...layer, modifier }, direct);
  for (const { key } of layer.items) {
    const chord = workspaceChord(modifier, key);
    const problem = chordProblem(next, chord, leaderKeys, platform);
    if (problem) return { problem: `${chord}: ${problem}` };
  }
  for (const { chord, shifted } of moving) {
    const moved = workspaceChord(modifier, chord.split("+").pop() ?? "", shifted);
    const problem = chordProblem(next, moved, leaderKeys, platform);
    if (problem) return { problem: `${moved}: ${problem}` };
    if (!shifted && layer.items.some(({ key }) => chordId(workspaceChord(modifier, key)) === chordId(moved))) {
      return { problem: `${moved}: A Workspace shortcut action already uses this key.` };
    }
    direct[moved] = original[chord];
  }
  return { settings: next };
}

export function restoreWorkspaceDefaults(settings: TilingSettings, names: string[], leaderKeys: LeaderKeys, platform: Platform): Result {
  const current = workspaceLayer(settings);
  const layer: WorkspaceLayer = { ...current, modifier: "Alt", enabled: true };
  if (current.modifier !== layer.modifier) {
    for (const { key } of layer.items) {
      const chord = workspaceChord(layer.modifier, key);
      const problem = chordProblem(settings, chord, leaderKeys, platform);
      if (problem) return { problem: `${chord}: ${problem}` };
    }
  }
  const original = settings.shortcuts?.direct ?? {};
  const plan = suggestions({}, names, [], platform).flatMap((step) => {
    const saved = chordsFor(settings, step.cell);
    if (saved.some((chord) => chordId(chord) === chordId(step.chord))) return [];
    return [{ ...step, previous: saved.find((chord) => inWorkspaceLayer(chord, current.modifier)) }];
  });
  const skipped: string[] = [];
  let proposed = plan;
  for (;;) {
    const direct = { ...original };
    for (const { previous } of proposed) {
      if (previous) delete direct[previous];
    }
    const free = withWorkspaceLayer(settings, layer, direct);
    const keep = proposed.filter(({ cell, chord }) => {
      const verdict = assess(free, cell, chord, leaderKeys, platform);
      if (verdict.kind === "refused") skipped.push(`${chord}: ${verdict.message}`);
      if (verdict.kind === "clash") skipped.push(`${chord}: Already ${verdict.does}.`);
      return verdict.kind === "ok";
    });
    if (keep.length === proposed.length) {
      for (const { cell, chord, previous } of keep) {
        const old = previous ? original[previous] : undefined;
        const command = old ?? bind({}, cell, chord).shortcuts?.direct?.[chord];
        if (command !== undefined) direct[chord] = command;
      }
      return { settings: free, skipped };
    }
    proposed = keep;
  }
}
