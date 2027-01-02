import type { TilingSettings } from "../live-workspaces/tiling";
import type { LeaderConfig, MenuItem } from "./types";

export interface RemovedCut {
  leader: string | null;
  menu: string[];
  at: number;
  cut: MenuItem;
}

export type SnippetChange =
  | { kind: "renamed"; from: string; to: string }
  | { kind: "removed"; name: string }
  | { kind: "restored"; name: string; cuts: RemovedCut[] };

function renamed(items: MenuItem[], from: string, to: string): MenuItem[] {
  const next = items.map((item) => {
    if (item.type === "submenu") {
      const inside = renamed(item.items, from, to);
      return inside === item.items ? item : { ...item, items: inside };
    }
    if (item.type !== "snippet" || item.snippet !== from) return item;
    return { ...item, snippet: to, label: item.label === from && item.autoLabel !== false ? to : item.label };
  });
  return next.some((item, index) => item !== items[index]) ? next : items;
}

function without(items: MenuItem[], name: string): MenuItem[] {
  const next = items.filter((item) => item.type !== "snippet" || item.snippet !== name).map((item) => {
    if (item.type !== "submenu") return item;
    const inside = without(item.items, name);
    return inside === item.items ? item : { ...item, items: inside };
  });
  return next.length !== items.length || next.some((item, index) => item !== items[index]) ? next : items;
}

function withCut(items: MenuItem[], menu: string[], at: number, cut: MenuItem): MenuItem[] {
  const [key, ...deeper] = menu;
  if (key === undefined) {
    return items.some((item) => item.key === cut.key) ? items : [...items.slice(0, at), cut, ...items.slice(at)];
  }
  return items.map((item) => (item.type === "submenu" && item.key === key ? { ...item, items: withCut(item.items, deeper, at, cut) } : item));
}

function follow(items: MenuItem[], change: SnippetChange, leader: string | null): MenuItem[] {
  switch (change.kind) {
    case "renamed":
      return renamed(items, change.from, change.to);
    case "removed":
      return without(items, change.name);
    case "restored":
      return change.cuts.filter((removed) => removed.leader === leader)
        .reduce((into, { menu, at, cut }) => withCut(into, menu, at, cut), items);
  }
}

export function leadersAfter(config: LeaderConfig, change: SnippetChange): LeaderConfig {
  const leaders = config.leaders.map((leader) => {
    const items = follow(leader.items, change, leader.id);
    return items === leader.items ? leader : { ...leader, items };
  });
  return leaders.some((leader, index) => leader !== config.leaders[index]) ? { ...config, leaders } : config;
}

export function tilingAfter(settings: TilingSettings, change: SnippetChange): TilingSettings {
  const layer = settings.shortcuts?.workspaceLayer;
  if (!layer?.items) return settings;
  const items = follow(layer.items, change, null);
  return items === layer.items ? settings : { ...settings, shortcuts: { ...settings.shortcuts, workspaceLayer: { ...layer, items } } };
}

export interface DeletedFrom<T> {
  name: string;
  before: T;
  after: T;
}

export function draftAfter<T>(draft: T, change: SnippetChange, apply: (draft: T, change: SnippetChange) => T, deleted: { current: DeletedFrom<T> | null }): T {
  const last = deleted.current;
  if (change.kind === "restored" && last?.name === change.name && last.after === draft) return last.before;
  const after = apply(draft, change);
  if (change.kind === "removed") deleted.current = { name: change.name, before: draft, after };
  return after;
}
