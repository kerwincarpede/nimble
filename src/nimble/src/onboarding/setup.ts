import { leader as leaderRequest } from "../leader/api";
import { newItem } from "../leader/keymap";
import { hyperConfigEqual, hyperConfigFromStatus } from "../leader/hyperOptions";
import { suggestKey, triggerProblem } from "../leader/triggers";
import { DEFAULT_HOLD_MS, newLeader, type HyperConfig, type Leader, type LeaderConfig, type LeaderStatus, type MenuItem, type Trigger } from "../leader/types";
import { barSettings } from "../bar/api";
import { liveWorkspaces, saveTiling, type NamedWorkspace, type WorkspaceEdit, type WorkspaceSnapshot } from "../live-workspaces/api";
import { workspaceLabels } from "../live-workspaces/labels";
import { rememberWorkspaceIds } from "../live-workspaces/keyBindings";
import { applyStyle, currentStyle, DEFAULT_STYLE, defaultModifier, HYPER, planStyle, type StyleChoice, type StyleContext } from "../live-workspaces/keyStyles";
import { sameArgs, type KeyLayout, type Platform } from "../runtime/types";
import type { InstalledApp } from "../workspace/api";
import { targetFor } from "../workspace/apps";
import { tileLater } from "./dismissed";

export const NUMBERED = ["1", "2", "3", "4"];
export const LETTERS = "abcdefghijklmnopqrstuvwxyz".split("");

export interface SetupDraft extends StyleChoice {
  tile: boolean | null;
  names: string[];
  bar: boolean;
  hideMenuBar: boolean;
  trigger: Trigger | null;
  apps: Record<string, InstalledApp>;
}

export function startingDraft(platform: Platform, layout: KeyLayout, limited: boolean, names: string[], trigger: Trigger | null): SetupDraft {
  return {
    tile: limited ? null : true,
    style: limited ? "none" : DEFAULT_STYLE,
    modifier: defaultModifier(platform, layout),
    names: names.length ? names : NUMBERED,
    bar: true,
    hideMenuBar: true,
    trigger,
    apps: {},
  };
}

export function leaderChoices(platform: Platform, wayland: boolean, status: LeaderStatus | null): Trigger[] {
  const native = !wayland && (platform !== "linux" || !!status?.nativeInput);
  const trigger = (key: string, mode: Trigger["mode"]): Trigger => ({ key, mode, holdMs: DEFAULT_HOLD_MS });
  const keys = [trigger("Tab", "hold"), trigger("Space", "hold"), trigger("F12", "tap")];
  const single = platform === "macos" ? [trigger("MetaRight", "tap"), ...keys] : [keys[1], keys[0], keys[2]];
  const suggested = status?.suggestions ?? [];
  const preferred = platform === "macos" ? suggested[0] : suggested.find((key) => key === "Control+Shift+Space") ?? suggested[0];
  const shortcuts = (native ? [preferred] : [preferred, ...suggested.filter((key) => key !== preferred)]).filter(Boolean);
  return [...(native ? single : []), ...shortcuts.slice(0, 3).map((key) => trigger(key, "shortcut"))]
    .filter((choice) => !triggerProblem(choice, platform, wayland, status?.hyper));
}

export function mainLeader(config: LeaderConfig | null): Leader | null {
  return config?.leaders.find(({ trigger }) => trigger.mode !== "hyper") ?? null;
}

export function opens(item: MenuItem, app: InstalledApp): boolean {
  return item.type === "action" && Object.values(item.action.targets)
    .some((target) => target.type === "app" && JSON.stringify(target.app) === JSON.stringify(app.app) && sameArgs(target.args, app.args));
}

export function sameApp(a: InstalledApp, b: InstalledApp): boolean {
  return JSON.stringify(a.app) === JSON.stringify(b.app) && sameArgs(a.args, b.args);
}

export function letterFor(apps: Record<string, InstalledApp>, app: InstalledApp): string | null {
  return Object.keys(apps).find((letter) => sameApp(apps[letter], app)) ?? null;
}

export function suggestLetters(chosen: Record<string, InstalledApp>, apps: InstalledApp[], menu: MenuItem[] = []): Record<string, InstalledApp> {
  const letters = { ...chosen };
  const taken = menu.map(({ key }) => key.toLowerCase());
  for (const app of apps) {
    if (letterFor(letters, app) || menu.some((item) => opens(item, app))) continue;
    const letter = suggestKey(app.name, [...Object.keys(letters), ...taken, ..."0123456789"]);
    if (letter) letters[letter] = app;
  }
  return letters;
}

export function appItem(key: string, app: InstalledApp, platform: Platform): MenuItem {
  const item = newItem("app", key, platform, app.name);
  if (item.type !== "action") return item;
  return { ...item, action: { ...item.action, targets: { ...item.action.targets, [platform]: targetFor(app) } } };
}

const typedNames = (names: string[]) => names.map((name, index) => name.trim() || String(index + 1));
const sameName = (a: string, b: string) => a.trim().toLowerCase() === b.toLowerCase();

function keepRows(rows: NamedWorkspace[], names: string[]): (NamedWorkspace | undefined)[] {
  const kept = names.map((name) => rows.find((row) => sameName(row.name, name)));
  const spare = new Set(rows.filter((row) => !kept.includes(row)));
  const fill = (pick: (index: number) => NamedWorkspace | undefined) => names.forEach((_, index) => {
    const row = pick(index);
    if (kept[index] || !row || !spare.delete(row)) return;
    kept[index] = row;
  });
  fill((index) => rows[index]);
  fill(() => [...spare][0]);
  return kept;
}

export function nameProblem(typed: string[], rows: NamedWorkspace[] = []): string | null {
  const names = typedNames(typed);
  if (new Set(names.map((name) => name.toLowerCase())).size < names.length) return "Give each Workspace a different name.";
  const kept = keepRows(rows, names);
  const clash = names.find((name, index) => kept.some((row, at) => at !== index && row?.id === name));
  return clash ? `Another Workspace uses “${clash}” as its ID. Choose a different name.` : null;
}

async function nameWorkspaces(start: WorkspaceSnapshot, wanted: string[]): Promise<WorkspaceSnapshot> {
  let snapshot = start;
  const problem = nameProblem(wanted, start.workspaces);
  if (problem) throw new Error(problem);
  const names = typedNames(wanted);
  const kept = keepRows(start.workspaces, names);
  const edit = async (change: WorkspaceEdit) => {
    snapshot = await liveWorkspaces({ kind: "edit", folder: snapshot.folder, basedOn: snapshot.revision, edit: change });
  };
  const target = kept.filter((row) => row).pop()?.name ?? null;
  for (const row of start.workspaces.filter((row) => !kept.includes(row))) await edit({ kind: "remove", name: row.name, target });
  for (const [index, name] of names.entries()) {
    const row = kept[index];
    if (!row) {
      await edit({ kind: "create", name, color: null, displays: [], position: index });
      continue;
    }
    if (row.name !== name) await edit({ kind: "rename", name: row.name, target: name });
    if (snapshot.workspaces[index]?.name !== name) await edit({ kind: "reorder", name, position: index });
  }
  return snapshot;
}

function withLeader(config: LeaderConfig, draft: SetupDraft, platform: Platform): LeaderConfig {
  const saved = mainLeader(config);
  const leader = { ...(saved ?? newLeader("Main")), ...(draft.trigger && { trigger: draft.trigger }) };
  const taken = new Set(leader.items.map(({ key }) => key.toLowerCase()));
  const items = [
    ...leader.items,
    ...Object.entries(draft.apps).filter(([key]) => !taken.has(key)).map(([key, app]) => appItem(key, app, platform)),
  ];
  const next = { ...leader, items };
  return { leaders: saved ? config.leaders.map((each) => (each === saved ? next : each)) : [next, ...config.leaders] };
}

export interface BarHere {
  shows: boolean;
  menuBar: boolean;
  on: boolean;
}

async function setUpBar(draft: SetupDraft, { shows, menuBar, on }: BarHere): Promise<void> {
  if (!shows || (!draft.bar && !on)) return;
  await barSettings({ enabled: draft.bar });
  if (draft.bar && draft.hideMenuBar && menuBar) await barSettings({ hideMenuBar: true }).catch(() => {});
}

export async function applySetup(draft: SetupDraft, { platform, layout, portal, bar, leaders, saveLeaders }: Pick<StyleContext, "platform" | "layout" | "portal"> & {
  bar: BarHere;
  leaders: LeaderConfig;
  saveLeaders: (config: LeaderConfig) => Promise<boolean>;
}): Promise<void> {
  if (draft.trigger && !await saveLeaders(withLeader(leaders, draft, platform))) {
    throw new Error("Nimble couldn’t save your leader. Choose another key and try again.");
  }
  let snapshot = await liveWorkspaces({ kind: "load" });
  if (draft.tile) snapshot = await nameWorkspaces(snapshot, draft.names);
  rememberWorkspaceIds(snapshot.workspaces);
  if (draft.style !== "none") {
    const context: StyleContext = { platform, layout, portal, workspaces: draft.tile ? snapshot.workspaces.map(({ name }) => name) : [], labels: workspaceLabels(draft.tile ? snapshot.workspaces : []), leaderKeys: snapshot.leaderKeys };
    const current = currentStyle(snapshot.tiling, context);
    const styled = applyStyle(snapshot.tiling, planStyle(draft, context, snapshot.tiling, current));
    const tiling = draft.tile ? { ...styled, layout: draft.style === "scrolling" ? "scrolling" as const : "tiles" as const } : styled;
    if (draft.modifier === HYPER) await turnOnHyper();
    await saveTiling(tiling, snapshot.revision, true);
  }
  if (draft.tile) {
    await startTiling();
    await setUpBar(draft, bar);
  } else if (draft.tile === false) await stopTiling(!!snapshot.status.enabled || snapshot.status.ownership === "manager");
}

async function setHyper(config: HyperConfig): Promise<void> {
  const status = await leaderRequest({ kind: "setHyper", ...config });
  if (status?.error) throw new Error(status.error);
}

export async function turnOnHyper(): Promise<(() => Promise<void>) | null> {
  const { hyper } = await leaderRequest({ kind: "status" });
  if (!hyper?.supported) throw new Error("Hyper isn’t available on this computer. Choose another modifier.");
  const before = hyperConfigFromStatus(hyper);
  const next = { ...before, enabled: true, includeShift: false };
  if (hyperConfigEqual(before, next)) return null;
  await setHyper(next);
  return () => setHyper(before);
}

export async function stopTiling(managing: boolean): Promise<void> {
  tileLater(false);
  if (managing) await liveWorkspaces({ kind: "manage", action: "disable" });
}

export async function startTiling(): Promise<void> {
  try {
    await liveWorkspaces({ kind: "manage", action: "enable" });
    tileLater(false);
  } catch (error) {
    if (!/permissionRequired|unsupported/.test(String(error))) throw tilingProblem(error);
    tileLater(true);
  }
}

function tilingProblem(error: unknown): unknown {
  return String(error).includes("conflict") ? new Error("Another window manager is running. Quit it, then turn on window management in Workspaces.") : error;
}
