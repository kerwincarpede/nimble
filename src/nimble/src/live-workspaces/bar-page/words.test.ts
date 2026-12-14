import { describe, expect, it } from "vitest";
import type { PresetSummary, WhatShows } from "../../bar/api";
import { barStatus, ownerSetup, threeDisplaySetup, topOnlySetup } from "../../test/mockBarSettings";
import { barSummary, capsuleGroups, choiceText, listed, positionFor, unplaceable } from "./words";

const rows: WhatShows[] = [
  { id: "frontApp", enabled: true, zone: "start" }, { id: "workspaces", enabled: true, zone: "centre" },
  { id: "cpu", enabled: true, zone: "end" }, { id: "clock", enabled: false, zone: "end" },
];
const labels = (groups: ReturnType<typeof capsuleGroups>) => groups.map(({ label, rows: inGroup }) => [label, inGroup.map(({ id }) => id)]);

describe("capsuleGroups", () => {
  it("names the places by the preset and where it sits", () => {
    expect(labels(capsuleGroups(rows, { preset: "nimble", side: "top", notched: true }))).toEqual([
      ["Left", ["frontApp"]], ["At the notch", ["workspaces"]], ["Right", ["cpu", "clock"]],
    ]);
    expect(labels(capsuleGroups(rows, { preset: "strip", side: "bottom", notched: true }))[1]).toEqual(["Middle", ["workspaces"]]);
    expect(labels(capsuleGroups(rows, { preset: "rail", side: "left", notched: false })).map(([label]) => label)).toEqual(["Top", "Middle", "Bottom"]);
    expect(labels(capsuleGroups(rows, { preset: "nimble", side: "right", notched: false }))).toEqual([
      ["Tab at the top", ["workspaces"]], ["Down the side", ["frontApp", "cpu", "clock"]],
    ]);
    expect(labels(capsuleGroups(rows, { preset: "pill", side: "top", notched: true }))).toEqual([
      ["In the pill", ["frontApp", "workspaces", "cpu", "clock"]],
    ]);
  });
});

describe("the words for a choice", () => {
  it("joins names and summarises the presets in use", () => {
    expect(listed([])).toBe("");
    expect(listed(["CPU"])).toBe("CPU");
    expect(listed(["CPU", "Memory", "Clock"])).toBe("CPU, Memory and Clock");
    expect(barSummary(null)).toBe("");
    expect(barSummary(barStatus(ownerSetup()))).toBe("On · Nimble");
    expect(barSummary(barStatus(threeDisplaySetup()))).toBe("On · 2 presets");
    expect(barSummary(barStatus({ ...ownerSetup(), enabled: false }))).toBe("Off");
  });

  it("says Outer side only beside other displays, and names main's arrangements", () => {
    const status = barStatus(threeDisplaySetup());
    const studio = status.displays[0];
    expect(choiceText(studio, status.presets, true)).toBe("Rail · Outer side");
    expect(choiceText(studio, status.presets, false)).toBe("Rail · Left");
    expect(choiceText({ ...studio, using: { ...studio.using, preset: "nimble", arrangement: "full" } }, status.presets, true)).toBe("Nimble · Full width");
  });

  it("finds a position the desktop can place, and says why a preset has none", () => {
    const status = barStatus(topOnlySetup());
    const preset = (id: string) => status.presets.find((entry) => entry.id === id) as PresetSummary;
    expect(positionFor(preset("nimble"), "left")).toBe("top");
    expect(positionFor(preset("strip"), "bottom")).toBe("top");
    expect(unplaceable(preset("rail"), true)).toBe("This desktop shows the Workspace bar only at the top.");
    expect(unplaceable(preset("nimble"), true)).toBeNull();
    const open = barStatus(ownerSetup()).presets.find(({ id }) => id === "rail") as PresetSummary;
    expect(positionFor(open, "top")).toBe("outer");
    expect(positionFor(open, "left")).toBe("left");
  });
});
