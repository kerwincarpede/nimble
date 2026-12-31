import { PLATFORMS, PLATFORM_NAMES, targetProblem } from "../runtime/types";
import type { Profile } from "../workspace/api";
import { menuKeyProblem } from "./menuKeys";
import type { MenuItem } from "./types";

export type Step =
  | { kind: "enter"; path: string[] }
  | { kind: "run"; keys: string[]; label: string }
  | { kind: "up"; path: string[] }
  | { kind: "cancel" }
  | { kind: "help" }
  | { kind: "unknown"; key: string };

export function itemsAt(items: MenuItem[], path: string[]): MenuItem[] | null {
  let current = items;
  for (const key of path) {
    const next = current.find((item) => item.key === key);
    if (!next || next.type !== "submenu") return null;
    current = next.items;
  }
  return current;
}

export function openMenu(items: MenuItem[], path: string[]): string[] {
  let length = path.length;
  while (length && !itemsAt(items, path.slice(0, length))) length -= 1;
  return path.slice(0, length);
}

export function followPath(path: string[], from: string[], to: string[]): string[] {
  return from.every((key, index) => path[index] === key) ? [...to, ...path.slice(from.length)] : path;
}

export function breadcrumbs(items: MenuItem[], path: string[]): string[] {
  const labels: string[] = [];
  let current = items;
  for (const key of path) {
    const next = current.find((item) => item.key === key);
    if (!next || (next.type !== "submenu" && next.type !== "snippets")) break;
    labels.push(next.label);
    if (next.type === "snippets") break;
    current = next.items;
  }
  return labels;
}

const MODIFIER_KEYS = new Set(["Shift", "Control", "Alt", "Meta", "AltGraph", "CapsLock", "OS", "Super", "Hyper", "Fn"]);

export function isModifierKey(key: string): boolean {
  return MODIFIER_KEYS.has(key);
}

export function step(items: MenuItem[], path: string[], key: string, latin?: string | null): Step {
  if (key === "Escape") return { kind: "cancel" };
  if (key === "?") return { kind: "help" };
  if (key === "Backspace") return path.length ? { kind: "up", path: path.slice(0, -1) } : { kind: "cancel" };
  const here = itemsAt(items, path) ?? [];
  const item = here.find((candidate) => candidate.key === key) ?? here.find((candidate) => candidate.key === latin);
  if (!item) return { kind: "unknown", key };
  if (item.type === "submenu" || item.type === "snippets") return { kind: "enter", path: [...path, item.key] };
  return { kind: "run", keys: [...path, item.key], label: itemLabel(item) };
}

export function itemLabel(item: MenuItem): string {
  switch (item.type) {
    case "action":
      return item.action.label;
    case "workspace":
    case "bench":
    case "snippet":
      return item.label;
    case "submenu":
    case "snippets":
      return `${item.label} …`;
  }
}

export function restorable(profile: Profile): boolean {
  return (profile.layouts ?? []).some((layout) => layout.placements.length > 0) || !!profile.waylandCommand;
}

function savedLinks(items: MenuItem[], found = new Set<string>()): ReadonlySet<string> {
  for (const item of items) {
    if (item.type === "submenu") savedLinks(item.items, found);
    else if (item.type === "action") for (const platform of PLATFORMS) {
      const target = item.action.targets[platform];
      if (target.type === "url" || target.type === "urls") found.add(JSON.stringify(target));
    }
  }
  return found;
}

export function menuProblem(items: MenuItem[], profiles?: readonly Profile[], saved: MenuItem[] = []): string | null {
  return itemsProblem(items, profiles, savedLinks(saved));
}

const CHOOSE_A_SNIPPET = "Choose a snippet for this key.";

export function wantsSnippet(problem: string | null): boolean {
  return problem === CHOOSE_A_SNIPPET;
}

export function notSaved(reason: string): string {
  return `Not saved${wantsSnippet(reason) ? "." : ":"} ${reason}`;
}

function itemsProblem(items: MenuItem[], profiles: readonly Profile[] | undefined, links: ReadonlySet<string>): string | null {
  const seen = new Set<string>();
  for (const item of items) {
    const keyProblem = menuKeyProblem(item.key);
    if (keyProblem) return keyProblem;
    if (seen.has(item.key)) return `Two items in one menu use ${item.key}.`;
    seen.add(item.key);
    if (item.type === "submenu") {
      if (!item.label.trim()) return "Give the menu a label.";
      const nested = itemsProblem(item.items, profiles, links);
      if (nested) return nested;
    } else if (item.type === "bench" || item.type === "snippets") {
      if (!item.label.trim()) return "Give the action a label.";
    } else if (item.type === "snippet") {
      if (!item.label.trim()) return "Give the action a label.";
      if (!item.snippet.trim()) return CHOOSE_A_SNIPPET;
    } else if (item.type === "workspace") {
      if (!item.label.trim()) return "Give the action a label.";
      if (!item.profileId.trim()) return `${item.label}: choose a Bench.`;
      if (profiles) {
        const profile = profiles.find(({ id }) => id === item.profileId);
        if (!profile) return `${item.label}: its Bench was removed. Choose another one.`;
        if (item.mode === "restore" && !restorable(profile)) {
          return `${item.label}: ${profile.name} has no window layout to rearrange. Add one in Benches, or choose Launch.`;
        }
      }
    } else if (!item.action.label.trim()) {
      return "Give the action a label.";
    } else {
      for (const platform of PLATFORMS) {
        const target = item.action.targets[platform];
        const urls = target.type === "url" ? [target.url] : target.type === "urls" ? target.urls : [];
        if (urls.some((url) => /^raycast:/i.test(url) && !/^raycast:\/\/[^/?#\s]/i.test(url))) {
          return "Paste the full Raycast deeplink.";
        }
        const problem = targetProblem(target, platform, links.has(JSON.stringify(target)));
        if (problem) return `${item.action.label} on ${PLATFORM_NAMES[platform]}: ${problem}`;
      }
    }
  }
  return null;
}
