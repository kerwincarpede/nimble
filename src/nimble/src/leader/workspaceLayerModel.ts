import { assess, bind, chordId, chordsFor, DEFAULT_TOGGLE_NIMBLE, defaultToggleActive, describe, inWorkspaceLayer, parseDesk, reservedBy, suggestions, workspaceLayer } from "../live-workspaces/keyBindings";
import type { ShortcutValue, TilingSettings, WorkspaceLayer, WorkspaceModifier } from "../live-workspaces/tiling";
import { MENU_KEY_NAMES, isReservedKey } from "./menuKeys";
import type { MenuItem } from "./types";

export const WORKSPACE_LAYER_ID = "nimble:workspace-shortcuts";
export const WORKSPACE_LAYER_NAME = "Workspace shortcuts";

export interface WorkspaceBinding {
  chord: string;
  key: string;
  shifted: boolean;
  grouped: boolean;
  label: string;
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

export function workspaceBindings(settings: TilingSettings): WorkspaceBinding[] {
  const { modifier } = workspaceLayer(settings);
  return Object.entries(settings.shortcuts?.direct ?? {}).flatMap(([chord, value]) => {
    if (typeof value !== "string" || !parseDesk(value)) return [];
    const words = describe(value);
    const parts = chordId(chord).split("+");
    const main = parts.pop() ?? "";
    return [{ chord, key: physicalMenuKey(main) ?? main, shifted: parts.includes("shift"), grouped: inWorkspaceLayer(chord, modifier), label: words[0].toUpperCase() + words.slice(1) }];
  });
}

export function workspaceChord(modifier: WorkspaceModifier, key: string, shifted = false): string {
  return `${modifier}+${shifted ? "Shift+" : ""}${key}`;
}

function chordProblem(settings: TilingSettings, chord: string, leaderKeys: LeaderKeys, ignoreIfDirect?: string): string | null {
  const id = chordId(chord);
  const otherLeader = leaderKeys.find(({ key }) => chordId(key) === id);
  if (otherLeader) return `${otherLeader.name} in Leader Cuts already uses this key.`;
  if (Object.keys(settings.shortcuts?.direct ?? {}).some((key) => key !== ignoreIfDirect && chordId(key) === id)) return "Another direct shortcut already uses this key.";
  if (defaultToggleActive(settings, "macos") && id === chordId(DEFAULT_TOGGLE_NIMBLE)) return "Nimble uses this key to show or hide its window.";
  return reservedBy(chord, "macos");
}

export function itemKeyProblem(settings: TilingSettings, key: string, leaderKeys: LeaderKeys, items: MenuItem[]): string | null {
  const chord = workspaceChord(workspaceLayer(settings).modifier, key);
  if (physicalMenuKey(key) !== key) return "Choose an unshifted letter, digit or key on the keyboard map.";
  if (items.some((item) => chordId(workspaceChord(workspaceLayer(settings).modifier, item.key)) === chordId(chord))) return "Another action already uses this key.";
  return chordProblem(settings, chord, leaderKeys);
}

export function rebindWorkspaceShortcut(settings: TilingSettings, original: string, chord: string | null, leaderKeys: LeaderKeys): Result {
  const direct = { ...settings.shortcuts?.direct };
  const command = direct[original];
  if (command === undefined) return { problem: "That shortcut has changed. Choose it again." };
  if (chord) {
    if (!chordId(chord).includes("+")) return { problem: "Hold a modifier, such as Option, while pressing the key." };
    const layer = workspaceLayer(settings);
    if (layer.items.some(({ key }) => chordId(workspaceChord(layer.modifier, key)) === chordId(chord))) return { problem: "A Workspace shortcut action already uses this key." };
    const problem = chordProblem(settings, chord, leaderKeys, original);
    if (problem) return { problem };
  }
  delete direct[original];
  if (chord) direct[chord] = command;
  return { settings: { ...settings, shortcuts: { ...settings.shortcuts, direct } } };
}

function withoutBindings(settings: TilingSettings, bindings: WorkspaceBinding[]): Record<string, ShortcutValue> {
  const direct = { ...settings.shortcuts?.direct };
  bindings.forEach(({ chord }) => { delete direct[chord]; });
  return direct;
}

export function changeWorkspaceModifier(settings: TilingSettings, modifier: WorkspaceModifier, leaderKeys: LeaderKeys): Result {
  const layer = workspaceLayer(settings);
  const moving = workspaceBindings(settings).filter(({ grouped }) => grouped);
  const original = settings.shortcuts?.direct ?? {};
  const direct = withoutBindings(settings, moving);
  const next = withWorkspaceLayer(settings, { ...layer, modifier }, direct);
  for (const { key } of layer.items) {
    const chord = workspaceChord(modifier, key);
    const problem = chordProblem(next, chord, leaderKeys);
    if (problem) return { problem: `${chord}: ${problem}` };
  }
  for (const { chord, shifted } of moving) {
    const moved = workspaceChord(modifier, chord.split("+").pop() ?? "", shifted);
    const problem = chordProblem(next, moved, leaderKeys);
    if (problem) return { problem: `${moved}: ${problem}` };
    if (!shifted && layer.items.some(({ key }) => chordId(workspaceChord(modifier, key)) === chordId(moved))) {
      return { problem: `${moved}: A Workspace shortcut action already uses this key.` };
    }
    direct[moved] = original[chord];
  }
  return { settings: next };
}

export function restoreWorkspaceDefaults(settings: TilingSettings, names: string[], leaderKeys: LeaderKeys): Result {
  const current = workspaceLayer(settings);
  const layer: WorkspaceLayer = { ...current, modifier: "Alt", enabled: true };
  if (current.modifier !== layer.modifier) {
    for (const { key } of layer.items) {
      const chord = workspaceChord(layer.modifier, key);
      const problem = chordProblem(settings, chord, leaderKeys);
      if (problem) return { problem: `${chord}: ${problem}` };
    }
  }
  const original = settings.shortcuts?.direct ?? {};
  const plan = suggestions({}, names, [], "macos").flatMap((step) => {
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
      const verdict = assess(free, cell, chord, leaderKeys, "macos");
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
