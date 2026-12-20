import type { NamedWorkspace, WorkspaceLayout } from "../api";
import { ruleFor, type DisplayInfo, type TilingSettings } from "../tiling";
import { HALVES, PRESETS, type ZoneLayout, type ZoneSettings } from "./presets";

export interface ZoneLevel {
  workspace: string | null;
  display: string | null;
}

export const DEFAULT_LEVEL: ZoneLevel = { workspace: null, display: null };

export function sameLevel(a: ZoneLevel, b: ZoneLevel): boolean {
  return a.workspace === b.workspace && a.display === b.display;
}

export function layoutTitle(layout: WorkspaceLayout): string {
  switch (layout) {
    case "tiles": return "Tiles";
    case "split": return "Split";
    case "main-and-stack": return "Main and stack";
    case "accordion": return "Accordion";
    case "scrolling": return "Scrolling";
    case "zones": return "Zones";
    case "float": return "Float";
  }
}

export function levelName(level: ZoneLevel, displays: DisplayInfo[]): string {
  const display = level.display ? displays.find(({ id }) => id === level.display)?.name ?? level.display : null;
  if (level.workspace && display) return `${level.workspace} on ${display}`;
  return level.workspace ?? display ?? "the default";
}

export function levelChain(level: ZoneLevel): ZoneLevel[] {
  if (level.workspace && level.display) return [
    level, { workspace: level.workspace, display: null }, { workspace: null, display: level.display }, DEFAULT_LEVEL,
  ];
  return level.workspace || level.display ? [level, DEFAULT_LEVEL] : [DEFAULT_LEVEL];
}

export function levelSettings(level: ZoneLevel, tiling: TilingSettings | null, rows: NamedWorkspace[], displays: DisplayInfo[]): ZoneSettings {
  if (level.workspace) {
    const workspace = rows.find((row) => row.name === level.workspace);
    if (level.display) return workspace?.displayLayouts?.[level.display] ?? {};
    return { layout: workspace?.layout ?? undefined, zoneLayout: workspace?.zoneLayout ?? undefined };
  }
  if (!level.display) return tiling ?? {};
  const display = displays.find(({ id }) => id === level.display);
  const rules = tiling?.displays ?? [];
  return display ? rules[ruleFor(rules, display, displays)] ?? {} : {};
}

export function resolveZones(level: ZoneLevel, tiling: TilingSettings | null, rows: NamedWorkspace[], displays: DisplayInfo[], skipOwn = false,
  draft: (level: ZoneLevel, settings: ZoneSettings) => ZoneSettings & { geometry?: ZoneLayout } = (_, settings) => settings): {
  layout: WorkspaceLayout;
  layoutSource: ZoneLevel;
  zones: ZoneLayout;
  zoneSource: ZoneLevel | null;
} {
  const chain = levelChain(level).slice(skipOwn ? 1 : 0).map((source) => ({ source, settings: draft(source, levelSettings(source, tiling, rows, displays)) }));
  const layout = chain.find(({ settings }) => settings.layout !== undefined);
  const zones = chain.find(({ settings }) => settings.zoneLayout !== undefined || settings.geometry !== undefined);
  const all = [...PRESETS, ...(tiling?.zoneLayouts ?? [])];
  return {
    layout: layout?.settings.layout ?? "tiles",
    layoutSource: layout?.source ?? DEFAULT_LEVEL,
    zones: zones?.settings.geometry ?? all.find(({ id }) => id === zones?.settings.zoneLayout) ?? HALVES,
    zoneSource: zones?.source ?? null,
  };
}

export function joinNames(names: string[]): string {
  return names.length < 2 ? names.join("") : `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`;
}
