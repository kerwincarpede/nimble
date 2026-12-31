import type { Leader, LeaderStatus, MenuItem } from "../leader/types";

export interface PasteRoute {
  leader: Leader;
  keys: string[];
}

function ways(items: MenuItem[], wanted: (item: MenuItem) => boolean, above: string[] = []): string[][] {
  return items.flatMap((item) => {
    const keys = [...above, item.key];
    if (wanted(item)) return [keys];
    return item.type === "submenu" ? ways(item.items, wanted, keys) : [];
  });
}

function works({ id, trigger }: Leader, status: LeaderStatus | null): boolean {
  if (trigger.mode === "hyper") return status?.hyper?.enabled !== false;
  return !!trigger.key && !status?.refused?.includes(id);
}

function shortest(leaders: Leader[], status: LeaderStatus | null, wanted: (item: MenuItem) => boolean): PasteRoute | null {
  return leaders
    .filter((leader) => works(leader, status))
    .flatMap((leader) => ways(leader.items, wanted).map((keys) => ({ leader, keys })))
    .sort((one, other) => one.keys.length - other.keys.length)[0] ?? null;
}

export function routeToSnippets(leaders: Leader[], status: LeaderStatus | null): PasteRoute | null {
  return shortest(leaders, status, (item) => item.type === "snippets");
}

export function routeToSnippet(leaders: Leader[], status: LeaderStatus | null, name: string): PasteRoute | null {
  return shortest(leaders, status, (item) => item.type === "snippet" && item.snippet === name);
}
