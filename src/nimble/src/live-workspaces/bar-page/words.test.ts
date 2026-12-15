import { describe, expect, it } from "vitest";
import type { PresetSummary } from "../../bar/api";
import { barStatus, HISENSE, MACBOOK, ownerSetup, threeDisplaySetup, topOnlySetup } from "../../test/mockBarSettings";
import { barSummary, choiceText, listed, positionFor, unplaceable } from "./words";

describe("the words for a choice", () => {
  it("joins names and summarises the presets in use", () => {
    expect(listed([])).toBe("");
    expect(listed(["CPU"])).toBe("CPU");
    expect(listed(["CPU", "Memory", "Clock"])).toBe("CPU, Memory and Clock");
    expect(barSummary(null)).toBe("");
    expect(barSummary(barStatus(ownerSetup()))).toBe("On · Monolith");
    const mixed = { ...ownerSetup(), displays: [{ ...MACBOOK, own: { preset: "ember", position: "top" as const } }, HISENSE] };
    expect(barSummary(barStatus(mixed))).toBe("On · 2 themes");
    expect(barSummary(barStatus({ ...ownerSetup(), enabled: false }))).toBe("Off");
  });

  it("says Outer side only beside other displays", () => {
    const status = barStatus(threeDisplaySetup());
    const studio = status.displays[0];
    expect(choiceText(studio, status.presets, true)).toBe("Monolith · Outer side");
    expect(choiceText(studio, status.presets, false)).toBe("Monolith · Left");
  });

  it("finds a position the desktop can place, and says why a file has none", () => {
    const status = barStatus({ ...topOnlySetup(), files: [{ id: "side", name: "Side", position: "left" }] });
    const preset = (id: string) => status.presets.find((entry) => entry.id === id) as PresetSummary;
    expect(positionFor(preset("monolith"), "left")).toBe("top");
    expect(positionFor(preset("ember"), "bottom")).toBe("top");
    expect(unplaceable(preset("side"), true)).toBe("This desktop shows the Workspace bar only at the top.");
    expect(unplaceable(preset("monolith"), true)).toBeNull();
    const open = barStatus(ownerSetup()).presets.find(({ id }) => id === "monolith") as PresetSummary;
    expect(positionFor(open, "left")).toBe("left");
  });
});
