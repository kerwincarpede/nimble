import { describe, expect, it } from "vitest";
import type { PresetSummary } from "../../bar/api";
import { barStatus, ownerSetup, threeDisplaySetup, topOnlySetup } from "../../test/mockBarSettings";
import { barSummary, choiceText, listed, positionFor, unplaceable } from "./words";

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
