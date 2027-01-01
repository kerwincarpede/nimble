import { PLATFORMS, PLATFORM_NAMES, targetProblem, type Action, type AppId, type Platform, type Target } from "../runtime/types";
import type { IconName } from "../app/icons";
import type { GlyphShape, Profile } from "./api";
import { layoutProblem, profileHasLayoutForPlatform, pruneLayoutsForRemovedItem, sameSavedSetup } from "./layouts";

export const GLYPHS: { shape: GlyphShape; name: string }[] = [
  { shape: "ring", name: "Ring" },
  { shape: "square", name: "Square" },
  { shape: "tri", name: "Triangle" },
  { shape: "diamond", name: "Diamond" },
  { shape: "bars", name: "Lines" },
  { shape: "cross", name: "Cross" },
];

export const COLOURS = ["Slate", "Teal", "Moss", "Ochre", "Brick", "Heather"];

export function plural(count: number, word: string, many = `${word}s`): string {
  return `${count} ${count === 1 ? word : many}`;
}

export function colourOf(profile: Pick<Profile, "id" | "color">): number {
  if (profile.color && profile.color >= 1 && profile.color <= 6) return profile.color;
  let hash = 0;
  for (const char of profile.id) hash = (hash * 31 + char.charCodeAt(0)) >>> 0;
  return (hash % 6) + 1;
}

export function glyphOf(profile: Pick<Profile, "glyph">): GlyphShape {
  return GLYPHS.some(({ shape }) => shape === profile.glyph) ? (profile.glyph as GlyphShape) : "ring";
}

export function itemType(item: Action, platform: Platform): Exclude<Target["type"], "unavailable"> | null {
  const target = item.targets[platform];
  return target.type === "unavailable" ? null : target.type;
}

export function appIdText(app: AppId): string {
  return app.kind === "exe" ? app.path : app.id;
}

export function targetSummary(target: Target): string {
  switch (target.type) {
    case "unavailable":
      return "";
    case "app":
      return appIdText(target.app);
    case "folder":
      return target.path;
    case "url":
      return target.url;
    case "urls":
      return target.urls.join("  ·  ");
    case "command": {
      const command = target.command;
      const text = command.mode === "shell" ? command.script.split("\n")[0] : [command.program, ...command.args].join(" ");
      return command.cwd ? `${text}  ·  in ${command.cwd}` : text;
    }
  }
}

export function metaLine(profile: Profile, platform: Platform, wayland: boolean): string {
  const setups = (profile.layouts ?? []).filter((layout) => layout.platform === platform).length;
  const windows = platform === "linux" && wayland
    ? (profile.waylandCommand ? "Wayland command" : "")
    : setups ? plural(setups, "display setup") : "no layout";
  return [plural(profile.items.length, "thing"), windows].filter(Boolean).join(" · ");
}

export function canRearrange(profile: Profile, platform: Platform, wayland: boolean): boolean {
  return profileHasLayoutForPlatform(profile, platform, wayland);
}

export const TARGET_ICONS: Record<Exclude<Target["type"], "unavailable" | "app">, IconName> = { folder: "folder", url: "url", urls: "url", command: "cmd" };

export const KIND_NAMES: Record<Target["type"], string> = {
  app: "App",
  folder: "Folder",
  url: "Website",
  urls: "Websites",
  command: "Command",
  unavailable: "Not set up here",
};

export function nth(count: number): string {
  const teen = count % 100 >= 11 && count % 100 <= 13;
  return `${count}${(!teen && ["th", "st", "nd", "rd"][count % 10]) || "th"}`;
}

export function canRerunOnSwitch(target: Target): boolean {
  return target.type === "folder" || target.type === "url" || target.type === "urls" || target.type === "command";
}

export function profileProblem(profile: Profile): string | null {
  if (!profile.name.trim()) return "Give the Bench a name.";
  if (profile.landingDesk !== undefined && profile.landingDesk !== null && !profile.landingDesk.trim()) {
    return "Choose a landing Workspace, or leave it unset.";
  }
  if (new Set(profile.disabledItems).size !== (profile.disabledItems?.length ?? 0)) return "List each disabled item at most once.";
  if (profile.disabledItems?.some((id) => !profile.items.some((item) => item.id === id))) return "Each disabled item must belong to this Bench.";
  const rerun = new Set<string>();
  for (const id of profile.rerunOnSwitch ?? []) {
    if (rerun.has(id)) return "List each rerun item at most once.";
    rerun.add(id);
    const item = profile.items.find((entry) => entry.id === id);
    if (!item) return "Each rerun item must belong to this Bench.";
    if (!PLATFORMS.some((platform) => canRerunOnSwitch(item.targets[platform]))) return "Only folders, websites and commands can rerun on switch.";
  }
  for (const item of profile.items) {
    if (!item.label.trim()) return "Give each thing a name.";
    for (const platform of PLATFORMS) {
      const issue = targetProblem(item.targets[platform], platform);
      if (issue) return `${item.label} on ${PLATFORM_NAMES[platform]}: ${issue}`;
    }
  }
  return layoutProblem(profile);
}

export function duplicateName(profiles: Profile[], name: string, exceptId?: string): boolean {
  const wanted = name.trim().toLowerCase();
  return !!wanted && profiles.some(({ id, name: other }) => id !== exceptId && other.trim().toLowerCase() === wanted);
}

export function uniqueName(profiles: Profile[], name: string): string {
  if (!duplicateName(profiles, name)) return name;
  for (let n = 2; ; n += 1) {
    const candidate = `${name} ${n}`;
    if (!duplicateName(profiles, candidate)) return candidate;
  }
}

export function removeProfileItem(profile: Profile, itemId: string): Profile {
  const rerun = profile.rerunOnSwitch?.filter((id) => id !== itemId);
  return {
    ...profile,
    items: profile.items.filter(({ id }) => id !== itemId),
    layouts: pruneLayoutsForRemovedItem(profile.layouts ?? [], itemId),
    ...(profile.rerunOnSwitch !== undefined ? { rerunOnSwitch: rerun } : {}),
    ...(profile.disabledItems !== undefined ? { disabledItems: profile.disabledItems.filter((id) => id !== itemId) } : {}),
  };
}

export function restoreProfileItem(current: Profile, previous: Profile, item: Action): Profile {
  if (current.items.some(({ id }) => id === item.id)) return current;
  const index = previous.items.findIndex(({ id }) => id === item.id);
  const items = [...current.items];
  items.splice(index, 0, item);
  const layouts = current.layouts?.map((layout) => {
    const old = previous.layouts?.find((other) => sameSavedSetup(layout, other));
    const restored = old?.placements.filter((placement) => placement.itemId === item.id);
    return restored?.length ? { ...layout, placements: [...layout.placements, ...restored] } : layout;
  });
  const placed = { ...current, items, layouts };
  const restored = previous.disabledItems?.includes(item.id) ? setItemEnabled(placed, item.id, false) : placed;
  return previous.rerunOnSwitch?.includes(item.id) ? toggleProfileRerun(restored, item.id, true) : restored;
}

export function setItemEnabled(profile: Profile, itemId: string, enabled: boolean): Profile {
  const others = (profile.disabledItems ?? []).filter((id) => id !== itemId);
  return { ...profile, disabledItems: enabled ? others : [...others, itemId] };
}

export function isOff(profile: Profile, itemId: string): boolean {
  return profile.disabledItems?.includes(itemId) ?? false;
}

export function enabledProfile(profile: Profile): Profile {
  if (!profile.disabledItems?.length) return profile;
  return {
    ...profile,
    items: profile.items.filter(({ id }) => !isOff(profile, id)),
    layouts: profile.layouts?.map((layout) => ({ ...layout, placements: layout.placements.filter(({ itemId }) => !isOff(profile, itemId)) })),
  };
}

export function thingsText(profile: Profile): string {
  const off = profile.items.filter(({ id }) => isOff(profile, id)).length;
  return `${plural(profile.items.length, "thing")}${off ? ` · ${off} off` : ""}`;
}

export function toggleProfileRerun(profile: Profile, itemId: string, enabled: boolean): Profile {
  const current = profile.rerunOnSwitch ?? [];
  const rerunOnSwitch = enabled
    ? (current.includes(itemId) ? current : [...current, itemId])
    : current.filter((id) => id !== itemId);
  return { ...profile, rerunOnSwitch };
}

export function duplicateProfile(profile: Profile, profiles: Profile[]): Profile {
  const ids = new Map(profile.items.map((item) => [item.id, crypto.randomUUID()]));
  return {
    ...profile,
    id: crypto.randomUUID(),
    name: uniqueName(profiles, profile.name),
    items: profile.items.map((item) => ({ ...item, id: ids.get(item.id) ?? crypto.randomUUID() })),
    layouts: (profile.layouts ?? []).map((layout) => ({
      ...layout,
      placements: layout.placements.map((placement) => ({
        ...placement,
        id: crypto.randomUUID(),
        itemId: ids.get(placement.itemId) ?? placement.itemId,
      })),
    })),
    ...(profile.rerunOnSwitch !== undefined ? { rerunOnSwitch: profile.rerunOnSwitch.map((id) => ids.get(id) ?? id) } : {}),
    ...(profile.disabledItems !== undefined ? { disabledItems: profile.disabledItems.map((id) => ids.get(id) ?? id) } : {}),
  };
}

export function moveItem<T>(items: T[], from: number, to: number): T[] {
  if (from === to || from < 0 || to < 0 || from >= items.length || to >= items.length) return items;
  const next = [...items];
  const [moved] = next.splice(from, 1);
  next.splice(to, 0, moved);
  return next;
}

/** Saves a new item order. The moved item's places follow it, because their order is the order its windows get in a Workspace. */
export function reorderItems(profile: Profile, items: Action[]): Profile {
  const ids = items.map(({ id }) => id);
  const moved = profile.items.map(({ id }) => id).find((id, _, before) =>
    before.filter((other) => other !== id).join() === ids.filter((other) => other !== id).join() && before.indexOf(id) !== ids.indexOf(id));
  if (!moved || !profile.layouts) return { ...profile, items };
  const earlier = new Set(ids.slice(0, ids.indexOf(moved)));
  return { ...profile, items, layouts: profile.layouts.map((layout) => {
    const own = layout.placements.filter(({ itemId }) => itemId === moved);
    if (!own.length) return layout;
    const placements = layout.placements.filter(({ itemId }) => itemId !== moved);
    const at = placements.reduce((last, { itemId }, index) => earlier.has(itemId) ? index + 1 : last, 0);
    placements.splice(at, 0, ...own);
    return { ...layout, placements };
  }) };
}

export function appsOf(items: Action[], platform: Platform): { app: AppId; args?: string[] }[] {
  return items.flatMap((item) => {
    const target = item.targets[platform];
    return target.type === "app" && !target.folder ? [{ app: target.app, ...(target.args ? { args: target.args } : {}) }] : [];
  });
}

export type AddKind = "app" | "folder" | "url" | "command";

export function addKinds(manager: string): { kind: AddKind; label: string; text: string; icon: IconName }[] {
  return [
    { kind: "app", label: "App", text: "Choose from your apps", icon: "app" },
    { kind: "folder", label: "Folder", text: `Opens in ${manager}`, icon: "folder" },
    { kind: "url", label: "Website", text: "Any address, including raycast:// links", icon: "url" },
    { kind: "command", label: "Command", text: "Runs a script or program", icon: "cmd" },
  ];
}
