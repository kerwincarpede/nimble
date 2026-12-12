import { leader as leaderRequest } from "../leader/api";
import { newItem } from "../leader/keymap";
import { suggestedTriggers, suggestKey, triggerProblem } from "../leader/triggers";
import { newLeader, type LeaderConfig, type LeaderStatus, type MenuItem, type Trigger } from "../leader/types";
import { liveWorkspaces, saveTiling, type WorkspaceEdit, type WorkspaceSnapshot } from "../live-workspaces/api";
import { rememberWorkspaceIds } from "../live-workspaces/keyBindings";
import { applyStyle, currentStyle, defaultModifier, HYPER, planStyle, type StyleChoice, type StyleContext } from "../live-workspaces/keyStyles";
import type { KeyLayout, Platform } from "../runtime/types";
import type { InstalledApp } from "../workspace/api";
import { tileLater } from "./dismissed";

export const NUMBERED = ["1", "2", "3", "4"];
export const LETTERS = "abcdefghijklmnopqrstuvwxyz".split("");

export interface SetupDraft extends StyleChoice {
  tile: boolean | null;
  names: string[];
  trigger: Trigger | null;
  apps: Record<string, InstalledApp>;
}

export function startingDraft(platform: Platform, layout: KeyLayout, limited: boolean, names: string[], trigger: Trigger | null): SetupDraft {
  return {
    tile: limited ? null : true,
    style: limited ? "none" : "nimble",
    modifier: defaultModifier(platform, layout),
    names: names.length ? names : NUMBERED,
    trigger,
    apps: {},
  };
}

export function leaderChoices(platform: Platform, wayland: boolean, status: LeaderStatus | null): Trigger[] {
  const native = !wayland && (platform !== "linux" || !!status?.nativeInput);
  return suggestedTriggers(platform, native, status?.suggestions ?? [], status?.hyper)
    .filter((trigger) => !triggerProblem(trigger, platform, wayland, status?.hyper));
}

export function sameApp(a: InstalledApp, b: InstalledApp): boolean {
  return JSON.stringify(a.app) === JSON.stringify(b.app);
}

export function letterFor(apps: Record<string, InstalledApp>, app: InstalledApp): string | null {
  return Object.keys(apps).find((letter) => sameApp(apps[letter], app)) ?? null;
}

export function suggestLetters(chosen: Record<string, InstalledApp>, apps: InstalledApp[]): Record<string, InstalledApp> {
  const letters = { ...chosen };
  for (const app of apps) {
    if (letterFor(letters, app)) continue;
    const letter = suggestKey(app.name, [...Object.keys(letters), ..."0123456789"]);
    if (letter) letters[letter] = app;
  }
  return letters;
}

export function appItem(key: string, app: InstalledApp, platform: Platform): MenuItem {
  const item = newItem("app", key, platform, app.name);
  if (item.type !== "action") return item;
  return { ...item, action: { ...item.action, targets: { ...item.action.targets, [platform]: { type: "app", app: app.app } } } };
}

export function nameProblem(names: string[]): string | null {
  const used = names.map((name, index) => (name.trim() || String(index + 1)).toLowerCase());
  return new Set(used).size === used.length ? null : "Give each Workspace a different name.";
}

async function nameWorkspaces(start: WorkspaceSnapshot, wanted: string[]): Promise<WorkspaceSnapshot> {
  let snapshot = start;
  const names = wanted.map((name, index) => name.trim() || String(index + 1));
  const edit = async (change: WorkspaceEdit) => {
    snapshot = await liveWorkspaces({ kind: "edit", folder: snapshot.folder, basedOn: snapshot.revision, edit: change });
  };
  while (snapshot.workspaces.length > names.length) {
    const last = snapshot.workspaces.length - 1;
    const target = snapshot.workspaces[Math.max(0, names.length - 1)].name;
    await edit({ kind: "remove", name: snapshot.workspaces[last].name, target });
  }
  for (const [index, name] of names.entries()) {
    const there = snapshot.workspaces[index];
    if (there?.name === name) continue;
    const taken = snapshot.workspaces.find((row, at) => at > index && row.name === name);
    if (taken) await edit({ kind: "rename", name: taken.name, target: `${name} ${crypto.randomUUID().slice(0, 8)}` });
    if (there) await edit({ kind: "rename", name: there.name, target: name });
    else await edit({ kind: "create", name, color: null, display: "", position: index });
  }
  return snapshot;
}

function withLeader(config: LeaderConfig, draft: SetupDraft, platform: Platform): LeaderConfig {
  const [first, ...rest] = config.leaders;
  const leader = { ...(first ?? newLeader("Main")), trigger: draft.trigger ?? first.trigger };
  const letters = new Set(Object.keys(draft.apps));
  const items = [
    ...leader.items.filter((item) => !letters.has(item.key)),
    ...Object.entries(draft.apps).map(([key, app]) => appItem(key, app, platform)),
  ];
  return { leaders: [{ ...leader, items }, ...rest] };
}

export async function applySetup(draft: SetupDraft, { platform, layout, portal, leaders, saveLeaders }: Pick<StyleContext, "platform" | "layout" | "portal"> & {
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
    const context: StyleContext = { platform, layout, portal, workspaces: draft.tile ? snapshot.workspaces.map(({ name }) => name) : [], leaderKeys: snapshot.leaderKeys };
    const current = currentStyle(snapshot.tiling, context);
    const styled = applyStyle(snapshot.tiling, planStyle(draft, context, snapshot.tiling, current), current, context);
    const tiling = draft.tile ? { ...styled, layout: draft.style === "scrolling" ? "scrolling" as const : "tiles" as const } : styled;
    await saveTiling(tiling, snapshot.revision, true);
    if (draft.modifier === HYPER) await turnOnHyper();
  }
  if (draft.tile) await startTiling();
  else if (draft.tile === false) {
    tileLater(false);
    if (snapshot.status.enabled || snapshot.status.ownership === "manager") await liveWorkspaces({ kind: "manage", action: "disable" });
  }
}

export async function turnOnHyper(): Promise<void> {
  await leaderRequest({ kind: "setHyper", enabled: true, key: "capsLock", quickPress: "none", includeShift: false, secureInput: false });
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
