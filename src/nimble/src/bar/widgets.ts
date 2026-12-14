import type { BarWidgetSetting, CapsuleZone } from "./api";

export type WidgetGroup = "left" | "centre" | "right";

export interface WidgetDefinition {
  id: string;
  label: string;
  group: WidgetGroup;
  defaultEnabled: boolean;
}

export const WIDGETS: WidgetDefinition[] = [
  { id: "frontApp", label: "Front app", group: "left", defaultEnabled: true },
  { id: "workspaces", label: "Workspaces", group: "centre", defaultEnabled: true },
  { id: "cpu", label: "CPU", group: "right", defaultEnabled: true },
  { id: "memory", label: "Memory", group: "right", defaultEnabled: true },
  { id: "ai", label: "AI usage", group: "left", defaultEnabled: false },
  { id: "battery", label: "Battery", group: "right", defaultEnabled: true },
  { id: "volume", label: "Volume", group: "right", defaultEnabled: true },
  { id: "clock", label: "Clock", group: "right", defaultEnabled: true },
];

export interface WidgetChoice extends WidgetDefinition {
  enabled: boolean;
  /** Where the display moved it, if it did. */
  zone?: CapsuleZone;
}

export function arrangeWidgets(saved: BarWidgetSetting[], available: WidgetDefinition[] = WIDGETS): WidgetChoice[] {
  const known = new Map(available.map((widget) => [widget.id, widget]));
  const rank = new Map(available.map((widget, index) => [widget.id, index]));
  const seen = new Set<string>();
  const choices: WidgetChoice[] = [];
  for (const { id, enabled, zone } of saved) {
    const widget = known.get(id);
    if (!widget || seen.has(id)) continue;
    seen.add(id);
    choices.push(zone ? { ...widget, enabled, zone } : { ...widget, enabled });
  }
  available.forEach((widget, index) => {
    if (seen.has(widget.id)) return;
    const at = choices.findIndex((choice) => seen.has(choice.id) && (rank.get(choice.id) ?? 0) > index);
    const choice = { ...widget, enabled: widget.defaultEnabled };
    if (at < 0) choices.push(choice);
    else choices.splice(at, 0, choice);
  });
  return choices;
}

/** Where Nimble draws a capsule: the zone the display moved it to, or its own group. Only the Workspaces sit at the notch. */
function placedGroup(widget: WidgetChoice): WidgetGroup {
  if (widget.zone === "start") return "left";
  if (widget.zone === "end") return "right";
  if (widget.zone === "centre" && widget.id === "workspaces") return "centre";
  return widget.group;
}

export function widgetGroups(saved: BarWidgetSetting[], available: WidgetDefinition[] = WIDGETS): Record<WidgetGroup, string[]> {
  const groups: Record<WidgetGroup, string[]> = { left: [], centre: [], right: [] };
  for (const widget of arrangeWidgets(saved, available)) {
    if (widget.enabled) groups[placedGroup(widget)].push(widget.id);
  }
  return groups;
}

/** The zone the display gave the Workspaces, if it moved them. */
export function workspacesZone(saved: BarWidgetSetting[]): CapsuleZone | undefined {
  const zone = saved.find((widget) => widget.id === "workspaces")?.zone;
  return zone === "start" || zone === "centre" || zone === "end" ? zone : undefined;
}

export const WIDGET_GROUPS: { group: WidgetGroup; label: string }[] = [
  { group: "left", label: "Left" },
  { group: "centre", label: "Centre" },
  { group: "right", label: "Right" },
];

export function groupChoices(choices: WidgetChoice[]): { group: WidgetGroup; label: string; choices: WidgetChoice[] }[] {
  return WIDGET_GROUPS.map(({ group, label }) => ({ group, label, choices: choices.filter((choice) => choice.group === group) }))
    .filter((entry) => entry.choices.length > 0);
}

function settings(groups: WidgetChoice[][]): BarWidgetSetting[] {
  return groups.flat().map(({ id, enabled }) => ({ id, enabled }));
}

function neighbour(choices: WidgetChoice[], id: string, by: -1 | 1): WidgetChoice | undefined {
  const group = choices.find((choice) => choice.id === id)?.group;
  const list = choices.filter((choice) => choice.group === group);
  return list[list.findIndex((choice) => choice.id === id) + by];
}

export function moveWidget(choices: WidgetChoice[], id: string, by: -1 | 1): BarWidgetSetting[] {
  const target = neighbour(choices, id, by);
  if (!target) return settings(groupChoices(choices).map((entry) => entry.choices));
  return placeWidget(choices, id, target.id);
}

export function placeWidget(choices: WidgetChoice[], id: string, before: string): BarWidgetSetting[] {
  const groups = groupChoices(choices).map((entry) => [...entry.choices]);
  const group = groups.find((list) => list.some((choice) => choice.id === id));
  const from = group?.findIndex((choice) => choice.id === id) ?? -1;
  const to = group?.findIndex((choice) => choice.id === before) ?? -1;
  if (group && from >= 0 && to >= 0) group.splice(to, 0, group.splice(from, 1)[0]);
  return settings(groups);
}

export function canMoveWidget(choices: WidgetChoice[], id: string, by: -1 | 1): boolean {
  return !!neighbour(choices, id, by);
}

export function setWidgetEnabled(choices: WidgetChoice[], id: string, enabled: boolean): BarWidgetSetting[] {
  return choices.map((widget) => ({ id: widget.id, enabled: widget.id === id ? enabled : widget.enabled }));
}
