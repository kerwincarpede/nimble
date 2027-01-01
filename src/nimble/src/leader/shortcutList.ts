import { cutPlace, keycapLabel } from "../app/keys";
import { appItem, LETTERS } from "../onboarding/setup";
import { validUrl, newShellCommand, type Platform, type Target } from "../runtime/types";
import type { InstalledApp, OpenWindow, Profile } from "../workspace/api";
import { appMatches, hasOpenWindow } from "../workspace/apps";
import { plainAppId } from "../workspace/layouts";
import { hyperKey, hyperShortcutKey } from "./hyperShortcuts";
import { itemAt, kindOf, KINDS, labelOf, newItem, pasted, removeAt, snippetDetail, workspaceLabel, type Kind } from "./keymap";
import { keyCap, keySpoken, MENU_KEY_NAMES } from "./menuKeys";
import { itemsAt } from "./navigation";
import { remember, remembered } from "./storage";
import { targetLabel } from "./targetLabel";
import { replaceAt } from "./tree";
import { conflicts, registeredCode, suggestKey, triggerPhrase } from "./triggers";
import { HYPER_LEADER_NAME, leaderName, newLeader, type Leader, type MenuItem, type Trigger } from "./types";
import { stable } from "./useLeaders";

const NEW_HYPER = "new-hyper";

export interface Lane {
  id: string;
  name: string;
  trigger: Trigger;
  leader: Leader | null;
  hyper: boolean;
}

export interface Cut {
  leaderId: string;
  path: string[];
}

export interface Thing {
  id: string;
  name: string;
  kind: Kind;
  detail: string;
  open: boolean;
  sample: MenuItem;
  cuts: Cut[];
  app?: InstalledApp;
}

export interface Section {
  title: string;
  things: Thing[];
}

export function lanesOf(leaders: Leader[], hyper: boolean): Lane[] {
  const own = leaders.find(({ trigger }) => trigger.mode === "hyper") ?? null;
  return [
    ...leaders.filter((leader) => leader !== own && leader.trigger.mode !== "hyper")
      .map((leader) => ({ id: leader.id, name: leaderName(leader), trigger: leader.trigger, leader, hyper: false })),
    ...(hyper ? [{ id: own?.id ?? NEW_HYPER, name: HYPER_LEADER_NAME, trigger: own?.trigger ?? { key: "Hyper", mode: "hyper" as const, holdMs: 0 }, leader: own, hyper: true }] : []),
  ];
}

export function laneAt(lanes: Lane[], id: string | null): Lane | null {
  return lanes.find((lane) => lane.id === id) ?? (id === NEW_HYPER ? lanes.find((lane) => lane.hyper) : undefined) ?? lanes[0] ?? null;
}

export function leadCap({ trigger, name }: Pick<Lane, "trigger" | "name">, platform: Platform): string {
  if (trigger.mode === "hyper") return "Hyper";
  return trigger.key ? keycapLabel(trigger.key, platform) : name;
}

export function writtenCut(lane: Lane, path: string[], platform: Platform): string {
  return [leadCap(lane, platform), ...path.map((key) => keyCap(key, platform))].join(" ");
}

export function spokenCut(lane: Lane, path: string[], platform: Platform): string {
  return [triggerPhrase(lane.trigger, platform), ...path.map((key) => keySpoken(key, platform))].join(" then ");
}

function samePath(a: readonly string[], b: readonly string[]): boolean {
  return a.length === b.length && a.every((key, index) => key === b[index]);
}

export function sameCut(a: Cut | null, b: Cut | null): boolean {
  return !!a && !!b && a.leaderId === b.leaderId && samePath(a.path, b.path);
}

export function idOf(item: MenuItem, platform: Platform): string {
  if (item.type === "submenu") return `menu:${item.key}`;
  if (item.type === "snippets") return "snippets";
  if (item.type === "snippet") return `snippet:${item.snippet}`;
  if (item.type === "bench") return `run:${item.run}`;
  if (item.type === "workspace") return `bench:${item.mode}:${item.profileId}`;
  const target = item.action.targets[platform];
  if (target.type === "unavailable") return `elsewhere:${stable(item.action.targets)}`;
  if (target.type !== "app") return `${target.type}:${stable(target)}`;
  const app = plainAppId(target.app);
  return `app:${stable(!target.folder && !target.args?.length ? app : { ...target, app })}`;
}

function detailOf(item: MenuItem, kind: Kind, platform: Platform): string {
  const does = KINDS.find((each) => each.kind === kind)?.name ?? "";
  if (item.type === "snippets") return "Finds and pastes text";
  if (item.type === "snippet") return snippetDetail(item);
  if (item.type !== "action") return "Bench";
  const target = item.action.targets[platform];
  if (target.type === "unavailable") return "Not set up here";
  if (target.type === "folder") return `Folder · ${target.path}`;
  if (target.type === "url") return `Website · ${target.url.replace(/^https?:\/\/(www\.)?|\/$/g, "")}`;
  if (target.type !== "app") return does;
  return target.folder ? `App · ${target.folder}` : target.args?.length ? `App · ${target.args.join(" ")}` : "Not installed here";
}

export function listThings(lanes: Lane[], installed: InstalledApp[], windows: OpenWindow[], profiles: Profile[], platform: Platform): Thing[] {
  const things = new Map<string, Thing>();
  for (const app of installed) {
    const sample = appItem("", app, platform);
    const id = idOf(sample, platform);
    things.set(id, { id, name: app.name, kind: "app", detail: "", open: hasOpenWindow(app, windows), sample, cuts: [], app });
  }
  const names = new Map(profiles.map((profile) => [profile.id, profile.name]));
  for (const { id: profileId, name } of profiles) {
    const sample: MenuItem = { type: "workspace", key: "", autoLabel: true, label: workspaceLabel("activate", name), profileId, mode: "activate" };
    const id = idOf(sample, platform);
    things.set(id, { id, name, kind: "launch", detail: "Bench", open: false, sample, cuts: [] });
  }
  const visit = (leaderId: string, items: MenuItem[], above: string[]) => {
    for (const item of items) {
      const path = [...above, item.key];
      if (item.type === "submenu") {
        visit(leaderId, item.items, path);
        continue;
      }
      const id = idOf(item, platform);
      const known = things.get(id);
      if (known?.cuts.length) known.cuts.push({ leaderId, path });
      else if (known) things.set(id, { ...known, sample: item, cuts: [{ leaderId, path }] });
      else {
        const kind = kindOf(item, platform);
        const bench = item.type === "workspace" && item.mode === "activate" ? names.get(item.profileId) : undefined;
        things.set(id, { id, name: bench ?? (labelOf(item).trim() || "Unnamed"), kind, detail: detailOf(item, kind, platform), open: false, sample: item, cuts: [{ leaderId, path }] });
      }
    }
  };
  for (const { leader } of lanes) if (leader) visit(leader.id, leader.items, []);
  const order = new Map(lanes.map((lane, index) => [lane.id, index]));
  for (const { cuts } of things.values()) cuts.sort((a, b) => order.get(a.leaderId)! - order.get(b.leaderId)! || a.path.length - b.path.length);
  return [...things.values()].sort((a, b) => a.name.localeCompare(b.name));
}

export const GROUPINGS = [
  { id: "none", name: "None" },
  { id: "open", name: "Open now" },
  { id: "shortcuts", name: "Shortcuts" },
  { id: "type", name: "Type" },
] as const;

export type Grouping = (typeof GROUPINGS)[number]["id"];

const GROUPING_KEY = "nimble.leaderCuts.shortcutsGroupBy";

export function rememberedGrouping(): Grouping {
  const kept = remembered(GROUPING_KEY);
  return GROUPINGS.find(({ id }) => id === kept)?.id ?? "none";
}

export function rememberGrouping(grouping: Grouping) {
  remember(GROUPING_KEY, grouping);
}

const TYPES: Partial<Record<Kind, string>> = { app: "Apps", url: "Websites", folder: "Folders", cmd: "Commands", snippet: "Snippets", snippets: "Snippets" };

export function sectionsOf(things: Thing[], grouping: Grouping): Section[] {
  const titleOf: Record<Grouping, (thing: Thing) => string> = {
    none: () => "",
    open: ({ open }) => (open ? "Open now" : "Not open"),
    shortcuts: ({ cuts }) => (cuts.length ? "With shortcuts" : "Without shortcuts"),
    type: ({ kind }) => TYPES[kind] ?? "Benches",
  };
  return ["", "Open now", "Not open", "With shortcuts", "Without shortcuts", ...new Set(Object.values(TYPES)), "Benches"]
    .map((title) => ({ title, things: things.filter((thing) => titleOf[grouping](thing) === title) }))
    .filter((section) => section.things.length > 0);
}

export function withTyped(found: Thing[], typed: Thing): Thing[] {
  const apps = found.filter((thing) => thing.app);
  const known = found.find(({ id }) => id === typed.id);
  return [...apps, known ?? typed, ...found.filter((thing) => !thing.app && thing !== known)];
}

export function searchThings(things: Thing[], query: string, lane: Lane | null): Thing[] {
  const wanted = query.trim().toLowerCase();
  const rank = (thing: Thing) => {
    const name = thing.name.toLowerCase();
    const words = name.split(/[^\p{L}\p{N}]+/u).filter(Boolean);
    if ([...wanted].length === 1 && thing.cuts.some((cut) => cut.leaderId === lane?.id && samePath(cut.path, [wanted]))) return 0;
    if (name.startsWith(wanted)) return 1;
    if (words.some((word) => word.startsWith(wanted)) || words.map((word) => [...word][0]).join("").startsWith(wanted)) return 2;
    if (name.includes(wanted) || thing.detail.toLowerCase().includes(wanted)) return 3;
    return thing.app && appMatches(thing.app, wanted) ? 3 : null;
  };
  return things.map((thing) => ({ thing, at: rank(thing) }))
    .filter((found): found is { thing: Thing; at: number } => found.at !== null)
    .sort((a, b) => a.at - b.at || Number(b.thing.open) - Number(a.thing.open))
    .map(({ thing }) => thing);
}

function typedTarget(text: string, platform: Platform): { kind: Kind; target: Target; label?: string } | null {
  const script = /^>\s*(\S.*)$/.exec(text)?.[1];
  if (script) return { kind: "cmd", target: { type: "command", command: newShellCommand(script) }, label: script };
  if (/^~([\\/]|$)/.test(text) || (platform === "windows" ? /^([a-z]:[\\/]|\\\\\S)/i : /^\/\S/).test(text)) return { kind: "folder", target: { type: "folder", path: text } };
  const local = /^localhost(:\d+)?([/?#]\S*)?$/i.test(text);
  const site = /^([\p{L}\p{N}-]+\.)+\p{L}{2,}(:\d+)?([/?#]\S*)?$/u.test(text);
  const url = local ? `http://${text}` : site ? `https://${text}` : /^([a-z][a-z0-9+.-]*:\/\/|mailto:)\S/i.test(text) ? text : null;
  return url && validUrl(url) ? { kind: "url", target: { type: "url", url } } : null;
}

export function typedThing(query: string, platform: Platform): Thing | null {
  const typed = typedTarget(query.trim(), platform);
  if (!typed) return null;
  const { kind, target, label } = typed;
  const name = label ?? targetLabel(target).replace(/^www\./, "");
  const blank = newItem(kind, "", platform, name);
  if (blank.type !== "action") return null;
  const sample: MenuItem = { ...blank, action: { ...blank.action, targets: { ...blank.action.targets, [platform]: target } } };
  const does = { url: "Add this website", folder: "Add this folder", cmd: "Add this command" }[kind as "url" | "folder" | "cmd"];
  return { id: idOf(sample, platform), name, kind, detail: does, open: false, sample, cuts: [] };
}

export function menuOf(lane: Lane, path: string[]): MenuItem[] {
  return itemsAt(lane.leader?.items ?? [], path) ?? [];
}

const chord = (lane: Lane, path: string[]) => lane.hyper && !path.length;

export function menuKey(lane: Lane, path: string[], key: string): string | null {
  return chord(lane, path) ? hyperKey(key) : key;
}

export function itemOn(lane: Lane, path: string[], key: string): MenuItem | undefined {
  return menuOf(lane, path).find((item) => (menuKey(lane, path, item.key) ?? item.key) === key);
}

export function suggestFor(name: string, taken: Iterable<string>): string | null {
  const initials = name.toLowerCase().split(/[^a-z0-9]+/).filter(Boolean).map((word) => word[0]).join("");
  const key = suggestKey(initials + name, [...taken, ..."0123456789"]);
  return key && LETTERS.includes(key) ? key : null;
}

export function takenKeys(lane: Lane, path: string[]): string[] {
  return menuOf(lane, path).map((item) => menuKey(lane, path, item.key) ?? item.key);
}

export function spareFor(lane: Lane, path: string[], key: string, from: Cut | null): string | null {
  const there = itemOn(lane, path, key);
  if (!there) return null;
  if (from && from.leaderId === lane.id && samePath(from.path.slice(0, -1), path)) return from.path[from.path.length - 1];
  return suggestFor(labelOf(there), takenKeys(lane, path));
}

const withItems = (leaders: Leader[], id: string, change: (items: MenuItem[]) => MenuItem[]) =>
  leaders.map((leader) => (leader.id === id ? { ...leader, items: change(leader.items) } : leader));

export function assignKey(leaders: Leader[], lane: Lane, path: string[], key: string, sample: MenuItem, { from = null, spare = null }: { from?: Cut | null; spare?: string | null } = {}): Leader[] {
  const leader = lane.leader ?? newLeader(HYPER_LEADER_NAME, { key: "Hyper", mode: "hyper" });
  const there = itemOn(lane, path, key);
  const source = from ? leaders.find(({ id }) => id === from.leaderId) : undefined;
  const own = from && source ? itemAt(source.items, from.path) : undefined;
  const item = own ? { ...own, key } : pasted(sample, key);
  const stays = !!own && from?.leaderId === leader.id && samePath(from.path.slice(0, -1), path);
  let next = lane.leader ? leaders : [...leaders, leader];
  if (own && from && !stays) next = withItems(next, from.leaderId, (items) => removeAt(items, from.path)[0]);
  return withItems(next, leader.id, (items) => {
    const level = (itemsAt(items, path) ?? []).flatMap((each) => {
      if (each === own) return [item];
      if (each !== there) return [each];
      return spare ? [{ ...each, key: spare }] : [];
    });
    return replaceAt(items, path, stays ? level : [...level, item]);
  });
}

export function removeCut(leaders: Leader[], cut: Cut): Leader[] {
  return withItems(leaders, cut.leaderId, (items) => removeAt(items, cut.path)[0]);
}

export function openOn(leaders: Leader[], cuts: Cut[], workspace: string | undefined): Leader[] {
  return cuts.reduce((next, cut) => withItems(next, cut.leaderId, (items) => {
    const parent = cut.path.slice(0, -1);
    const wanted = itemAt(items, cut.path);
    return replaceAt(items, parent, (itemsAt(items, parent) ?? []).map((item) => {
      if (item !== wanted || item.type !== "action") return item;
      const { opensOn: _before, ...rest } = item;
      void _before;
      return workspace ? { ...rest, opensOn: workspace } : rest;
    }));
  }), leaders);
}

export function newClash(before: Leader[], after: Leader[]): boolean {
  const old = conflicts(before);
  return [...conflicts(after)].some((id) => !old.has(id));
}

const HYPER_ROOT_KEYS = [..."abcdefghijklmnopqrstuvwxyz0123456789;=,-./`[\\]'", ...MENU_KEY_NAMES];

export function hyperPressed(event: Pick<KeyboardEvent, "code" | "key" | "keyCode">, platform: Platform): string | null {
  const code = registeredCode(event, platform);
  if (!code) return null;
  return HYPER_ROOT_KEYS.find((key) => cutPlace(hyperShortcutKey(key) ?? "") === code) ?? null;
}
