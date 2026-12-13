import type { BarSettingsStatus } from "../../bar/api";
import { arrangeWidgets } from "../../bar/widgets";

export interface MapBar {
  on: boolean;
  displays: Record<string, { notched: boolean; readings: string[] }>;
}

const DEFAULT_READINGS = enabled([]);

function enabled(widgets: Parameters<typeof arrangeWidgets>[0]): string[] {
  return arrangeWidgets(widgets).filter((widget) => widget.enabled).map((widget) => widget.id);
}

export function mapBar(status: BarSettingsStatus | null): MapBar {
  return {
    on: status?.enabled ?? true,
    displays: Object.fromEntries((status?.displays ?? []).map(({ id, notched, widgets }) => [id, { notched, readings: enabled(widgets ?? []) }])),
  };
}

export function readingsOn(bar: MapBar, display: string): { notched: boolean; readings: string[] } {
  return bar.displays[display] ?? { notched: false, readings: DEFAULT_READINGS };
}
