import type { Platform } from "../runtime/types";
import { cutOf, freeKeyFor, insertAt, suggestedKeyFor } from "./keymap";
import { itemPaths } from "./triggers";
import type { Leader, MenuItem } from "./types";

export type CutToAdd = { kind: "snippets" } | { kind: "snippet"; snippet: string };

export interface PlacedCut {
  leaders: Leader[] | null;
  leaderId: string;
  path: string[];
}

function does(item: MenuItem, cut: CutToAdd): boolean {
  return item.type === cut.kind && (item.type !== "snippet" || cut.kind !== "snippet" || item.snippet === cut.snippet);
}

export function placeCut(leaders: Leader[], cut: CutToAdd, platform: Platform, makeLeader: () => Leader): PlacedCut | null {
  const existing = itemPaths(leaders, (item) => does(item, cut))[0];
  if (existing) return { leaders: null, leaderId: existing.leader.id, path: existing.keys };
  const known = leaders.find(({ trigger }) => trigger.mode !== "hyper");
  const leader = known ?? makeLeader();
  const key = cut.kind === "snippet" ? freeKeyFor(leader.items, cut.snippet) : suggestedKeyFor(leader.items, cut.kind);
  if (!key) return null;
  const next = { ...leader, items: insertAt(leader.items, [], cutOf(cut, key, platform)) };
  return { leaders: known ? leaders.map((each) => (each === known ? next : each)) : [next, ...leaders], leaderId: leader.id, path: [key] };
}
