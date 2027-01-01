import { stable } from "../../leader/useLeaders";
import type { WorkspaceSnapshot } from "../api";
import { ruleFor, type DisplayInfo } from "../tiling";
import { draftSettings, originalLevel, readDraft, type LevelDraft, type ZoneDraft } from "./draft";
import { PRESETS, type ZoneLayout, type ZoneSettings } from "./presets";
import { DEFAULT_LEVEL, levelName, sameLevel, type ZoneLevel } from "./settings";

interface LayoutChange {
  id: string;
  value: ZoneLayout | null;
}

interface LevelChange extends ZoneLevel {
  displayRuleName?: string;
  settings: ZoneSettings;
}

export interface ZoneCommit {
  layouts: LayoutChange[];
  levels: LevelChange[];
}

interface Usage {
  name: string;
  level: ZoneLevel | null;
}

export type Sharing = "only" | "all";

export function scopeKey(level: ZoneLevel) {
  return JSON.stringify([level.workspace, level.display]);
}

function usages(id: string, draft: ZoneDraft, base: WorkspaceSnapshot, displays: DisplayInfo[]): Usage[] {
  const rules = base.tiling?.displays ?? [];
  const levels: ZoneLevel[] = [
    DEFAULT_LEVEL, ...displays.map(({ id }) => ({ workspace: null, display: id })),
    ...base.workspaces.flatMap((row) => [
      { workspace: row.name, display: null },
      ...Object.keys(row.displayLayouts ?? {}).map((display) => ({ workspace: row.name, display })),
    ]),
    ...draft.map(({ level }) => level),
  ];
  const scopes = new Map(levels.map((level) => [scopeKey(level), level]));
  const explicit = [...scopes.values()].flatMap((level) => {
    const settings = draftSettings(readDraft(draft, level), originalLevel(level, base, displays));
    if ((settings.geometry?.id ?? settings.zoneLayout) !== id) return [];
    return [{ level, name: level.workspace || level.display ? levelName(level, displays) : "Default" }];
  });
  return [
    ...explicit,
    ...rules.flatMap((rule, index) => rule.zoneLayout === id && !displays.some((display) => ruleFor(rules, display, displays) === index)
      ? [{ level: null, name: rule.name ?? rule.id ?? "Display" }] : []),
  ];
}

export function savedLayoutUsages(id: string, base: WorkspaceSnapshot, displays: DisplayInfo[], draft: ZoneDraft = []): string[] {
  return usages(id, draft, base, displays).map(({ name }) => name);
}

export function sharingQuestions(draft: ZoneDraft, base: WorkspaceSnapshot, displays: DisplayInfo[], choices: Record<string, Sharing> = {}) {
  return draft.flatMap((change) => {
    const geometry = change.geometry;
    if (!geometry || PRESETS.some(({ id }) => id === geometry.id) || choices[scopeKey(change.level)]) return [];
    const others = usages(geometry.id, draft, base, displays)
      .filter(({ level }) => !level || (!sameLevel(level, change.level) && choices[scopeKey(level)] !== "only"));
    const sharedEditQueued = draft.some(({ level, geometry: other }) => other?.id === geometry.id && choices[scopeKey(level)] === "all");
    return others.length || sharedEditQueued ? [{
      level: change.level,
      layout: geometry.name,
      others: others.map(({ name }) => name),
      canChangeAll: !sharedEditQueued,
    }] : [];
  });
}

function uniqueName(name: string, names: Set<string>) {
  let value = name;
  for (let index = 2; names.has(value); index += 1) value = `${name} (${index})`;
  names.add(value);
  return value;
}

export function prepareCommit(draft: ZoneDraft, choices: Record<string, Sharing>, base: WorkspaceSnapshot, displays: DisplayInfo[]): {
  update: ZoneCommit;
  undo: ZoneCommit;
} {
  const update: ZoneCommit = { layouts: [], levels: [] };
  const undo: ZoneCommit = { layouts: [], levels: [] };
  const saved = base.tiling?.zoneLayouts ?? [];
  const names = new Set(saved.map(({ name }) => name));
  const sharedOwners = new Map(draft.flatMap(({ level, geometry }) => geometry && choices[scopeKey(level)] === "all"
    ? [[geometry.id, scopeKey(level)] as const] : []));
  const changedIds = new Set<string>();
  for (const change of draft) {
    const { level, geometry } = change;
    const original = originalLevel(level, base, displays);
    const settings = draftSettings(change, original);
    let zoneLayout = settings.zoneLayout;
    if (geometry) {
      const existing = saved.find(({ id }) => id === geometry.id);
      const key = scopeKey(level);
      const sharedOwner = sharedOwners.get(geometry.id);
      const copy = !existing || choices[key] === "only" || (sharedOwner ? sharedOwner !== key : changedIds.has(geometry.id));
      const source = existing ?? PRESETS.find(({ id }) => id === geometry.id);
      const named = !source || geometry.name !== source.name;
      const value = copy ? {
        ...geometry,
        id: globalThis.crypto.randomUUID(),
        name: uniqueName(named ? geometry.name : `${geometry.name} for ${levelName(level, displays).replace(/^the default$/, "Default")}`, names),
      } : geometry;
      changedIds.add(value.id);
      update.layouts.push({ id: value.id, value });
      undo.layouts.push({ id: value.id, value: copy ? null : existing });
      zoneLayout = value.id;
    }
    if (zoneLayout === original.zoneLayout && settings.layout === original.layout) continue;
    const rule = !level.workspace && displays.find(({ id }) => id === level.display);
    const rules = base.tiling?.displays ?? [];
    const match = rule ? rules[ruleFor(rules, rule, displays)] : undefined;
    const displayRuleName = match?.id === undefined ? match?.name : undefined;
    const display = match?.id ?? level.display;
    update.levels.push({ ...level, display, displayRuleName, settings: { layout: settings.layout, zoneLayout } });
    undo.levels.push({ ...level, display, displayRuleName, settings: { layout: original.layout, zoneLayout: original.zoneLayout } });
  }
  return { update, undo };
}

function savedAt({ tiling, workspaces }: WorkspaceSnapshot, { workspace, display, displayRuleName }: LevelChange): ZoneSettings | undefined {
  if (workspace) {
    const row = workspaces.find(({ name }) => name === workspace);
    return display ? row?.displayLayouts?.[display] : row && { layout: row.layout ?? undefined, zoneLayout: row.zoneLayout ?? undefined };
  }
  if (!display) return tiling ?? undefined;
  return tiling?.displays?.find(({ id, name }) => id === display || (id === undefined && !!displayRuleName && name === displayRuleName));
}

function timesUsed(id: string, { tiling, workspaces }: WorkspaceSnapshot): number {
  return [tiling, ...(tiling?.displays ?? []), ...workspaces, ...workspaces.flatMap(({ displayLayouts }) => Object.values(displayLayouts ?? {}))]
    .filter((place) => place?.zoneLayout === id).length;
}

export function undoUnchanged(undo: ZoneCommit, applied: WorkspaceSnapshot, now: WorkspaceSnapshot): ZoneCommit {
  const layoutIn = ({ tiling }: WorkspaceSnapshot, id: string) => stable(tiling?.zoneLayouts?.find((layout) => layout.id === id) ?? null);
  const levels = undo.levels.filter((level) => {
    const [then, current] = [savedAt(applied, level), savedAt(now, level)];
    return then?.layout === current?.layout && then?.zoneLayout === current?.zoneLayout
      && (!level.workspace || now.workspaces.some(({ name }) => name === level.workspace));
  });
  const layouts = undo.layouts.filter(({ id, value }) => layoutIn(applied, id) === layoutIn(now, id)
    && (value !== null || timesUsed(id, now) <= levels.filter((level) => savedAt(now, level)?.zoneLayout === id).length));
  return { levels, layouts };
}

export function hasDraftChanges(draft: ZoneDraft, base: WorkspaceSnapshot, displays: DisplayInfo[]): boolean {
  return draft.some((change: LevelDraft) => {
    const original = originalLevel(change.level, base, displays);
    const settings = draftSettings(change, original);
    return !!change.geometry || original.layout !== settings.layout || original.zoneLayout !== settings.zoneLayout;
  });
}
