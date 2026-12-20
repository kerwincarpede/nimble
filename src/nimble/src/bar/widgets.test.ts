import { describe, expect, it } from "vitest";
import { CAPSULE_ICON, CAPSULE_NAME } from "../live-workspaces/bar-page/words";
import owner from "../test/fixtures/bar-status-owner.json";
import {
  PERCENTAGE_WIDGETS,
  WIDGETS,
  hasDialog,
  WIDGET_SAMPLES,
  arrangeWidgets,
  panelTitle,
  widgetById,
  widgetByPanel,
  widgetGroups,
  type WidgetSlot,
} from "./widgets";

const available: WidgetSlot[] = [
  { id: "app", label: "Front app", group: "left", defaultEnabled: true },
  { id: "workspaces", label: "Workspaces", group: "centre", defaultEnabled: true },
  { id: "clock", label: "Clock", group: "right", defaultEnabled: true },
  { id: "memory", label: "Memory", group: "right", defaultEnabled: false },
];

describe("widget slots", () => {
  it("uses the default order and choices when nothing is saved", () => {
    expect(arrangeWidgets([], available).map(({ id, enabled }) => [id, enabled])).toEqual([
      ["app", true],
      ["workspaces", true],
      ["clock", true],
      ["memory", false],
    ]);
    expect(widgetGroups([], available)).toEqual({ left: ["app"], centre: ["workspaces"], right: ["clock"] });
  });

  it("keeps the saved order, drops unknown ids and adds widgets it has not seen in their default place", () => {
    const saved = [
      { id: "clock", enabled: true },
      { id: "gone", enabled: true },
      { id: "app", enabled: false },
      { id: "clock", enabled: false },
    ];
    expect(arrangeWidgets(saved, available).map(({ id }) => id)).toEqual(["workspaces", "clock", "app", "memory"]);
    expect(widgetGroups(saved, available)).toEqual({ left: [], centre: ["workspaces"], right: ["clock"] });
  });

  it("puts a widget added later before the saved ones that follow it", () => {
    const saved = [{ id: "workspaces", enabled: true }, { id: "clock", enabled: true }];
    expect(arrangeWidgets(saved, available).map(({ id }) => id)).toEqual(["app", "workspaces", "clock", "memory"]);
  });

  it("feeds widget names, icons, panel titles and samples from one table", () => {
    expect(WIDGETS.map((widget) => widget.id)).toEqual(Object.keys(CAPSULE_NAME));
    for (const widget of WIDGETS) {
      expect(widgetById(widget.id)).toBe(widget);
      expect(CAPSULE_NAME[widget.id]).toBe(widget.label);
      expect(CAPSULE_ICON[widget.id]).toBe(widget.icon);
      if (widget.panel) {
        expect(widgetByPanel(widget.panel)).toBe(widget);
        expect(panelTitle(widget.panel)).toBe(widget.panelTitle ?? widget.label);
      }
    }
    expect(panelTitle("volume")).toBe("Sound");
    expect(panelTitle("overview")).toBe("Workspaces overview");
    expect(panelTitle("github")).toBe("GitHub");
    expect(WIDGET_SAMPLES.github.status).toBe("ready");
    expect(WIDGET_SAMPLES.device.clock?.time).toBe("9:41");
  });
});

describe("percentages", () => {
  it("gives the same widgets a Percentages switch as the backend saves one for", () => {
    expect([...PERCENTAGE_WIDGETS].sort()).toEqual(Object.keys(owner.widgetPercentages).sort());
    expect(PERCENTAGE_WIDGETS.every((id) => hasDialog(widgetById(id)))).toBe(true);
  });
});
