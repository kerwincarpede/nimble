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
  { id: "network", label: "Network", group: "right", defaultEnabled: false },
  { id: "bluetooth", label: "Bluetooth", group: "right", defaultEnabled: false },
  { id: "teams", label: "Teams", group: "right", defaultEnabled: false },
  { id: "github", label: "GitHub", group: "right", defaultEnabled: false },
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
