import type { CSSProperties } from "react";
import type { Platform } from "../runtime/types";
import type { ManagementStatus, NamedWorkspace } from "./api";

export const PLATES = [
  ["Blue", "#3d6882"], ["Teal", "#2c7a68"], ["Green", "#5f7337"],
  ["Amber", "#a9761a"], ["Red", "#a24537"], ["Purple", "#685887"],
] as const;

export function plateStyle(color: string | null, index: number): CSSProperties {
  const known = PLATES.findIndex(([, value]) => value === color?.toLowerCase());
  return { background: known >= 0 ? `var(--c${known + 1})` : color ?? `var(--c${index % PLATES.length + 1})` };
}

export type Displays = ManagementStatus["displays"];

export function displayLabel(name: string): string {
  return name.trim().toLowerCase();
}

export function displayPreference(display: Displays[number], displays: Displays): string {
  if (display.builtIn && matchDisplay("built-in", displays)?.id === display.id) return "built-in";
  const name = display.name.trim();
  return matchDisplay(name, displays)?.id === display.id ? name : display.id;
}

export const MAIN_DISPLAY = "main";

export function displayName(wanted: string): string {
  return wanted === MAIN_DISPLAY ? "Main display" : wanted === "built-in" ? "Built-in display" : wanted;
}

export function matchDisplay(wanted: string, displays: Displays): Displays[number] | undefined {
  if (!wanted) return;
  const byId = displays.find((display) => display.id === wanted);
  if (byId) return byId;
  if (wanted === MAIN_DISPLAY) return displays.find((display) => display.primary) ?? displays[0];
  if (wanted === "built-in") {
    const builtIn = displays.filter((display) => display.builtIn);
    if (builtIn.length === 1) return builtIn[0];
  }
  const label = displayLabel(wanted);
  if (!label) return;
  const exact = displays.filter((display) => displayLabel(display.name) === label);
  if (exact.length) return exact.length === 1 ? exact[0] : undefined;
  const former = displays.find((display) => display.formerName && displayLabel(display.formerName) === label);
  if (former) return former;
  const matches = displays.filter((display) => displayLabel(display.name).includes(label));
  return matches.length === 1 ? matches[0] : undefined;
}

export function firstConnected(preferred: string[], displays: Displays): Displays[number] | undefined {
  for (const wanted of preferred) {
    const display = matchDisplay(wanted, displays);
    if (display) return display;
  }
}

export function displayState(row: NamedWorkspace, status: ManagementStatus) {
  const live = status.ownership === "manager";
  const state = live ? status.workspaces?.find((workspace) => workspace.name === row.name) : undefined;
  const preferred = firstConnected(row.displays, status.displays);
  const resolved = status.displays.find((display) => display.id === state?.displayId)
    ?? preferred ?? status.displays.find((display) => display.primary) ?? status.displays[0];
  const hidden = !!state?.hidden;
  const fallback = !hidden && (state?.fallback ?? (row.displays.length > 0 && !preferred && !!resolved));
  const label = resolved?.name ?? displayName(row.displays[0] ?? MAIN_DISPLAY);
  return { state, fallback, hidden, label, display: resolved };
}

export function preferredName(row: NamedWorkspace, status: ManagementStatus): string {
  const wanted = row.displays[0] ?? MAIN_DISPLAY;
  return status.knownDisplays?.find((display) => display.id === wanted)?.name ?? displayName(wanted);
}

export function hidesWhenAway(row: NamedWorkspace): boolean {
  return !!row.onlyWhenConnected && row.displays.length > 0 && !row.displays.includes(MAIN_DISPLAY);
}

export function reorderHint(platform: Platform) {
  return platform === "macos" ? "Drag, or press ⌥ ↑ or ⌥ ↓, to reorder." : "Drag, or press Alt+↑ or Alt+↓, to reorder.";
}
