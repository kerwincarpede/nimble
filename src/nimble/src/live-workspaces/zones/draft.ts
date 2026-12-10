import type { WorkspaceLayout, WorkspaceSnapshot } from "../api";
import type { DisplayInfo } from "../tiling";
import { WHOLE, type ZoneLayout, type ZoneSettings } from "./presets";
import { levelSettings, resolveZones, sameLevel, type ZoneLevel } from "./settings";

export interface LevelDraft {
  level: ZoneLevel;
  layout?: WorkspaceLayout | null;
  zoneLayout?: string | null;
  geometry?: ZoneLayout;
}

export type ZoneDraft = LevelDraft[];

export function readDraft(draft: ZoneDraft, level: ZoneLevel): LevelDraft | undefined {
  return draft.find((change) => sameLevel(change.level, level));
}

export function changeDraft(draft: ZoneDraft, level: ZoneLevel, change: Partial<Omit<LevelDraft, "level">>): ZoneDraft {
  const index = draft.findIndex((entry) => sameLevel(entry.level, level));
  const next = { ...draft[index], ...change, level };
  if (index < 0) return [...draft, next];
  return draft.map((entry, at) => at === index ? next : entry);
}

export function draftSettings(change: LevelDraft | undefined, original: ZoneSettings): ZoneSettings & { geometry?: ZoneLayout } {
  return {
    layout: change?.layout === undefined ? original.layout : change.layout ?? undefined,
    zoneLayout: change?.zoneLayout === undefined ? original.zoneLayout : change.zoneLayout ?? undefined,
    geometry: change?.geometry,
  };
}

export function resolveDraft(draft: ZoneDraft, level: ZoneLevel, snapshot: WorkspaceSnapshot, displays: DisplayInfo[], skipOwn = false) {
  return resolveZones(level, snapshot.tiling, snapshot.workspaces, displays, skipOwn,
    (scope, settings) => draftSettings(readDraft(draft, scope), settings));
}

export function originalLevel(level: ZoneLevel, snapshot: WorkspaceSnapshot, displays: DisplayInfo[]): ZoneSettings {
  return levelSettings(level, snapshot.tiling, snapshot.workspaces, displays);
}

export function startingDraft(level: ZoneLevel, snapshot: WorkspaceSnapshot, displays: DisplayInfo[]): ZoneDraft {
  if (!level.display) return [];
  const { zoneSource } = resolveDraft([], level, snapshot, displays);
  const ownOrSpecific = !!zoneSource && (zoneSource.workspace !== null || zoneSource.display !== null);
  return ownOrSpecific ? [] : [{ level, zoneLayout: WHOLE.id }];
}
