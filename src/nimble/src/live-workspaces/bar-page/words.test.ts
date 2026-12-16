import { describe, expect, it } from "vitest";
import type { PresetSummary } from "../../bar/api";
import { barStatus, HISENSE, MACBOOK, ownerSetup, STUDIO, threeDisplaySetup, topOnlySetup } from "../../test/mockBarSettings";
import { listed, placeText, themeText, unoffered, unplaceable, zonesText } from "./words";

const onTopOnly = () => barStatus({ ...topOnlySetup(), files: [{ id: "side", name: "Side", position: "left" }] });
const preset = (status: { presets: PresetSummary[] }, id: string) => status.presets.find((entry) => entry.id === id) as PresetSummary;

describe("the words for themes and displays", () => {
  it("joins names", () => {
    expect(listed([])).toBe("");
    expect(listed(["CPU"])).toBe("CPU");
    expect(listed(["CPU", "Memory", "Clock"])).toBe("CPU, Memory and Clock");
  });

  it("names the theme, and its colours once they are changed", () => {
    expect(themeText(null)).toBe("");
    expect(themeText(barStatus(ownerSetup()))).toBe("Monolith");
    expect(themeText(barStatus({ ...ownerSetup(), theme: "ember", palettes: { ember: "Garnet", monolith: "Iris" } }))).toBe("Ember · Garnet");
    expect(themeText(barStatus({ ...ownerSetup(), theme: "night", files: [{ id: "night", name: "Night", position: "top" }] }))).toBe("Night");
  });

  it("says where a bar is, and Outer side only beside other displays", () => {
    const studio = barStatus(threeDisplaySetup()).displays.find(({ id }) => id === STUDIO.id)!;
    expect(placeText(studio, true)).toBe("Outer side");
    expect(placeText(studio, false)).toBe("Left");
    expect(barStatus(ownerSetup()).displays.map((display) => placeText(display, true))).toEqual(["Top · notch", "Top"]);
  });

  it("names a bar's columns for the side it is on", () => {
    const zones = (change: object) => zonesText(barStatus({ ...ownerSetup(), displays: [MACBOOK, { ...HISENSE, ...change }] }).displays[1]);
    expect(zones({})).toBe("Left, Centre, Right");
    expect(zones({ position: "right" })).toBe("Top, Middle, Bottom");
    expect(zones({ notch: "notch" })).toBe("Left, Around the notch, Right");
    const centred = barStatus({ ...ownerSetup(), theme: "pill", more: [{ id: "pill", name: "Pill", zones: ["centre"] }] });
    expect(zonesText(centred.displays[1])).toBe("Centre");
  });

  it("says why a theme or a position can't be placed", () => {
    const limited = onTopOnly();
    const reason = "This desktop shows the Workspace bar only at the top.";
    expect(unplaceable(preset(limited, "side"), true)).toBe(reason);
    expect(unplaceable(preset(limited, "monolith"), true)).toBeNull();
    expect(unoffered(preset(limited, "monolith"), true)).toBe(reason);
    expect(unoffered(preset(limited, "side"), true)).toBeUndefined();
    expect(unoffered(preset(barStatus(ownerSetup()), "monolith"), true)).toBeUndefined();
  });
});
