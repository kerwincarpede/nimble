import { forget, remembered } from "../../leader/storage";
import { liveWorkspaces, type KnownDisplay, type ManagementStatus, type NamedWorkspace, type WorkspaceSnapshot } from "../api";
import { ownFields } from "../mainAndStack";
import { displayLabel, displayName, MAIN_DISPLAY, matchDisplay } from "../presentation";
import { allDisplays, hasId, ruleFor, type TilingSettings } from "../tiling";

export type { KnownDisplay } from "../api";

const EARLIER_KEY = "nimble.workspaces.knownDisplays";

export interface NotConnected extends KnownDisplay {
  workspaces: string[];
  layout: boolean;
  gaps: boolean;
  zones?: boolean;
  scrolling?: boolean;
  mainAndStack?: boolean;
  bar: boolean;
}

let moving: Promise<WorkspaceSnapshot | null> | null = null;
let carried: KnownDisplay[] = [];

function earlierDisplays(): KnownDisplay[] {
  try {
    const value = JSON.parse(remembered(EARLIER_KEY) ?? "[]") as unknown;
    return Array.isArray(value)
      ? value.filter((entry): entry is KnownDisplay => !!entry && typeof entry.id === "string" && typeof entry.name === "string")
      : [];
  } catch {
    return [];
  }
}

export function moveEarlierDisplays(): Promise<WorkspaceSnapshot | null> {
  if (moving) return moving;
  if (remembered(EARLIER_KEY) === null) return Promise.resolve(null);
  const earlier = earlierDisplays();
  if (!earlier.length) {
    forget(EARLIER_KEY);
    return Promise.resolve(null);
  }
  carried = earlier;
  const started = liveWorkspaces({ kind: "manage", action: { rememberDisplays: earlier } }).then((snapshot) => {
    forget(EARLIER_KEY);
    return snapshot;
  });
  moving = started.catch(() => {
    moving = null;
    return null;
  });
  return moving;
}

export function knownDisplays(status: ManagementStatus): KnownDisplay[] {
  return status.knownDisplays ?? [];
}

export function noteDisplays(status: ManagementStatus): KnownDisplay[] {
  void moveEarlierDisplays();
  const known = [...knownDisplays(status)];
  for (const display of carried) {
    if (!known.some((entry) => hasId(entry, display.id))) known.push(display);
  }
  for (const display of status.displays) {
    const index = known.findIndex((entry) => entry.id === display.id);
    if (index < 0) known.push({ id: display.id, name: display.name });
    else if (known[index].name !== display.name) known[index] = { ...known[index], name: display.name };
  }
  return known;
}

export function forgetKnownDisplay(id: string): Promise<WorkspaceSnapshot> {
  carried = carried.filter((entry) => entry.id !== id);
  return liveWorkspaces({ kind: "manage", action: { forgetDisplay: id } });
}

function ownsName(display: KnownDisplay, wanted: string, known: KnownDisplay[]) {
  const label = displayLabel(wanted);
  return !!label && label === displayLabel(display.name)
    && !known.some((other) => other.id !== display.id && displayLabel(other.name) === label);
}

function prefers(wanted: string, display: KnownDisplay, status: ManagementStatus, all: KnownDisplay[]) {
  if (wanted === MAIN_DISPLAY || matchDisplay(wanted, status.displays)) return false;
  const byId = all.find((entry) => hasId(entry, wanted));
  return byId ? byId.id === display.id : ownsName(display, wanted, all);
}

function unplugged(known: KnownDisplay[], status: ManagementStatus) {
  return known.filter(({ id }) => !status.displays.some((display) => display.id === id))
    .map((display) => ({ ...display, primary: false, workArea: { x: 0, y: 0, width: 0, height: 0 } }));
}

export function withoutDisplay(preferred: string[], display: KnownDisplay, known: KnownDisplay[], status: ManagementStatus): string[] {
  const gone = unplugged(known, status);
  const all = [...known, ...status.displays];
  return preferred.filter((wanted) => {
    const id = wanted === MAIN_DISPLAY || matchDisplay(wanted, status.displays) ? undefined : matchDisplay(wanted, gone)?.id ?? wanted;
    return id === undefined || (id !== display.id && !prefers(id, display, status, all));
  });
}

export function notConnected(known: KnownDisplay[], status: ManagementStatus, tiling: TilingSettings | null, rows: NamedWorkspace[], barKept: string[] = []): NotConnected[] {
  const unnamed = barKept.filter((id) => !known.some((display) => hasId(display, id))).map((id) => ({ id, name: id }));
  const all = [...known, ...status.displays, ...unnamed];
  return [...known, ...unnamed]
    .filter((display) => !status.displays.some((screen) => screen.id === display.id))
    .map((display) => {
      const rule = tiling?.displays?.find((entry) => hasId(display, entry.id))
        ?? tiling?.displays?.find((entry) => entry.id === undefined && !!entry.name && ownsName(display, entry.name, all));
      return {
        ...display,
        workspaces: rows.filter((row) => row.displays.some((wanted) => prefers(wanted, display, status, all))).map((row) => row.name),
        layout: rule?.layout !== undefined,
        gaps: rule?.inner !== undefined || rule?.outer !== undefined,
        ...(rule?.zoneLayout || rows.some((row) => Object.keys(row.displayLayouts ?? {}).some((id) => hasId(display, id))) ? { zones: true } : {}),
        ...(rule?.scrolling?.peek !== undefined ? { scrolling: true } : {}),
        ...(Object.keys(ownFields(rule)).length ? { mainAndStack: true } : {}),
        bar: barKept.some((id) => hasId(display, id)),
      };
    })
    .filter((display) => display.workspaces.length || display.layout || display.gaps || display.zones || display.scrolling || display.mainAndStack || display.bar);
}

export function awayDisplays(known: KnownDisplay[], status: ManagementStatus, tiling: TilingSettings | null, rows: NamedWorkspace[], barKept: string[] = []): NotConnected[] {
  const everyone = allDisplays(status.displays, known);
  const rules = tiling?.displays ?? [];
  const matched = new Set(everyone.map((display) => ruleFor(rules, display, everyone)));
  const named: KnownDisplay[] = [];
  const add = (id: string, name: string) => {
    const label = displayLabel(name);
    if ([...everyone, ...named].some((display) => hasId(display, id) || displayLabel(display.name) === label)) return;
    named.push({ id, name });
  };
  rules.forEach((rule, index) => {
    const name = rule.name ?? rule.id;
    if (name && !matched.has(index)) add(rule.id ?? name, name);
  });
  const gone = unplugged(known, status);
  const settled = rows.map((row) => ({
    ...row,
    displays: row.displays.map((display) => {
      if (display === MAIN_DISPLAY || matchDisplay(display, status.displays)) return display;
      const remembered = matchDisplay(display, gone);
      if (remembered) return remembered.id;
      add(display, displayName(display));
      return display;
    }),
  }));
  return notConnected([...known, ...named], status, tiling, settled, barKept);
}

export function keptIds(display: KnownDisplay, kept: string[] = []): string[] {
  return kept.filter((id) => hasId(display, id));
}

export function forgetRule(settings: TilingSettings, display: KnownDisplay, all: KnownDisplay[]): TilingSettings {
  const rules = (settings.displays ?? []).filter((entry) => !(hasId(display, entry.id)
    || (entry.id === undefined && !!entry.name && ownsName(display, entry.name, all))));
  if (rules.length) return { ...settings, displays: rules };
  const next = { ...settings };
  delete next.displays;
  return next;
}
