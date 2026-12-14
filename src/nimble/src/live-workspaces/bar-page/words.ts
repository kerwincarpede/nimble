import type { IconName } from "../../app/icons";
import type { BarDisplayStatus, BarPosition, BarSettingsStatus, BarSide, CapsuleId, CapsuleZone, DisplayKind, PresetSummary, WhatShows } from "../../bar/api";

export const POSITIONS: BarPosition[] = ["top", "bottom", "left", "right", "outer"];

export const POSITION_NAME: Record<BarPosition, string> = {
  top: "Top", bottom: "Bottom", left: "Left", right: "Right", outer: "Outer side",
};

const POSITION_PHRASE: Record<BarPosition, string> = {
  top: "at the top", bottom: "at the bottom", left: "on the left", right: "on the right", outer: "on the outer side",
};

export const OUTER_HINT = "The side away from your other displays";

export function positionPhrase(position: BarPosition): string {
  return POSITION_PHRASE[position];
}

export const KIND: Record<DisplayKind, { title: string; one: string; many: string }> = {
  notched: { title: "Built-in displays with a notch", one: "built-in display with a notch", many: "built-in displays with a notch" },
  builtin: { title: "Built-in displays", one: "built-in display", many: "built-in displays" },
  external: { title: "External displays", one: "external display", many: "external displays" },
  ultrawide: { title: "Ultrawide displays", one: "ultrawide display", many: "ultrawide displays" },
};

export const CAPSULE_NAME: Record<CapsuleId, string> = {
  frontApp: "Front app", workspaces: "Workspaces", ai: "AI usage", cpu: "CPU", memory: "Memory", battery: "Battery", volume: "Volume", clock: "Clock",
};

export const CAPSULE_ICON: Record<CapsuleId, IconName> = {
  frontApp: "app", workspaces: "tiles", ai: "spark", cpu: "cpu", memory: "memory", battery: "battery", volume: "volume", clock: "history",
};

export function listed(names: string[]): string {
  if (names.length < 2) return names.join("");
  return `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`;
}

export function presetName(presets: PresetSummary[], id: string): string {
  return presets.find((preset) => preset.id === id)?.name ?? id;
}

export function shownPosition(display: BarDisplayStatus, many: boolean): BarPosition {
  return display.using.position === "outer" && !many ? display.using.side : display.using.position;
}

export function mapLabel(display: BarDisplayStatus, presets: PresetSummary[]): string {
  const name = presetName(presets, display.using.preset);
  if (!display.using.arrangement) return name;
  return `${name} · ${display.using.arrangement === "full" ? "Full width" : "Centre wing"}`;
}

export function choiceText(display: BarDisplayStatus, presets: PresetSummary[], many: boolean): string {
  const name = presetName(presets, display.using.preset);
  const preset = presets.find((entry) => entry.id === display.using.preset);
  if (display.using.arrangement || preset?.fixedPosition) return mapLabel(display, presets);
  return `${name} · ${POSITION_NAME[shownPosition(display, many)]}`;
}

export function barSummary(status: BarSettingsStatus | null): string {
  if (!status) return "";
  if (!status.enabled) return "Off";
  const used = [...new Set(status.displays.map((display) => display.using.preset))];
  if (used.length === 1) return `On · ${presetName(status.presets, used[0])}`;
  return used.length ? `On · ${used.length} presets` : "On";
}

export function placeableAt(preset: PresetSummary, position: BarPosition): boolean {
  return preset.placeable[position]?.ok !== false;
}

export function unplaceable(preset: PresetSummary, many: boolean): string | null {
  const offered = preset.positions.filter((position) => many || position !== "outer");
  if (offered.some((position) => placeableAt(preset, position))) return null;
  return offered.map((position) => preset.placeable[position]?.reason).find(Boolean) ?? "This desktop can’t place it.";
}

export function positionFor(preset: PresetSummary, current: BarPosition): BarPosition {
  const usable = (position: BarPosition) => preset.positions.includes(position) && placeableAt(preset, position);
  if (usable(current)) return current;
  if (usable(preset.defaultPosition)) return preset.defaultPosition;
  return preset.positions.find(usable) ?? preset.defaultPosition;
}

export interface CapsuleGroup {
  label: string;
  rows: WhatShows[];
}

const ZONES: CapsuleZone[] = ["start", "centre", "end"];

export function capsuleGroups(rows: WhatShows[], { preset, side, notched }: { preset: string; side: BarSide; notched: boolean }): CapsuleGroup[] {
  const across = side === "top" || side === "bottom";
  const of = (...zones: CapsuleZone[]) => zones.flatMap((zone) => rows.filter((row) => row.zone === zone));
  if (preset === "pill") return [{ label: "In the pill", rows: of("start", "centre", "end") }].filter((group) => group.rows.length > 0);
  const groups: CapsuleGroup[] = preset === "nimble" && !across
    ? [{ label: "Tab at the top", rows: of("centre") }, { label: "Down the side", rows: of("start", "end") }]
    : ZONES.map((zone) => ({
      label: across
        ? { start: "Left", centre: preset === "nimble" && notched && side === "top" ? "At the notch" : "Middle", end: "Right" }[zone]
        : { start: "Top", centre: "Middle", end: "Bottom" }[zone],
      rows: of(zone),
    }));
  return groups.filter((group) => group.rows.length > 0);
}
