import { targetProblem, type Action, type AppId, type Platform } from "../runtime/types";
import { workspaceName, workspaceRef } from "../live-workspaces/keyBindings";
import type { DisplayRect, Displays, OpenWindow, OpenWindows, Placement, PreferredDisplay, Profile, RelativeRect, SavedLayout, WorkspaceDisplay, WorkspaceLayoutChoice } from "./api";
import { EXCLUDED_LABEL } from "./rules";

export interface LayoutPreset {
  name: string;
  rect: RelativeRect;
}

export const LAYOUT_PRESETS: LayoutPreset[] = [
  { name: "Full", rect: { x: 0, y: 0, width: 100, height: 100 } },
  { name: "Left half", rect: { x: 0, y: 0, width: 50, height: 100 } },
  { name: "Right half", rect: { x: 50, y: 0, width: 50, height: 100 } },
  { name: "Left two-thirds", rect: { x: 0, y: 0, width: 67, height: 100 } },
  { name: "Right third", rect: { x: 67, y: 0, width: 33, height: 100 } },
  { name: "Top half", rect: { x: 0, y: 0, width: 100, height: 50 } },
  { name: "Left third", rect: { x: 0, y: 0, width: 33, height: 100 } },
  { name: "Right two-thirds", rect: { x: 33, y: 0, width: 67, height: 100 } },
  { name: "Bottom half", rect: { x: 0, y: 50, width: 100, height: 50 } },
  { name: "Centre third", rect: { x: 33, y: 0, width: 34, height: 100 } },
  { name: "Top-left quarter", rect: { x: 0, y: 0, width: 50, height: 50 } },
  { name: "Top-right quarter", rect: { x: 50, y: 0, width: 50, height: 50 } },
  { name: "Bottom-left quarter", rect: { x: 0, y: 50, width: 50, height: 50 } },
  { name: "Bottom-right quarter", rect: { x: 50, y: 50, width: 50, height: 50 } },
];

export function presetOf(rect: RelativeRect): LayoutPreset | undefined {
  return LAYOUT_PRESETS.find(({ rect: r }) => r.x === rect.x && r.y === rect.y && r.width === rect.width && r.height === rect.height);
}

export function clampRect(rect: RelativeRect): RelativeRect {
  const round = (value: number) => (Number.isFinite(value) ? Math.round(value) : 0);
  const width = Math.min(100, Math.max(1, round(rect.width)));
  const height = Math.min(100, Math.max(1, round(rect.height)));
  const x = Math.min(100 - width, Math.max(0, round(rect.x)));
  const y = Math.min(100 - height, Math.max(0, round(rect.y)));
  return { x, y, width, height };
}

export function updateRectField(
  rect: RelativeRect,
  field: keyof RelativeRect,
  rawValue: number,
): RelativeRect {
  const value = Number.isFinite(rawValue) ? Math.round(rawValue) : 0;
  if (field === "x") {
    const x = Math.min(99, Math.max(0, value));
    const width = Math.min(rect.width, 100 - x);
    return clampRect({ ...rect, x, width });
  }
  if (field === "y") {
    const y = Math.min(99, Math.max(0, value));
    const height = Math.min(rect.height, 100 - y);
    return clampRect({ ...rect, y, height });
  }
  return clampRect({ ...rect, [field]: value });
}

export function sameTopology(left: string[], right: string[]): boolean {
  const a = new Set(left.map((id) => id.trim()).filter(Boolean));
  const b = new Set(right.map((id) => id.trim()).filter(Boolean));
  if (a.size !== b.size) return false;
  for (const id of a) {
    if (!b.has(id)) return false;
  }
  return true;
}

const GENERIC_DISPLAY_NAMES = new Set([
  "", "unknown display", "unknown monitor", "generic pnp monitor", "generic non-pnp monitor",
  "generic monitor", "plug and play monitor", "built-in display", "built-in retina display", "color lcd", "colour lcd",
  "generic display", "virtual display", "digital display", "internal display",
]);
const CONNECTOR_NAME = /^(displayport|hdmi-a|hdmi-b|hdmi|dvi-d|dvi-i|dvi-a|dvi|edp|dp|vga|lvds|dsi|usb-c|virtual|display|monitor|unknown|screen|default|xwayland|none|dummy|svideo|composite|component|tv|vbox)(?:[- ]?\d+(?:-\d+)*)?$/;

export function realDisplayName(name: string | undefined): string | undefined {
  const trimmed = name?.trim() ?? "";
  const key = monitorNameKey(trimmed);
  if (GENERIC_DISPLAY_NAMES.has(key) || CONNECTOR_NAME.test(key) || key.startsWith("\\\\.\\display") || key.startsWith("\\\\?\\")) return undefined;
  return trimmed;
}

function monitorNameKey(name: string): string {
  return name.replace(/[A-Z]/g, (letter) => letter.toLowerCase());
}

export function matchSetupDisplays(layout: Pick<SavedLayout, "displays" | "displayNames">, connected: WorkspaceDisplay[]): Map<string, WorkspaceDisplay> {
  const saved = new Set(layout.displays);
  const liveById = new Map(connected.map((display) => [display.id, display]));
  const result = new Map<string, WorkspaceDisplay>();
  for (const id of saved) {
    const exact = liveById.get(id);
    if (exact) {
      result.set(id, exact);
      continue;
    }
    const name = realDisplayName(savedDisplayName(layout, id));
    if (!name) continue;
    const sameName = (value: string | undefined) => {
      const real = realDisplayName(value);
      return real !== undefined && monitorNameKey(real) === monitorNameKey(name);
    };
    const matches = connected.filter((display) => sameName(display.name));
    if (matches.length === 1 && !saved.has(matches[0].id)
      && layout.displays.filter((savedId) => sameName(savedDisplayName(layout, savedId))).length === 1) {
      result.set(id, matches[0]);
    }
  }
  return result;
}

type SetupDisplays = Pick<SavedLayout, "displays" | "displayNames" | "displayWorkAreas">;

enum SetupGeometry {
  Same,
  Unknown,
  Different,
}

function validWorkArea(area: DisplayRect | undefined): area is DisplayRect {
  return !!area && area.width > 0 && area.height > 0
    && [area.x, area.y, area.width, area.height].every((value) => Number.isInteger(value) && value >= -2147483648 && value <= 2147483647);
}

export function savedWorkArea(layout: SetupDisplays, id: string): DisplayRect | undefined {
  const areas = layout.displayWorkAreas;
  const area = areas && Object.prototype.hasOwnProperty.call(areas, id) ? areas[id] : undefined;
  return validWorkArea(area) ? area : undefined;
}

function compareGeometry(left: (DisplayRect | undefined)[], right: (DisplayRect | undefined)[]): SetupGeometry {
  if (!left.length || left.length !== right.length || !left.every(validWorkArea) || !right.every(validWorkArea)) return SetupGeometry.Unknown;
  const dx = left[0].x - right[0].x;
  const dy = left[0].y - right[0].y;
  return left.every((area, index) => {
    const other = right[index];
    return area.width === other.width && area.height === other.height
      && area.x - other.x === dx && area.y - other.y === dy;
  }) ? SetupGeometry.Same : SetupGeometry.Different;
}

function setupGeometry(layout: SetupDisplays, matched: Map<string, WorkspaceDisplay>, connected: number): SetupGeometry {
  if (matched.size !== connected || layout.displays.length !== connected) return SetupGeometry.Unknown;
  return compareGeometry(
    layout.displays.map((id) => savedWorkArea(layout, id)),
    layout.displays.map((id) => matched.get(id)?.workArea),
  );
}

export function sameSavedSetup(left: SavedLayout, right: SavedLayout): boolean {
  if (left.platform !== right.platform || !sameTopology(left.displays, right.displays)) return false;
  if (!Object.keys(left.displayWorkAreas ?? {}).length && !Object.keys(right.displayWorkAreas ?? {}).length) return true;
  return compareGeometry(left.displays.map((id) => savedWorkArea(left, id)), left.displays.map((id) => savedWorkArea(right, id))) === SetupGeometry.Same;
}

export function currentSetupMatches(layout: SavedLayout, connected: WorkspaceDisplay[]): boolean {
  return sameTopology(layout.displays, connected.map(({ id }) => id))
    && setupGeometry(layout, matchSetupDisplays(layout, connected), connected.length) !== SetupGeometry.Different;
}

export function setupGeometryLabel(layout: SavedLayout): string {
  const areas = layout.displays.map((id) => savedWorkArea(layout, id));
  if (!areas.length || !areas.every(validWorkArea)) return "Display positions not saved";
  const left = Math.min(...areas.map(({ x }) => x));
  const top = Math.min(...areas.map(({ y }) => y));
  return areas.map(({ x, y, width, height }) => `${width} × ${height} at ${x - left}, ${y - top}`).join(" · ");
}

export function closestSetup(layouts: SavedLayout[], connected: WorkspaceDisplay[]): number | null {
  const liveIds = new Set(connected.map(({ id }) => id));
  const ranked = layouts.map((layout, index) => {
    const matched = matchSetupDisplays(layout, connected);
    return {
      index,
      distance: liveIds.size + new Set(layout.displays).size - 2 * matched.size,
      exactIds: layout.displays.filter((id) => liveIds.has(id)).length,
      geometry: setupGeometry(layout, matched, liveIds.size),
    };
  }).sort((left, right) => left.distance - right.distance || right.exactIds - left.exactIds || left.geometry - right.geometry);
  const [first, second] = ranked;
  return first && (first.distance !== second?.distance || first.exactIds !== second?.exactIds || first.geometry !== second?.geometry) ? first.index : null;
}

export function preferredDisplays(placement: Placement | undefined): PreferredDisplay[] {
  if (placement?.preferredDisplays?.length) return placement.preferredDisplays;
  return placement?.displayId ? [{ id: placement.displayId }] : [];
}

export function displayPreference(id: string, name: string | undefined): PreferredDisplay {
  const model = realDisplayName(name);
  return model && model !== id ? { name: model, id } : { id };
}

export function sameDisplayPreference(left: PreferredDisplay, right: PreferredDisplay): boolean {
  if (left.name && right.name) {
    return monitorNameKey(left.name) === monitorNameKey(right.name) && left.id === right.id;
  }
  return !!left.id && left.id === right.id;
}

export function resolvePreferredDisplay<T extends { id: string; name: string }>(preference: PreferredDisplay, displays: T[]): T | undefined {
  const byId = displays.find((display) => display.id === preference.id);
  const name = realDisplayName(preference.name);
  if (!name) return byId;
  const matchesName = (value: string) => {
    const model = realDisplayName(value);
    return model !== undefined && monitorNameKey(model) === monitorNameKey(name);
  };
  const matching = displays.filter((display) => matchesName(display.name));
  if (matching.length === 1) return matching[0];
  return byId && (matchesName(byId.name) || !realDisplayName(byId.name)) ? byId : undefined;
}

export function previewWindows(layout: SavedLayout, live: WorkspaceDisplay[]) {
  const matched = matchSetupDisplays(layout, live);
  const screens = layout.displays.map((id) => ({ id, name: matched.get(id)?.name ?? savedDisplayName(layout, id) ?? id }));
  const aliases = new Map([...matched].map(([savedId, display]) => [display.id, savedId]));
  return (placement: Placement): { id?: string; fallback: boolean } => {
    for (const preference of preferredDisplays(placement)) {
      const id = preference.id ? aliases.get(preference.id) ?? preference.id : undefined;
      const match = resolvePreferredDisplay({ ...preference, id }, screens);
      if (match) return { id: match.id, fallback: false };
    }
    const saved = placement.displayId && layout.displays.includes(placement.displayId) ? placement.displayId : null;
    return { id: saved ?? layout.displays[0], fallback: true };
  };
}

function promoteDisplay(placement: Placement | undefined, anchor: string, display: { id: string; name: string }): Pick<Placement, "displayId" | "preferredDisplays"> {
  const chosen = displayPreference(display.id, display.name);
  const nameKey = chosen.name && monitorNameKey(chosen.name);
  const alternatives = preferredDisplays(placement).filter(({ id, name }) => {
    const sameName = (name && monitorNameKey(name)) === nameKey;
    if (id === chosen.id && (sameName || !placement?.preferredDisplays?.length)) return false;
    return !(anchor !== chosen.id && id === anchor && nameKey && sameName);
  });
  return { displayId: anchor, preferredDisplays: [chosen, ...alternatives] };
}

export function chooseSetupDisplay(layout: SavedLayout, live: WorkspaceDisplay[], id: string, placement?: Placement): Pick<Placement, "displayId" | "preferredDisplays"> {
  const matched = matchSetupDisplays(layout, live);
  const display = matched.get(id) ?? { id, name: savedDisplayName(layout, id) ?? id };
  return promoteDisplay(placement, id, display);
}

function captureSetupIndex(layouts: SavedLayout[], platform: Platform, displays: WorkspaceDisplay[]): number {
  const liveIds = displays.map(({ id }) => id);
  const complete = displays.length > 0 && displays.every(({ workArea }) => validWorkArea(workArea));
  const available = layouts.map((layout, index) => ({ layout, index }))
    .filter(({ layout }) => layout.platform === platform && layout.displays.length === displays.length);
  const candidates = available.filter(({ layout }) => complete
    ? setupGeometry(layout, matchSetupDisplays(layout, displays), displays.length) === SetupGeometry.Same
    : sameTopology(layout.displays, liveIds));
  const selected = closestSetup(candidates.map(({ layout }) => layout), displays);
  return selected === null ? -1 : candidates[selected].index;
}

export function savedDisplayName(layout: Pick<SavedLayout, "displayNames">, id: string): string | undefined {
  return layout.displayNames && Object.prototype.hasOwnProperty.call(layout.displayNames, id) ? layout.displayNames[id] : undefined;
}

export function displayLabel(
  id: string,
  layout: Pick<SavedLayout, "displayNames">,
  liveDisplays: WorkspaceDisplay[],
): string {
  const live = liveDisplays.find((display) => display.id === id);
  const saved = savedDisplayName(layout, id);
  return live?.name || saved?.trim() || id;
}

export function layoutTopologyLabel(layout: SavedLayout, liveDisplays: WorkspaceDisplay[]): string {
  if (layout.displays.length === 0) return "Empty setup";
  const matched = matchSetupDisplays(layout, liveDisplays);
  return layout.displays.map((id) => matched.get(id)?.name || displayLabel(id, layout, liveDisplays)).join(" + ");
}

export function appItemsForPlatform(profile: Profile, platform: Platform): Action[] {
  return profile.items.filter((item) => item.targets[platform].type === "app");
}

function normalizeDesktopId(id: string): string {
  return id.endsWith(".desktop") ? id.slice(0, -".desktop".length) : id;
}

function programKey(path: string): string {
  return path.replace(/\//g, "\\").toLowerCase().replace(/\\app-\d[^\\]*(\\[^\\]+)$/, "\\app-*$1");
}

export function plainAppId(app: AppId): AppId {
  switch (app.kind) {
    case "desktopId":
      return { kind: "desktopId", id: normalizeDesktopId(app.id) };
    case "exe":
      return { kind: "exe", path: programKey(app.path) };
    default:
      return app;
  }
}

export function sameAppIdentity(left: AppId, right: AppId): boolean {
  if (left.kind !== right.kind) return false;
  switch (left.kind) {
    case "desktopId":
      return right.kind === "desktopId" && normalizeDesktopId(left.id) === normalizeDesktopId(right.id);
    case "exe":
      return right.kind === "exe" && programKey(left.path) === programKey(right.path);
    case "bundleId":
    case "aumid":
      return right.kind === left.kind && left.id === right.id;
  }
}

export function folderName(folder: string): string {
  return folder.replace(/[\\/]+$/, "").split(/[\\/]/).pop() ?? "";
}

export function namesFolder(title: string, folder: string): boolean {
  const plain = (text: string) => text.normalize("NFC").toLowerCase().replace(/ [—–] /g, " - ");
  const name = plain(folderName(folder));
  const shown = plain(title.trim());
  const padded = ` - ${shown} - `;
  return !!name && ([" - ", "/", "\\"].some((before) => padded.includes(`${before}${name} - `)) || listsFolder(shown, name));
}

// Sublime Text lists a window's folders in brackets before its own name: "main.rs (site, docs) - Sublime Text".
function listsFolder(title: string, name: string): boolean {
  const head = title.slice(0, Math.max(0, title.lastIndexOf(" - ")));
  if (!head.endsWith(")")) return false;
  let depth = 0;
  for (let at = head.length - 1; at >= 0; at -= 1) {
    if (head[at] === ")") depth += 1;
    if (head[at] === "(") depth -= 1;
    if (depth === 0) {
      return (at === 0 || head[at - 1] === " ") && `, ${head.slice(at + 1, -1)}, `.includes(`, ${name}, `);
    }
  }
  return false;
}

function slotsClash(left: { title: string; folder?: string | null }, right: { title: string; folder?: string | null }): boolean {
  const [a, b] = [left.title.trim(), right.title.trim()];
  if ((!a && !left.folder) || (!b && !right.folder)) return true;
  if (a && b) return a === b;
  if (a) return namesFolder(a, right.folder!);
  if (b) return namesFolder(b, left.folder!);
  const plain = (folder: string) => folderName(folder).normalize("NFC").toLowerCase();
  return plain(left.folder!) === plain(right.folder!);
}

export function showsItem(window: OpenWindow, target: Extract<Action["targets"]["macos"], { type: "app" }>): boolean {
  return sameAppIdentity(window.app, target.app) && (!target.folder || namesFolder(window.title, target.folder));
}

export function ambiguousPlacements(profile: Profile, layout: SavedLayout): Set<string> {
  const ambiguous = new Set<string>();
  for (const placement of layout.placements) {
    const target = profile.items.find((item) => item.id === placement.itemId)?.targets[layout.platform];
    if (target?.type !== "app") continue;
    for (const other of layout.placements) {
      if (other === placement) continue;
      const otherTarget = profile.items.find((item) => item.id === other.itemId)?.targets[layout.platform];
      if (otherTarget?.type === "app" && sameAppIdentity(target.app, otherTarget.app)
        && slotsClash({ title: placement.title, folder: target.folder }, { title: other.title, folder: otherTarget.folder })) ambiguous.add(placement.id);
    }
  }
  return ambiguous;
}

export function layoutProblem(profile: Profile): string | null {
  if (profile.waylandCommand) {
    const issue = targetProblem({ type: "command", command: profile.waylandCommand }, "linux");
    if (issue) return `Wayland command. ${issue}`;
  }
  const layouts = profile.layouts ?? [];
  const seenTopologies: SavedLayout[] = [];
  for (const layout of layouts) {
    if (layout.displays.some((id) => !id || id.trim() !== id)) {
      return "Each display setup needs a distinct set of displays.";
    }
    const unique = new Set(layout.displays);
    if (unique.size === 0 || unique.size !== layout.displays.length) {
      return "Each display setup needs a distinct set of displays.";
    }
    const areas = Object.keys(layout.displayWorkAreas ?? {});
    if (areas.length && (areas.length !== unique.size || areas.some((id) => !unique.has(id) || !savedWorkArea(layout, id)))) {
      return "Save a valid work area for each display in the setup.";
    }
    if (seenTopologies.some((other) => sameSavedSetup(other, layout))) {
      return "Each display setup needs a distinct set of displays or work areas.";
    }
    seenTopologies.push(layout);

    const ids = new Set<string>();
    for (const placement of layout.placements) {
      if (!placement.id.trim() || ids.has(placement.id)) {
        return "Each window placement needs a unique ID.";
      }
      ids.add(placement.id);
      const item = profile.items.find(({ id }) => id === placement.itemId);
      const target = item?.targets[layout.platform];
      if (!target || target.type !== "app") {
        return "Each placement needs a Bench application on its platform.";
      }
      if (!placement.preferredDisplays?.length && !layout.displays.includes(placement.displayId ?? "")) {
        return "Choose a display from this setup for each placement.";
      }
      if (placement.preferredDisplays?.some(({ name, id }) =>
        (name === undefined && id === undefined) || [name, id].some((part) => part !== undefined && (!part || part.trim() !== part)))) {
        return "Each preferred display needs a display name or ID.";
      }
      if (placement.desk !== undefined && placement.desk !== null && !placement.desk.trim()) {
        return "Enter a Workspace name for the placement, or omit it.";
      }
      const { x, y, width, height } = placement.rect;
      if (
        width < 1 ||
        height < 1 ||
        [x, y, width, height].some((value) => !Number.isFinite(value) || value < 0 || value > 100)
      ) {
        return "Placement offsets must be 0–100% and sizes must be 1–100%.";
      }
    }
  }
  return null;
}

export function pruneLayoutsForRemovedItem(layouts: SavedLayout[], itemId: string): SavedLayout[] {
  return layouts.map((layout) => ({
    ...layout,
    placements: layout.placements.filter((placement) => placement.itemId !== itemId),
  }));
}

export function profileHasLayoutForPlatform(profile: Profile, platform: Platform, wayland: boolean): boolean {
  const hasSaved = (profile.layouts ?? []).some(
    (layout) => layout.platform === platform && layout.placements.length > 0,
  );
  if (platform === "linux" && wayland) {
    return hasSaved || !!profile.waylandCommand;
  }
  return hasSaved;
}

export interface DisplayPreviewBox {
  id: string;
  name: string;
  primary: boolean;
  connected: boolean;
  workAreaText: string | null;
  left: number;
  top: number;
  width: number;
  height: number;
}

export function buildDisplayPreview(
  layout: SavedLayout,
  liveDisplays: WorkspaceDisplay[],
  isCurrentPlatform: boolean,
): DisplayPreviewBox[] {
  const liveById = new Map(liveDisplays.map((display) => [display.id, display]));
  const matched = layout.displays.map((id) => ({
    id,
    name: displayLabel(id, layout, liveDisplays),
    live: isCurrentPlatform ? liveById.get(id) : undefined,
  }));

  const allLive = matched.length > 0 && matched.every((entry) => entry.live && entry.live.workArea.width > 0 && entry.live.workArea.height > 0);
  if (allLive) {
    const rects = matched.map((entry) => entry.live!.workArea);
    const minX = Math.min(...rects.map((r) => r.x));
    const minY = Math.min(...rects.map((r) => r.y));
    const maxX = Math.max(...rects.map((r) => r.x + r.width));
    const maxY = Math.max(...rects.map((r) => r.y + r.height));
    const spanX = Math.max(1, maxX - minX);
    const spanY = Math.max(1, maxY - minY);
    return matched.map(({ id, name, live }) => {
      const area = live!.workArea;
      return {
        id,
        name,
        primary: live!.primary,
        connected: true,
        workAreaText: `${area.width}×${area.height}`,
        left: ((area.x - minX) / spanX) * 100,
        top: ((area.y - minY) / spanY) * 100,
        width: (area.width / spanX) * 100,
        height: (area.height / spanY) * 100,
      };
    });
  }

  const count = Math.max(1, matched.length);
  const slotWidth = 100 / count;
  return matched.map(({ id, name, live }, index) => ({
    id,
    name,
    primary: live?.primary ?? index === 0,
    connected: isCurrentPlatform ? !!live : true,
    workAreaText: live ? `${live.workArea.width}×${live.workArea.height}` : null,
    left: index * slotWidth,
    top: 0,
    width: slotWidth,
    height: 100,
  }));
}

export interface CanvasDisplay {
  id: string;
  name: string;
  connected: boolean;
  left: number;
  top: number;
  width: number;
  height: number;
}

const CANVAS = { width: 1600, height: 700 };

export function canvasDisplays(layout: SetupDisplays, live: WorkspaceDisplay[]): CanvasDisplay[] {
  const byId = matchSetupDisplays(layout, live);
  const workAreas = layout.displays.map((id) => savedWorkArea(layout, id) ?? byId.get(id)?.workArea);
  const rects = workAreas.every(validWorkArea) ? workAreas
    : layout.displays.map((_, index) => ({ x: index * 1800, y: 0, width: 1600, height: 1000 }));
  if (!rects.length) return [];
  const minX = Math.min(...rects.map((r) => r.x));
  const minY = Math.min(...rects.map((r) => r.y));
  const spanX = Math.max(1, Math.max(...rects.map((r) => r.x + r.width)) - minX);
  const spanY = Math.max(1, Math.max(...rects.map((r) => r.y + r.height)) - minY);
  const scale = Math.min((CANVAS.width * 0.9) / spanX, (CANVAS.height * 0.84) / spanY);
  const offsetX = (CANVAS.width - spanX * scale) / 2;
  const offsetY = (CANVAS.height - spanY * scale) / 2;
  return layout.displays.map((id, index) => {
    const r = rects[index];
    return {
      id,
      name: byId.get(id)?.name ?? displayLabel(id, layout, live),
      connected: byId.has(id),
      left: ((offsetX + (r.x - minX) * scale) / CANVAS.width) * 100,
      top: ((offsetY + (r.y - minY) * scale) / CANVAS.height) * 100,
      width: ((r.width * scale) / CANVAS.width) * 100,
      height: ((r.height * scale) / CANVAS.height) * 100,
    };
  });
}

export function connectedSetup(platform: SavedLayout["platform"], displays: WorkspaceDisplay[]): SavedLayout {
  return {
    platform,
    displays: displays.map((display) => display.id),
    displayNames: Object.fromEntries(displays.map((display) => [display.id, display.name])),
    ...(displays.length && displays.every(({ workArea }) => validWorkArea(workArea))
      ? { displayWorkAreas: Object.fromEntries(displays.map(({ id, workArea }) => [id, workArea])) } : {}),
    placements: [],
  };
}

function holdsOnlyPlace(placement: Placement, placements: Placement[], items: Profile["items"], platform: SavedLayout["platform"]): boolean {
  const appOf = ({ itemId }: Placement) => {
    const target = items.find(({ id }) => id === itemId)?.targets[platform];
    return target?.type === "app" ? target.app : undefined;
  };
  const app = appOf(placement);
  return !!app && placements.every((other) => {
    const otherApp = appOf(other);
    return other.id === placement.id || !otherApp || !sameAppIdentity(otherApp, app);
  });
}

export function placeFromWindows(
  profile: Profile,
  platform: SavedLayout["platform"],
  displays: WorkspaceDisplay[],
  windows: OpenWindow[],
  addMissing = true,
): { layouts: SavedLayout[]; placed: number } {
  const layouts = [...(profile.layouts ?? [])];
  let index = captureSetupIndex(layouts, platform, displays);
  if (index < 0) {
    layouts.push(connectedSetup(platform, displays));
    index = layouts.length - 1;
  }
  const layout = layouts[index];
  const destination = captureDestination(layout, displays);
  const used = new Set<string>();
  let placed = 0;
  const placements: Placement[] = layout.placements.map((placement) => {
    const item = profile.items.find(({ id }) => id === placement.itemId);
    const target = item?.targets[platform];
    if (!target || target.type !== "app") return placement;
    const peers = windows.filter((candidate) => sameAppIdentity(candidate.app, target.app));
    const only = peers.length === 1 && !peers[0].excluded && !used.has(peers[0].id) && showsItem(peers[0], target)
      && holdsOnlyPlace(placement, layout.placements, profile.items, platform) ? peers[0] : undefined;
    const window = windows.find((candidate) => !candidate.excluded
      && !used.has(candidate.id)
      && (placement.title.trim() ? sameAppIdentity(candidate.app, target.app) : showsItem(candidate, target))
      && (!placement.title.trim() || candidate.title.trim() === placement.title.trim())) ?? only;
    if (!window) return placement;
    used.add(window.id);
    placed += 1;
    return { ...placement, ...destination(window.displayId, placement), rect: clampRect(window.rect) };
  });
  if (addMissing) {
    for (const item of profile.items) {
      const target = item.targets[platform];
      if (target.type !== "app" || placements.some((placement) => placement.itemId === item.id)) continue;
      const window = windows.find((candidate) => !candidate.excluded && !used.has(candidate.id) && showsItem(candidate, target));
      if (!window) continue;
      used.add(window.id);
      placed += 1;
      placements.push({ id: crypto.randomUUID(), itemId: item.id, title: "", ...destination(window.displayId), rect: clampRect(window.rect) });
    }
  }
  layouts[index] = {
    ...layout,
    displayNames: capturedDisplayNames(layout, displays),
    placements,
  };
  return { layouts, placed };
}

export function captureAssignmentProblem(window: OpenWindow, all: OpenWindow[]): string | null {
  if (window.excluded) return EXCLUDED_LABEL;
  const peers = all.filter((other) => sameAppIdentity(other.app, window.app));
  if ((peers.length > 1 && !window.title.trim()) || peers.some((other) => other.id !== window.id && other.title.trim() === window.title.trim())) {
    return "Skipped Workspace and order: give same-app windows distinct, non-empty titles.";
  }
  if (window.assignment?.state !== "managed") return window.assignment?.reason ?? "Workspace and order are unavailable for this window.";
  return null;
}

function orderedCapture(open: OpenWindows, chosen: Set<string>, assignments: boolean): OpenWindow[] {
  const picked = open.windows.filter((window) => !window.excluded && chosen.has(window.id));
  if (!assignments) return picked;
  const sorted = picked.filter((window) => !captureAssignmentProblem(window, open.windows)).sort((a, b) => {
    if (a.assignment?.state !== "managed" || b.assignment?.state !== "managed") return 0;
    return a.assignment.desk.localeCompare(b.assignment.desk) || a.assignment.order - b.assignment.order;
  });
  let index = 0;
  return picked.map((window) => captureAssignmentProblem(window, open.windows) ? window : sorted[index++]);
}

function captureDestination(layout: SavedLayout, displays: WorkspaceDisplay[]) {
  const matched = matchSetupDisplays(layout, displays);
  const savedIds = new Map([...matched].map(([saved, display]) => [display.id, saved]));
  const byId = new Map(displays.map((display) => [display.id, display]));
  return (id: string, placement?: Placement) => promoteDisplay(
    placement, savedIds.get(id) ?? id, byId.get(id) ?? { id, name: id },
  );
}

function capturedDisplayNames(layout: SavedLayout, displays: WorkspaceDisplay[]): Record<string, string> {
  return {
    ...layout.displayNames,
    ...Object.fromEntries([...matchSetupDisplays(layout, displays)].map(([id, display]) => [id, display.name])),
  };
}

export function mergeCapturedWindows(profile: Profile, open: OpenWindows, chosen: Set<string>, platform: SavedLayout["platform"], assignments: boolean): Profile {
  const captured = captureItems(open, chosen, platform, assignments);
  const items = [...profile.items];
  const picked = orderedCapture(open, chosen, assignments);
  const itemFor = (window: OpenWindow) => {
    const matches = (byFolder: boolean) => items.find((item) => {
      const target = item.targets[platform];
      return target.type === "app" && !!target.folder === byFolder && showsItem(window, target);
    });
    const existing = matches(true) ?? matches(false);
    if (existing) return existing;
    const added = captured.items.find((item) => {
      const target = item.targets[platform];
      return target.type === "app" && sameAppIdentity(target.app, window.app);
    })!;
    items.push(added);
    return added;
  };
  const owners = picked.map(itemFor);
  const byFolder = (row: number) => {
    const target = owners[row].targets[platform];
    return target.type === "app" && !!target.folder;
  };
  const layout = captured.layouts[0];
  if (!layout) return { ...profile, items };
  const layouts = [...(profile.layouts ?? [])];
  const index = captureSetupIndex(layouts, platform, open.displays);
  if (index < 0) {
    layouts.push({ ...layout, placements: layout.placements.map((placement, row) => ({ ...placement, itemId: owners[row].id, ...(byFolder(row) ? { title: "" } : {}) })) });
    return { ...profile, items, layouts };
  }
  const before = layouts[index];
  const destination = captureDestination(before, open.displays);
  const placements = [...before.placements];
  const used = new Set<string>();
  const changed: Placement[] = [];
  const reorder = new Set<string>();
  layout.placements.forEach((placement, row) => {
    const itemId = owners[row].id;
    const window = picked[row];
    const candidates = placements.filter((other) => !used.has(other.id) && other.itemId === itemId && other.title.trim() === window.title.trim());
    const wildcard = placements.filter((other) => !used.has(other.id) && other.itemId === itemId && !other.title.trim());
    const peers = open.windows.filter((other) => sameAppIdentity(other.app, window.app));
    const folder = byFolder(row);
    const renamed = peers.length === 1 && !candidates.length && !wildcard.length
      ? placements.find((other) => !used.has(other.id) && other.itemId === itemId && holdsOnlyPlace(other, placements, items, platform)) : undefined;
    const match = candidates.length === 1 ? candidates[0] : folder && wildcard.length ? wildcard[0] : wildcard.length === 1 ? wildcard[0] : renamed;
    const where = destination(window.displayId, match);
    const next = match ? { ...match, ...where, rect: placement.rect, ...(match === renamed ? { title: "" } : !folder && peers.length > 1 ? { title: window.title } : {}),
      ...(placement.desk ? { desk: placement.desk } : {}) }
      : { ...placement, ...where, itemId, title: folder ? "" : peers.length > 1 || before.placements.some((other) => other.itemId === itemId) ? window.title : placement.title };
    used.add(next.id);
    if (match) placements[placements.indexOf(match)] = next;
    else placements.push(next);
    if (assignments && !captureAssignmentProblem(window, open.windows)) {
      reorder.add(next.id);
      changed.push(next);
    }
  });
  // An untitled place matches every window of its app, so beside another place for that app neither can be used.
  const appOf = ({ itemId }: Placement) => {
    const target = items.find(({ id }) => id === itemId)?.targets[platform];
    return target?.type === "app" ? target : undefined;
  };
  const usedApps = placements.filter(({ id }) => used.has(id)).flatMap((placement) => appOf(placement)?.app ?? []);
  const kept = placements.filter((placement) => {
    const target = appOf(placement);
    return used.has(placement.id) || placement.title.trim() || !target || target.folder
      || !usedApps.some((app) => sameAppIdentity(app, target.app));
  });
  let row = 0;
  layouts[index] = { ...before, displayNames: capturedDisplayNames(before, open.displays),
    placements: assignments ? kept.map((placement) => reorder.has(placement.id) ? changed[row++] : placement) : kept };
  return { ...profile, items, layouts };
}

export function recaptureWindows(
  profile: Profile, open: OpenWindows, last: { chosen: Set<string>; assignments: boolean }, chosen: Set<string>, platform: SavedLayout["platform"], assignments: boolean,
): Profile {
  const ticked = open.windows.filter((window) => chosen.has(window.id));
  const ownedBy = (window: OpenWindow) => new Set(profile.items.filter((item) => {
    const target = item.targets[platform];
    return target.type === "app" && !target.folder && sameAppIdentity(target.app, window.app);
  }).map(({ id }) => id));
  const gone = new Set<string>();
  let layouts = profile.layouts ?? [];
  for (const window of open.windows.filter(({ id }) => last.chosen.has(id) && !chosen.has(id))) {
    const owners = ownedBy(window);
    if (!ticked.some(({ app }) => sameAppIdentity(app, window.app))) owners.forEach((id) => gone.add(id));
    layouts = layouts.map((layout) => ({
      ...layout, placements: layout.placements.filter(({ itemId, title }) => !gone.has(itemId) && !(owners.has(itemId) && title.trim() && title.trim() === window.title.trim())),
    }));
  }
  const kept = { ...profile, items: profile.items.filter(({ id }) => !gone.has(id)), layouts };
  const added = assignments === last.assignments ? new Set([...chosen].filter((id) => !last.chosen.has(id))) : chosen;
  return added.size ? mergeCapturedWindows(kept, open, added, platform, assignments) : kept;
}

export function captureItems(open: OpenWindows, chosen: Set<string>, platform: SavedLayout["platform"], assignments = false): { items: Action[]; layouts: SavedLayout[] } {
  const picked = orderedCapture(open, chosen, assignments);
  const groups: { app: OpenWindow["app"]; name: string; windows: OpenWindow[] }[] = [];
  for (const window of picked) {
    const group = groups.find((candidate) => sameAppIdentity(candidate.app, window.app));
    if (group) group.windows.push(window);
    else groups.push({ app: window.app, name: window.appName, windows: [window] });
  }
  const items = groups.map((group) => ({
    id: crypto.randomUUID(),
    label: group.name,
    targets: { windows: { type: "unavailable" as const }, macos: { type: "unavailable" as const }, linux: { type: "unavailable" as const }, [platform]: { type: "app" as const, app: group.app } },
  }));
  if (!open.displays.length) return { items, layouts: [] };
  const layout = connectedSetup(platform, open.displays);
  const destination = captureDestination(layout, open.displays);
  layout.placements = picked.map((window) => {
    const index = groups.findIndex((group) => sameAppIdentity(group.app, window.app));
    return {
      id: crypto.randomUUID(),
      itemId: items[index].id,
      title: open.windows.filter((other) => sameAppIdentity(other.app, window.app)).length > 1 ? window.title : "",
      ...destination(window.displayId),
      rect: clampRect(window.rect),
      ...(assignments && !captureAssignmentProblem(window, open.windows) && window.assignment?.state === "managed" ? { desk: workspaceRef(window.assignment.desk) } : {}),
    };
  });
  return { items, layouts: [layout] };
}

export function workspaceControls(platform: Platform, displays: Displays | null): { available: boolean; managed: boolean } {
  const available = platform === "macos" || !displays || !!displays.supportsWorkspaces;
  return { available, managed: available && displays?.managesWorkspaces !== false };
}

export function benchWorkspaces(profile: Profile, platform: Platform): string[] {
  const names = new Set<string>();
  for (const layout of profile.layouts ?? []) {
    if (layout.platform !== platform) continue;
    for (const { desk } of layout.placements) {
      if (desk?.trim()) names.add(savedWorkspace(desk));
    }
  }
  if (profile.landingDesk?.trim()) names.add(savedWorkspace(profile.landingDesk));
  return [...names];
}

export function savedWorkspace(reference: string | null | undefined): string {
  return reference ? workspaceRef(workspaceName(reference.trim())) : "";
}

export function benchWorkspaceLayout(profile: Profile, name: string): WorkspaceLayoutChoice {
  const workspace = savedWorkspace(name);
  const saved = Object.entries(profile.workspaceLayouts ?? {}).filter(([key]) => savedWorkspace(key) === workspace);
  const [, layout] = saved.find(([key]) => key === workspace) ?? saved[0] ?? [];
  return layout ?? profile.workspaceLayout ?? "unchanged";
}

export function withWorkspaceLayout(profile: Profile, name: string, layout: WorkspaceLayoutChoice): Profile {
  const others = Object.entries(profile.workspaceLayouts ?? {}).filter(([key]) => savedWorkspace(key) !== savedWorkspace(name));
  return { ...profile, workspaceLayouts: { ...Object.fromEntries(others), [savedWorkspace(name)]: layout } };
}
