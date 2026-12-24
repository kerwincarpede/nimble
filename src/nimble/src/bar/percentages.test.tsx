import { cleanup, render, within } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { applyCss } from "../test/css";
import type { AiUsage } from "./ai-usage/api";
import { AiUsageReadings } from "./ai-usage/AiUsageWidget";
import { usage } from "./ai-usage/fixtures";
import type { BarShape, BarState, CapsuleId } from "./api";
import { BarFace } from "./BarFace";
import { DEFAULT_PRESET, storedPreset, type StoredPreset } from "./preset";
import { SampleReadings } from "./SampleReadings";
import { PERCENTAGE_WIDGETS } from "./widgets";

afterEach(cleanup);

const THEMES: [string, Partial<StoredPreset>][] = [
  ["Monolith", { skin: "monolith" }],
  ["Ember", { skin: "ember" }],
  ["Halo", { skin: "halo" }],
  ["Orchid", { skin: "orchid" }],
  ["Folio", { skin: "folio" }],
  ["Transit", { skin: "transit" }],
  ["Tide", { skin: "tide" }],
  ["a theme file", {}],
  ["a theme file drawn over Ember", { skin: "ember", dark: { accent: "#65e3cb" } }],
];

const PLACES: [string, BarShape["side"], boolean][] = [
  ["along the top", "top", false],
  ["on a narrow display", "top", true],
  ["down the left", "left", false],
  ["down the right", "right", false],
  ["along the bottom", "bottom", false],
];

/** `false` hides every number widget's percentages, as the old single setting did; a list hides just those. */
function barState(look: Partial<StoredPreset>, side: BarShape["side"], narrow: boolean, shown?: boolean | CapsuleId[]): BarState {
  const hiddenPercentages = shown === false ? [...PERCENTAGE_WIDGETS] : Array.isArray(shown) ? shown : undefined;
  const shape: BarShape = {
    side, length: "floating", thickness: 30, margin: 8, radius: 10, align: "centre", finish: "plain",
    start: ["frontApp", "ai"], centre: ["workspaces"], end: ["cpu", "memory", "battery", "volume", "network", "bluetooth", "clock"],
  };
  return {
    revision: 1, platform: "macos", panel: null,
    frontApp: { pid: 7, name: "Ghostty", bundleId: null, icon: null },
    display: {
      id: "local", notchWidth: 0, notchHeight: 0, notchOffset: 0, narrow, shape, hiddenPercentages,
      layout: side === "left" ? "rail-left" : side === "right" ? "rail-right" : side === "bottom" ? "bottom" : "capsules",
      widgets: [...shape.start, ...shape.centre, ...shape.end].map((id) => ({ id, enabled: true })),
      preset: { ...storedPreset(DEFAULT_PRESET), ...look },
    },
    workspaces: { managing: true, rows: [{ name: "1", displayId: "local", showing: true, windows: 1 }] },
  };
}

function draw(state: BarState, ai?: AiUsage) {
  const face = <BarFace state={state} />;
  const { container } = render(<SampleReadings>{ai ? <AiUsageReadings value={ai}>{face}</AiUsageReadings> : face}</SampleReadings>);
  return container.querySelector("main")!;
}

const READINGS: [RegExp, string][] = [
  [/^CPU: 18%/, "cpu"],
  [/^Memory: 62%/, "memory"],
  [/^Battery: 82%/, "battery"],
  [/^Volume: 60%/, "volume"],
  [/^AI usage: Claude: 64% left/, "ring"],
];

const CONNECTIONS: [RegExp, string][] = [
  [/^Network: /, "network"],
  [/^Bluetooth: /, "bluetooth"],
];

function expectConnectionIcons(bar: HTMLElement, stateIcons: boolean) {
  for (const [name, glyph] of CONNECTIONS) {
    const widget = within(bar).getByRole("button", { name });
    expect(widget.querySelector(`.bar-state-icon.bar-glyph-${glyph}`) !== null).toBe(stateIcons);
    expect(widget.querySelector(`.bar-device-icon.bar-${glyph}-icon`) === null).toBe(stateIcons);
  }
}

describe("percentages in the bar", () => {
  describe.each(THEMES)("under %s", (_, look) => {
    it.each(PLACES)("hidden, draws state icons with the values in their labels and tooltips %s", (_place, side, narrow) => {
      const bar = draw(barState(look, side, narrow, false));
      expect(bar.textContent).not.toContain("%");
      for (const [name, glyph] of READINGS) {
        const reading = within(bar).getByRole("button", { name });
        expect(reading.querySelector(`.bar-state-icon.bar-glyph-${glyph}`)).toBeTruthy();
        expect(reading.title).toMatch(/\d%/);
        expect(reading).toHaveTextContent("");
      }
      expectConnectionIcons(bar, true);
      expect(within(bar).getByRole("button", { name: /^Clock: 9:41/ })).toHaveTextContent(/9:?41/);
    });

    it.each(PLACES)("shown, or never chosen, draws the numbers unless the theme has none %s", (_place, side, narrow) => {
      for (const choice of [true, undefined]) {
        const bar = draw(barState(look, side, narrow, choice));
        const battery = within(bar).getByRole("button", { name: /^Battery: 82%/ });
        expect(battery.textContent).toBe(look.skin === "halo" ? "" : "82%");
        expectConnectionIcons(bar, look.skin === "halo");
        cleanup();
      }
    });
  });

  it.each(["byProvider", "numbers", "lowest"] as const)("hidden, draws AI usage as rings when it shows %s", (display) => {
    for (const [, look] of THEMES) {
      const bar = draw(barState(look, "top", false, false), usage({ display }));
      const reading = within(bar).getByRole("button", { name: /^AI usage: .*64% left/ });
      expect(reading.querySelector(".bar-glyph-ring .bar-glyph-arc")).toBeTruthy();
      expect(reading.textContent).not.toMatch(/\d/);
      cleanup();
    }
  });

  it.each([["the live bar", false], ["a still preview", true]])("redraws %s each time the setting changes", (_, still) => {
    const face = (shown: boolean) => <SampleReadings><BarFace still={still} state={barState({ skin: "monolith" }, "top", false, shown)} /></SampleReadings>;
    const { container, rerender } = render(face(true));
    const bar = container.querySelector("main")!;
    for (const shown of [false, true, false]) {
      rerender(face(shown));
      for (const [name] of READINGS) {
        const reading = within(bar).getByRole("button", { name });
        expect(reading.querySelector(".bar-state-icon") === null).toBe(shown);
        expect(reading.textContent!.includes("%")).toBe(shown);
      }
      expectConnectionIcons(bar, !shown);
    }
  });

  it.each(THEMES)("hides only the chosen widgets' numbers under %s, and keeps the icon-only widgets' own icons", (_, look) => {
    const bar = draw(barState(look, "top", false, ["cpu", "battery"]));
    const numbers = look.skin !== "halo";
    for (const [name, glyph] of READINGS) {
      const reading = within(bar).getByRole("button", { name });
      const hidden = glyph === "cpu" || glyph === "battery" || !numbers;
      if (glyph !== "ring") expect(reading.querySelector(`.bar-state-icon.bar-glyph-${glyph}`) !== null, glyph).toBe(hidden);
      expect(reading.textContent!.includes("%"), glyph).toBe(!hidden);
    }
    expectConnectionIcons(bar, !numbers);
  });

  it.each(PLACES)("draws Teams as a state icon only while percentages are hidden or the theme has none %s", (_, side, narrow) => {
    for (const [, look] of THEMES) {
      for (const choice of [false, true, undefined]) {
        const state = barState(look, side, narrow, choice);
        state.display.shape!.end.push("teams");
        state.display.widgets.push({ id: "teams", enabled: true });
        const teams = within(draw(state)).getByRole("button", { name: /^Teams/ });
        const stateIcon = choice === false || look.skin === "halo";
        expect(teams.querySelector(".bar-state-icon.bar-glyph-teams") !== null).toBe(stateIcon);
        expect(teams.querySelector(".bar-device-icon.bar-teams-icon") === null).toBe(stateIcon);
        cleanup();
      }
    }
  });

  it("sizes the icons to each theme's bar and cuts them out of its own surface", () => {
    const removeCss = applyCss("src/bar/bar.css", "src/bar/glyphs/glyphs.css", "src/bar/themes/themes.css");
    try {
      const tokens = (look: Partial<StoredPreset>) => {
        const style = getComputedStyle(draw(barState(look, "top", false, false)));
        const found = ["--glyph-size", "--glyph-surface"].map((name) => style.getPropertyValue(name).trim());
        cleanup();
        return found;
      };
      expect(tokens({ skin: "monolith" })).toEqual(["20px", "var(--theme-surface)"]);
      expect(tokens({ skin: "ember" })).toEqual(["18px", "var(--theme-segment)"]);
      expect(tokens({})[0]).toBe("20px");
      expect(tokens({ skin: "halo" })[0]).toBe("");
    } finally {
      removeCss();
    }
  });
});
