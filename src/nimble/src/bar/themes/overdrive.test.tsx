import { cleanup, render, within } from "@testing-library/react";
import type { ReactNode } from "react";
import { afterEach, describe, expect, it } from "vitest";
import { apart, contrast, mix, VISIONS } from "../../test/colour";
import { applyCss, readCss } from "../../test/css";
import { AiUsageReadings } from "../ai-usage/AiUsageWidget";
import type { AiBalance } from "../ai-usage/api";
import { usage } from "../ai-usage/fixtures";
import type { BarShape, BarState, LayoutNotice } from "../api";
import { BarFace } from "../BarFace";
import { DEFAULT_PRESET, storedPreset } from "../preset";
import { SampleReadings } from "../SampleReadings";
import type { SystemReading } from "../system/api";
import { HistoryChart } from "../system/HistoryChart";
import { SystemReadings } from "../system/SystemWidget";
import palettes from "./palettes.json";
import { THEMES } from "./themes";
import { PERCENTAGE_WIDGETS } from "../widgets";

afterEach(cleanup);

const END = ["cpu", "memory", "battery", "volume", "clock"];

function overdrive({ side = "top", notch = 0, percentages = true }: { side?: BarShape["side"]; notch?: number; percentages?: boolean } = {}): BarState {
  const rail = side === "left" || side === "right";
  const shape: BarShape = {
    side, length: "full", thickness: rail ? 46 : notch || 30, margin: 0, radius: 0, align: "centre", finish: "plain",
    start: notch ? ["workspaces", "ai", "frontApp"] : ["workspaces", "ai"], centre: notch ? [] : ["frontApp"], end: END,
  };
  return {
    revision: 1,
    frontApp: { pid: 7, name: "Ghostty", bundleId: "com.mitchellh.ghostty", icon: null },
    panel: null,
    platform: "macos",
    display: {
      id: "local", notchWidth: notch ? 185 : 0, notchHeight: notch, notchOffset: 0,
      layout: rail ? `rail-${side}` : side === "bottom" ? "bottom" : "full", narrow: false, shape, hiddenPercentages: percentages ? undefined : [...PERCENTAGE_WIDGETS],
      widgets: [...shape.start, ...shape.centre, ...shape.end].map((id) => ({ id, enabled: true })),
      preset: { ...storedPreset({ ...DEFAULT_PRESET, cur: "pill", curFill: "accent", effects: "snap" }), skin: "overdrive" },
    },
    workspaces: {
      managing: true,
      rows: Array.from({ length: 5 }, (_, index) => ({
        name: String(index + 1), displayId: "local", showing: index === 1, windows: index < 3 ? 2 : 0,
      })),
    },
  };
}

const balance = (id: string, percent: number | null, tone: AiBalance["tone"]): AiBalance =>
  ({ id, provider: id, name: id, percent, tone, stale: false, ageMinutes: 1, limit: "Weekly" });

function Readings({ system, children }: { system?: Partial<SystemReading>; children: ReactNode }) {
  const balances = [balance("claude", 58, "ok"), balance("codex", 8, "bad"), balance("copilot", null, "ok")];
  return (
    <SampleReadings>
      <SystemReadings value={{ revision: 1, cpuPercent: 23, cpuHistory: [], memory: { usedBytes: 14, totalBytes: 24, usedPercent: 59 }, detail: null, ...system }}>
        <AiUsageReadings value={usage({ display: "byProvider", summary: { ...usage().summary, balances } })}>{children}</AiUsageReadings>
      </SystemReadings>
    </SampleReadings>
  );
}

const draw = (state: BarState, system?: Partial<SystemReading>, notice?: LayoutNotice) =>
  render(
    <Readings system={system}><BarFace state={state} notice={notice ? { shown: notice, open: true } : undefined} /></Readings>,
  ).container.querySelector("main")!;

const meters = (element: Element) =>
  Array.from(element.querySelectorAll<HTMLElement>(".bar-segments"), (meter) => [meter.style.getPropertyValue("--v"), meter.dataset.level ?? null]);

const PALETTES = [["Original", THEMES.overdrive.palettes], ...Object.entries(palettes.overdrive)] as const;
const SIDES = PALETTES.flatMap(([name, palette]) => (["dark", "light"] as const).map((mode) => [name, mode, palette[mode]] as const));

const WARN_FILL_PERCENT = 66;
const WARN_FILL_AMBER = "#f5a800";

describe("Overdrive", () => {
  it("draws load as segments beside the numbers, and marks a busy processor", () => {
    const bar = draw(overdrive(), { cpuPercent: 94 });
    const cpu = within(bar).getByRole("button", { name: "CPU: 94%" });
    expect(meters(cpu)).toEqual([["94", "critical"]]);
    expect(cpu.querySelector(".bar-system-value")).not.toBeNull();
    expect(meters(within(bar).getByRole("button", { name: "Memory: 59%" }))[0][0]).toBe("59");
    cleanup();
    const calm = draw(overdrive(), { cpuPercent: 74 });
    expect(meters(within(calm).getByRole("button", { name: "CPU: 74%" }))).toEqual([["74", "warning"]]);
  });

  it("ends the red of a full meter inside the meter, so WebKit draws the segments under it", () => {
    const css = readCss("src/bar/themes/overdrive.css");
    const stop = /\[data-level="critical"\] \{\s*background:\s*linear-gradient\(.*var\(--theme-bad\) 0 (.+), transparent 0\),/.exec(css)![1];
    const width = 40;
    const sum = stop.replace(/var\(--seg-gap\)/g, "2").replace(/var\(--(lit|segs)\)/g, "8")
      .replace(/100%/g, String(width)).replace(/px/g, "").replace("min(", "Math.min(").replace("calc(", "(");
    expect(sum).toMatch(/^[\d\s+*/().,-]*(Math\.min)?[\d\s+*/().,-]*$/);
    expect(new Function(`return ${sum}`)()).toBeLessThanOrEqual(width);
  });

  it("gives each AI account its own meter, unlit without a reading", () => {
    const usageButton = within(draw(overdrive())).getByRole("button", { name: /^AI usage/ });
    expect(meters(usageButton)).toEqual([["58", "ok"], ["8", "bad"], ["0", "ok"]]);
    expect(usageButton).toHaveTextContent("58%");
    expect(usageButton).toHaveTextContent("—");
  });

  it("keeps the meters and drops the numbers when percentages are off, with the values in the tooltips", () => {
    const bar = draw(overdrive({ percentages: false }));
    expect(bar.textContent).not.toContain("%");
    expect(bar.querySelector(".bar-system-value")).toBeNull();
    const cpu = within(bar).getByRole("button", { name: /^CPU: 23%/ });
    expect(meters(cpu)).toEqual([["23", "normal"]]);
    expect(cpu).toHaveAttribute("title", expect.stringContaining("23%"));
    expect(meters(within(bar).getByRole("button", { name: /^AI usage/ }))).toHaveLength(3);
  });

  it("leaves the other themes without meters", () => {
    for (const skin of ["monolith", "ember", "halo"]) {
      const state = overdrive();
      state.display.preset = { ...state.display.preset!, skin };
      expect(meters(draw(state)), skin).toEqual([]);
      cleanup();
    }
  });

  it("runs past the camera in one band, the Workspaces whole and the front app beside it", () => {
    const bar = draw(overdrive({ notch: 32 }));
    const workspaces = within(bar).getByRole("navigation", { name: "Workspaces" });
    expect(within(workspaces).getAllByRole("button")).toHaveLength(5);
    const start = bar.querySelector(".bar-preset-start")!;
    expect(start.firstElementChild).toContainElement(workspaces);
    expect(start.lastElementChild!.querySelector(".bar-front-app")).not.toBeNull();
  });

  it("marks the current Workspace with the accent on every edge", () => {
    const removeCss = applyCss("src/bar/bar.css", "src/bar/themes/themes.css", "src/bar/themes/overdrive.css");
    try {
      for (const side of ["top", "bottom", "left", "right"] as const) {
        const bar = draw(overdrive({ side }));
        const current = within(bar).getByRole("button", { current: true });
        expect(current, side).toHaveAccessibleName("Workspace 2");
        expect(getComputedStyle(current).color, side).toBe("var(--bar-on-accent)");
        cleanup();
      }
    } finally {
      removeCss();
    }
  });

  it("keeps a layout notice by the Workspaces on a notched display, clear of the readings", () => {
    const notice: LayoutNotice = { previous: "tiles", layout: "accordion", zoneLayoutName: null, cycle: ["tiles", "accordion"], style: "bar", stayMs: 1200 };
    const card = () => document.querySelector(".bar-notice")!;
    draw(overdrive({ notch: 32 }), undefined, notice);
    expect(card()).not.toHaveAttribute("data-camera");
    cleanup();
    const ember = overdrive({ notch: 32 });
    ember.display.preset = { ...ember.display.preset!, skin: "ember" };
    draw(ember, undefined, notice);
    expect(card()).toHaveAttribute("data-camera");
  });

  it.each(["overdrive", "ember"])("leaves room beside the camera for the slant of %s's marker", (skin) => {
    const removeCss = applyCss("src/bar/bar.css", "src/bar/themes/themes.css", "src/bar/themes/overdrive.css");
    try {
      const state = overdrive({ notch: 38 });
      state.display.preset = { ...state.display.preset!, skin };
      const bar = draw(state);
      const slant = (38 / 2) * Math.tan((17 * Math.PI) / 180);
      const room = (end: string, side: "paddingInlineStart" | "paddingInlineEnd") =>
        Number.parseFloat(getComputedStyle(bar.querySelector(`.bar-preset-${end}`)!)[side]);
      expect(room("start", "paddingInlineEnd")).toBeGreaterThan(slant);
      expect(room("end", "paddingInlineStart")).toBeGreaterThan(slant);
    } finally {
      removeCss();
    }
  });

  it("draws a history as thirty columns with the peak marked, newest last", () => {
    const chart = (skin: string, samples: number[]) =>
      render(<main data-skin={skin}><HistoryChart label="CPU history" samples={samples} scale={["100%"]} describe={(value) => `${value}%`} marks /></main>).container;
    const columns = chart("overdrive", [10, 80, 30]).querySelectorAll<HTMLElement>(".bar-system-columns i");
    expect(columns).toHaveLength(30);
    expect(Array.from(columns, (column) => column.style.getPropertyValue("--v")).slice(-4)).toEqual(["0", "10", "80", "30"]);
    expect(Array.from(columns).findIndex((column) => column.hasAttribute("data-peak"))).toBe(28);
    cleanup();
    expect(chart("ember", [10, 80, 30]).querySelector(".bar-system-columns")).toBeNull();
  });
});

describe("Overdrive's palettes", () => {
  it("adds five palettes to the original, each a full set of colours", () => {
    expect(Object.keys(palettes.overdrive)).toEqual(["Gulf", "Paddock", "Volt", "Afterglow", "Chrome"]);
    const keys = Object.keys(THEMES.overdrive.palettes.dark).sort();
    for (const [name, mode, colours] of SIDES) expect(Object.keys(colours).sort(), `${name} ${mode}`).toEqual(keys);
  });

  it.each(SIDES)("keeps text, icons and meters legible in %s %s", (_name, _mode, colours) => {
    for (const ground of [colours.surface, colours.panel, colours.fill]) {
      for (const text of ["ink", "inkMuted", "ok", "warn", "bad"] as const) {
        expect(contrast(colours[text], ground), `${text} on ${ground}`).toBeGreaterThanOrEqual(4.5);
      }
    }
    expect(contrast(colours.onAccent, colours.accent)).toBeGreaterThanOrEqual(4.5);
    for (const mark of ["accent", "chart", "meter", "pace"] as const) {
      for (const ground of [colours.surface, colours.segment, colours.segmentHigh]) expect(contrast(colours[mark], ground), `${mark} on ${ground}`).toBeGreaterThanOrEqual(3);
    }
  });

  it.each(SIDES)("keeps warning cells legible in %s %s", (_name, mode, colours) => {
    const fill = mode === "dark" ? colours.warn : mix(colours.warn, WARN_FILL_PERCENT / 100, WARN_FILL_AMBER);
    for (const ground of [colours.surface, colours.segment]) expect(contrast(fill, ground), ground).toBeGreaterThanOrEqual(3);
  });

  it.each(SIDES)("tells ok, warn, bad and the accent apart in %s %s, colour-blind or not", (_name, _mode, colours) => {
    for (const vision of VISIONS) {
      for (const [one, other] of [["ok", "warn"], ["ok", "bad"], ["warn", "bad"]] as const) {
        expect(apart(colours[one], colours[other], vision), `${one} and ${other}, ${vision}`).toBeGreaterThan(.075);
      }
      expect(apart(colours.accent, colours.warn, vision), `accent and warn, ${vision}`).toBeGreaterThan(.065);
    }
  });

  it("uses the warning cell colour the tests measure", () => {
    const removeCss = applyCss("src/bar/themes/overdrive.css");
    try {
      const rules = Array.from(document.styleSheets).flatMap((sheet) => Array.from(sheet.cssRules));
      const light = rules.filter((rule): rule is CSSMediaRule => rule instanceof CSSMediaRule && rule.conditionText.includes("light"));
      const fills = light.flatMap((rule) => Array.from(rule.cssRules) as CSSStyleRule[]).map((rule) => rule.style.getPropertyValue("--od-warn").replace(/\s*,\s*/g, ", ").trim()).filter(Boolean);
      expect(fills).toEqual([`color-mix(in srgb, var(--theme-warn) ${WARN_FILL_PERCENT}%, ${WARN_FILL_AMBER})`]);
    } finally {
      removeCss();
    }
  });
});
