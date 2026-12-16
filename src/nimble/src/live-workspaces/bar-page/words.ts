import type { IconName } from "../../app/icons";
import type { BarDisplayStatus, BarPosition, BarSettingsStatus, CapsuleId, PresetSummary } from "../../bar/api";
import { themeOf } from "../../bar/themes/themes";
import { zoneLabel } from "./arrangement";

export const POSITIONS: BarPosition[] = ["top", "bottom", "left", "right", "outer"];

export const POSITION_NAME: Record<BarPosition, string> = {
  top: "Top", bottom: "Bottom", left: "Left", right: "Right", outer: "Outer side",
};

const POSITION_PHRASE: Record<BarPosition, string> = {
  top: "at the top", bottom: "at the bottom", left: "on the left", right: "on the right", outer: "on the outer side",
};

export function positionPhrase(position: BarPosition): string {
  return POSITION_PHRASE[position];
}

export const OUTER_HINT = "The side away from your other displays";

export const CAPSULE_NAME: Record<CapsuleId, string> = {
  frontApp: "Front app", workspaces: "Workspaces", ai: "AI usage", cpu: "CPU", memory: "Memory", network: "Network", bluetooth: "Bluetooth", teams: "Teams", github: "GitHub", battery: "Battery", volume: "Volume", clock: "Clock",
};

export const CAPSULE_ICON: Record<CapsuleId, IconName> = {
  frontApp: "app", workspaces: "tiles", ai: "spark", cpu: "cpu", memory: "memory", network: "wifi", bluetooth: "bluetooth", teams: "people", github: "github", battery: "battery", volume: "volume", clock: "history",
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

export function placeText(display: BarDisplayStatus, many: boolean): string {
  return `${POSITION_NAME[shownPosition(display, many)]}${display.atNotch ? " · notch" : ""}`;
}

export function themeText(status: BarSettingsStatus | null): string {
  if (!status) return "";
  const palette = themeOf(status.theme) && status.palettes[status.theme];
  return [presetName(status.presets, status.theme), palette].filter(Boolean).join(" · ");
}

export function zonesText(display: BarDisplayStatus): string {
  const labels = (display.zones ?? [...new Set(display.whatShows.map(({ zone }) => zone))]).map((zone) => zoneLabel(zone, display.using.side));
  if (display.aroundNotch.length) labels.splice(Math.ceil(labels.length / 2), 0, "Around the notch");
  return labels.join(", ");
}

export function placeableAt(preset: PresetSummary, position: BarPosition): boolean {
  return preset.placeable[position]?.ok !== false;
}

export function unplaceable(preset: PresetSummary, many: boolean): string | null {
  const offered = preset.positions.filter((position) => many || position !== "outer");
  if (offered.some((position) => placeableAt(preset, position))) return null;
  return offered.map((position) => preset.placeable[position]?.reason).find(Boolean) ?? "This desktop can’t place it.";
}

export function unoffered(preset: PresetSummary, many: boolean): string | undefined {
  if (preset.fixedPosition) return undefined;
  return preset.positions.filter((position) => (many || position !== "outer") && !placeableAt(preset, position)).map((position) => preset.placeable[position]?.reason).find(Boolean);
}
