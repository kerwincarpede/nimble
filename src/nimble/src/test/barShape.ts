import type { BarLayout, BarShape, BarWidgetSetting } from "../bar/api";
import { widgetGroups } from "../bar/widgets";

export function barShape(layout: BarLayout, widgets: BarWidgetSetting[] = []): BarShape | undefined {
  if (layout === "notch-tab") return undefined;
  const side = layout === "rail-left" ? "left" : layout === "rail-right" ? "right" : layout === "bottom" ? "bottom" : "top";
  const { left, centre, right } = widgetGroups(widgets);
  return {
    side, length: layout === "full" ? "full" : "floating", align: "centre", finish: "plain",
    thickness: side === "left" || side === "right" ? 48 : 30,
    margin: layout === "full" ? 0 : 4, radius: layout === "full" ? 0 : 9,
    start: left, centre, end: right,
  };
}
