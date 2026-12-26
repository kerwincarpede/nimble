import { cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { applyCss } from "../../test/css";
import type { BarShape, BarState } from "../api";
import { BarFace } from "../BarFace";
import { DEFAULT_PRESET, storedPreset } from "../preset";
import { barPresetStyle, presetStyle } from "../presetStyle";
import { DeviceReadings } from "../device/deviceReadings";
import { DeviceReadingsContext } from "../device/useDeviceReading";
import { PanelHost } from "../panels/PanelHost";
import { SampleReadings } from "../SampleReadings";
import { AiUsageReadings } from "../ai-usage/AiUsageWidget";
import type { BenchNotchState } from "../bench/useBenchNotch";
import { usage } from "../ai-usage/fixtures";
import { THEMES, themeOf, themeTokens, themeTokensWith, type ThemeId } from "./themes";

afterEach(cleanup);

// The sizes the backend's styles.rs gives each theme on each edge; its
// every_theme_sits_on_every_edge test checks the same numbers.
const EDGES = {
  monolith: [{ thickness: 30, margin: 4, radius: 9 }, { thickness: 48, margin: 8, radius: 10 }],
  ember: [{ thickness: 28, margin: 1, radius: 0 }, { thickness: 44, margin: 1, radius: 0 }],
  halo: [{ thickness: 34, margin: 8, radius: 17 }, { thickness: 44, margin: 8, radius: 14 }],
  capsule: [{ thickness: 34, margin: 8, radius: 17 }, { thickness: 46, margin: 8, radius: 23 }],
  overdrive: [{ thickness: 30, margin: 1, radius: 0 }, { thickness: 46, margin: 1, radius: 0 }],
  orchid: [{ thickness: 34, margin: 10, radius: 17 }, { thickness: 46, margin: 10, radius: 18 }],
  folio: [{ thickness: 28, margin: 1, radius: 0 }, { thickness: 40, margin: 1, radius: 0 }],
  transit: [{ thickness: 40, margin: 1, radius: 0 }, { thickness: 48, margin: 1, radius: 0 }],
  tide: [{ thickness: 36, margin: 8, radius: 18 }, { thickness: 48, margin: 8, radius: 24 }],
} as const;

const LENGTHS = { monolith: "floating", ember: "full", halo: "fit", capsule: "fit", overdrive: "full", orchid: "islands", folio: "full", transit: "full", tide: "floating" } as const;

function themed(skin: ThemeId, side: BarShape["side"], rows = 4, managing = true): BarState {
  const vertical = side === "left" || side === "right";
  const edge = EDGES[skin][vertical ? 1 : 0];
  const shape: BarShape = {
    side, length: LENGTHS[skin], ...edge, align: "centre",
    finish: skin === "ember" ? "segments" : "plain",
    start: ["frontApp"], centre: ["workspaces"], end: ["cpu", "memory", "battery", "volume", "clock"],
  };
  return {
    revision: 1,
    frontApp: { pid: 7, name: "Ghostty", bundleId: "com.mitchellh.ghostty", icon: null },
    panel: null,
    platform: "macos",
    display: {
      id: "local", notchWidth: 0, notchHeight: 0, notchOffset: 0,
      layout: vertical ? (side === "left" ? "rail-left" : "rail-right") : side === "bottom" ? "bottom" : "capsules",
      narrow: false, shape,
      widgets: [...shape.start, ...shape.centre, ...shape.end].map((id) => ({ id, enabled: true })),
      preset: { ...storedPreset({ ...DEFAULT_PRESET, curFill: skin === "monolith" ? "ink" : "accent" }), skin },
    },
    workspaces: {
      managing,
      rows: Array.from({ length: rows }, (_, index) => ({
        name: String(index + 1), displayId: "local", showing: index === 0, windows: index < 2 ? 2 : 0,
      })),
    },
  };
}

/** A selector list's selectors, split only at top-level commas. */
function selectors(list: string): string[] {
  const parts = [""];
  let depth = 0;
  for (const char of list) {
    if (char === "(") depth += 1;
    if (char === ")") depth -= 1;
    if (char === "," && depth === 0) parts.push("");
    else parts[parts.length - 1] += char;
  }
  return parts;
}

const draw = (state: BarState, failure: string | null = null) =>
  render(<SampleReadings><BarFace state={state} failure={failure} /></SampleReadings>).container.querySelector("main")!;

describe("Workspace bar themes", () => {
  it("works out each theme's tokens once and keeps them", () => {
    for (const id of Object.keys(THEMES) as ThemeId[]) {
      const tokens = themeTokens(id);
      expect(themeTokens(id)).toBe(tokens);
      expect(Object.isFrozen(tokens)).toBe(true);
      expect(tokens["--theme-dark-ink"]).toBe(THEMES[id].palettes.dark.ink);
      expect(tokens["--theme-light-ink"]).toBe(THEMES[id].palettes.light.ink);
      expect(THEMES[id].wallpapers.map((wallpaper) => wallpaper.appearance).sort()).toEqual(["dark", "light"]);
    }
  });

  it("draws a preset without a theme, or with an unknown one, as it always has", () => {
    for (const skin of [undefined, "", "neon", 3]) {
      const look = presetStyle({ ...storedPreset(DEFAULT_PRESET), skin } as never);
      expect(look.data["data-skin"]).toBeUndefined();
      expect(Object.keys(look.style).some((key) => key.startsWith("--theme-"))).toBe(false);
    }
    expect(themeOf("ember")?.name).toBe("Ember");
    expect(themeOf("toString")).toBeNull();
  });

  it("does no token work when the current Workspace changes", () => {
    const before = presetStyle(themed("ember", "top").display.preset).style;
    const after = presetStyle(themed("ember", "top", 5).display.preset).style;
    expect(after["--theme-dark-surface"]).toBe(before["--theme-dark-surface"]);
    expect(themeTokens("ember")).toBe(themeTokens("ember"));
  });

  it.each([
    ["monolith", "top"], ["monolith", "bottom"], ["monolith", "left"], ["monolith", "right"],
    ["ember", "top"], ["ember", "bottom"], ["ember", "left"], ["ember", "right"],
  ] as const)("draws %s on the %s edge with its own current Workspace", (skin, side) => {
    const removeCss = applyCss("src/bar/bar.css", "src/bar/themes/themes.css");
    try {
      const bar = draw(themed(skin, side));
      expect(bar).toHaveAttribute("data-skin", skin);
      expect(bar).toHaveAttribute("data-side", side);
      const current = within(bar).getByRole("button", { current: true });
      const style = getComputedStyle(current);
      expect(style.background || style.backgroundColor).toContain("var(--bar-accent)");
    } finally {
      removeCss();
    }
  });

  it.each(["top", "left"] as const)("draws Ember's segments without underlines on the %s edge, the clock's a shade lighter", (side) => {
    const removeCss = applyCss("src/bar/bar.css", "src/bar/themes/themes.css");
    try {
      const state = themed("ember", side);
      state.display.shape = { ...state.display.shape!, start: ["frontApp", "ai"] };
      state.display.widgets = [...state.display.widgets, { id: "ai", enabled: true }];
      const bar = draw(state);
      const segment = (selector: string) => bar.querySelector(selector)!.closest(".bar-preset-zone > *")!;
      // jsdom computes no pseudo-elements, so read the ::before rules that reach each segment.
      const before = (element: Element, property: string) => Array.from(document.styleSheets)
        .flatMap((sheet) => Array.from(sheet.cssRules))
        .filter((rule): rule is CSSStyleRule => rule instanceof CSSStyleRule && rule.selectorText.includes("::before"))
        .filter((rule) => selectors(rule.selectorText).some((part) => {
          const [target, pseudo] = part.trim().split("::");
          return pseudo === "before" && element.matches(/[>+~ ]$/.test(target) ? `${target}*` : target);
        }))
        .map((rule) => rule.style.getPropertyValue(property))
        .filter(Boolean)
        .pop();
      for (const reading of [".bar-system-cpu", ".bar-device-battery", ".bar-ai-reading", ".bar-front-app"]) {
        expect(before(segment(reading), "box-shadow")).toBeUndefined();
      }
      expect(before(segment(".bar-device-clock"), "background")).toBe("var(--theme-segment-high)");
      expect(bar.querySelector(".bar-system-cpu")!.matches("[aria-expanded='true']")).toBe(false);
    } finally {
      removeCss();
    }
  });

  it.each(["monolith", "ember"] as const)("shows %s's +N overflow, management off and bar error", (skin) => {
    const bar = draw(themed(skin, "top", 12), "Window management is off.");
    expect(within(bar).getByRole("button", { name: "3 more Workspaces" })).toHaveTextContent("+3");
    expect(within(bar).getByRole("alert")).toHaveTextContent("Window management is off.");
    cleanup();
    draw(themed(skin, "top", 4, false));
    expect(screen.getByRole("img", { name: /Window management is off/ })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Workspace 1/ })).not.toBeInTheDocument();
  });

  it.each([
    ["monolith", "left", 1], ["monolith", "top", 4], ["ember", "right", 1], ["ember", "top", 4],
    [null, "left", 5], [null, "top", 5],
  ] as const)("limits AI usage By provider to %s's room on the %s edge, and every other theme shows each account", (skin, side, shown) => {
    const balance = (id: string, percent: number) => ({ id, provider: id, name: id, percent, tone: "ok" as const, stale: false, ageMinutes: null, limit: "Weekly" });
    const balances = [balance("claude", 64), balance("codex", 50), balance("copilot", 40), balance("gemini", 30), balance("zed", 20)];
    const state = themed(skin ?? "monolith", side);
    state.display.shape = { ...state.display.shape!, end: [...state.display.shape!.end, "ai"] };
    state.display.widgets = [...state.display.widgets, { id: "ai", enabled: true }];
    if (skin === null) state.display.preset = storedPreset(DEFAULT_PRESET);
    const bar = render(
      <SampleReadings>
        <AiUsageReadings value={usage({ display: "byProvider", summary: { ...usage().summary, balances } })}>
          <BarFace state={state} failure={null} />
        </AiUsageReadings>
      </SampleReadings>,
    ).container.querySelector("main")!;
    const reading = within(bar).getByRole("button", { name: /^AI usage: claude.*zed/ });
    expect(reading.querySelectorAll(".bar-ai-provider-balance")).toHaveLength(shown);
    const more = reading.querySelector(".bar-ai-more");
    if (shown < 5) expect(more).toHaveTextContent(`+${5 - shown}`);
    else expect(more).toBeNull();
  });

  it.each(["monolith", "ember", "halo", "capsule", "overdrive", "orchid", "folio", "transit", "tide"] as const)("hangs %s's Bench run from the camera, or under a bar without one", (skin) => {
    const shown = {
      id: 1, sequence: 1, profileId: "dev", profileName: "Dev", mode: "activate" as const, state: "running" as const,
      settled: 1, total: 3, failed: 0, unplaced: 0, unavailable: 0, layoutIssue: false, durationMs: 900,
    };
    const bench: BenchNotchState = {
      shown, caught: null, open: true, fastFlash: 0, nodeRef: { current: null },
      onPointerEnter: () => {}, onPointerLeave: () => {}, onFocus: () => {}, onBlur: () => {}, closeNow: () => {},
    };
    for (const notch of [32, 0]) {
      const state = themed(skin, "top", 5);
      state.display = { ...state.display, notchWidth: notch ? 180 : 0, notchHeight: notch };
      const { container, unmount } = render(<SampleReadings><BarFace state={state} failure={null} bench={bench} /></SampleReadings>);
      const run = container.querySelector<HTMLElement>(".bench-run")!;
      expect(within(run).getByRole("status", { name: /^Dev: / })).toBeInTheDocument();
      expect(run).toHaveClass(`sk-${skin}`);
      expect(run.hasAttribute("data-joined")).toBe(notch > 0);
      expect(run.style.getPropertyValue("--bench-notch")).toBe(notch ? "180px" : "78px");
      unmount();
    }
  });

  it("wraps a notched display's camera in Monolith's sleeve, the Workspaces split either side", () => {
    const state = themed("monolith", "top", 5);
    state.display = { ...state.display, notchWidth: 180, notchHeight: 32 };
    const bar = draw(state);
    const sleeve = within(bar).getByRole("navigation", { name: "Workspaces" });
    expect(sleeve).toHaveClass("bar-theme-sleeve");
    const [left, right] = sleeve.querySelectorAll(".bar-workspace-row");
    expect(Array.from(left.querySelectorAll("button"), (button) => button.getAttribute("aria-label"))).toEqual(["Workspace 1", "Workspace 2", "Workspace 3"]);
    expect(Array.from(right.querySelectorAll("button"), (button) => button.getAttribute("aria-label"))).toEqual(["Workspace 4", "Workspace 5"]);
    expect(bar.style.getPropertyValue("--sleeve-slots")).toBe("3");
    expect(bar.querySelector(".bar-preset-surface .bar-preset-workspaces")).toBeNull();
  });

  it("breaks Ember's Workspace segment round a notched display's camera, the readings at the ends", () => {
    const state = themed("ember", "top", 6);
    state.display = {
      ...state.display, notchWidth: 180, notchHeight: 32,
      shape: { ...state.display.shape!, start: ["frontApp"], centre: ["workspaces"], end: ["cpu", "memory", "battery", "volume", "clock"] },
    };
    const bar = draw(state);
    const left = within(bar).getByRole("navigation", { name: "Workspaces, left of the camera" });
    const right = within(bar).getByRole("navigation", { name: "Workspaces, right of the camera" });
    expect(left.closest(".bar-preset-start")).not.toBeNull();
    expect(right.closest(".bar-preset-end")).not.toBeNull();
    const labels = (nav: HTMLElement) => Array.from(nav.querySelectorAll("button"), (button) => button.getAttribute("aria-label"));
    expect(labels(left)).toEqual(["Workspace 1", "Workspace 2", "Workspace 3"]);
    expect(labels(right)).toEqual(["Workspace 4", "Workspace 5", "Workspace 6"]);
    const start = bar.querySelector(".bar-preset-start")!;
    expect(start.firstElementChild).not.toBe(left);
    expect(start.lastElementChild).toBe(left);
    expect(bar.querySelector(".bar-preset-end")!.firstElementChild).toBe(right);
  });

  it.each([
    ["monolith", "floating"], ["ember", "full"], ["halo", "fit"], ["capsule", "fit"], ["overdrive", "full"], ["orchid", "islands"], ["folio", "full"], ["transit", "full"], ["tide", "floating"],
  ] as const)("puts %s's centre either side of the camera, turning at the Workspaces", (skin, length) => {
    const state = themed("ember", "top", 4);
    state.display = {
      ...state.display, notchWidth: 180, notchHeight: 32, preset: { ...state.display.preset!, skin },
      shape: { ...state.display.shape!, length, start: ["cpu"], centre: ["battery", "workspaces", "clock"], end: ["memory"] },
    };
    const bar = draw(state);
    const beside = (side: string) => Array.from(bar.querySelectorAll(`[data-beside="${side}"]`));
    const [left, right] = [beside("left"), beside("right")];
    expect(left[0].querySelector(".bar-device-battery")).not.toBeNull();
    expect(right[right.length - 1].querySelector(".bar-device-clock")).not.toBeNull();
    expect(bar.querySelectorAll(".bar-device-battery, .bar-device-clock, .bar-system-reading")).toHaveLength(4);
    expect(bar.querySelectorAll(".bar-workspace")).toHaveLength(4);
    if (skin !== "monolith") {
      expect(left[1]).toBe(within(bar).getByRole("navigation", { name: "Workspaces, left of the camera" }));
      expect(right[0]).toBe(within(bar).getByRole("navigation", { name: "Workspaces, right of the camera" }));
    }
    expect(bar.querySelector(".bar-preset-centre .bar-cap")).toBeNull();
  });

  it.each([
    ["monolith", "#000"],
    ["ember", "#000"],
  ] as const)("draws %s's notch housing at the top of a display without a camera, laid out as round a real one", (skin, colour) => {
    const removeCss = applyCss("src/bar/bar.css", "src/bar/themes/themes.css");
    try {
      const state = themed(skin, "top", 4);
      state.display = {
        ...state.display, notchWidth: 185, notchHeight: 32, drawnNotch: true,
        shape: { ...state.display.shape!, centre: [], end: ["workspaces", "cpu", "memory", "battery", "volume", "clock"] },
      };
      const bar = draw(state);
      expect(bar).toHaveAttribute("data-notch");
      const housing = bar.querySelector(".bar-drawn-notch")!;
      expect(housing).toHaveAttribute("aria-hidden", "true");
      const look = getComputedStyle(housing);
      expect([look.position, look.top, look.width, look.height]).toEqual(["absolute", "0px", "var(--bar-camera-width)", "var(--notch-height)"]);
      expect(look.borderRadius).toBe("0 0 10px 10px");
      expect(getComputedStyle(bar).getPropertyValue("--theme-notch").trim()).toBe(colour);
      expect(bar.style.getPropertyValue("--bar-camera-width")).toBe("185px");
    } finally {
      removeCss();
    }
  });

  it("draws no housing over a real camera, nor away from the top", () => {
    const real = themed("monolith", "top", 4);
    real.display = { ...real.display, notchWidth: 185, notchHeight: 32 };
    expect(draw(real).querySelector(".bar-drawn-notch")).toBeNull();
    cleanup();
    const bottom = themed("ember", "bottom", 4);
    bottom.display = { ...bottom.display, drawnNotch: true };
    expect(draw(bottom).querySelector(".bar-drawn-notch")).toBeNull();
  });

  it("draws no Monolith sleeve when the display turned the Workspaces off", () => {
    const state = themed("monolith", "top", 5);
    state.display = {
      ...state.display, notchWidth: 180, notchHeight: 32,
      shape: { ...state.display.shape!, centre: [] },
      widgets: state.display.widgets.map((widget) => widget.id === "workspaces" ? { ...widget, enabled: false } : widget),
    };
    const bar = draw(state);
    expect(bar.querySelector(".bar-theme-sleeve")).toBeNull();
    expect(within(bar).queryByRole("navigation", { name: /Workspaces/ })).not.toBeInTheDocument();
  });

  it("draws Ember in its own face, not the look's", () => {
    const look = presetStyle(themed("ember", "top").display.preset);
    expect(look.style["--bar-ui"]).toBe(THEMES.ember.font);
    expect(look.style["--bar-ui"]).toContain("Geist Mono");
    const bar = draw(themed("ember", "top"));
    expect(bar.style.getPropertyValue("--bar-ui")).toBe(THEMES.ember.font);
  });

  it("keeps selected text legible and honours explicit foreground and meter colours", () => {
    const tokens = themeTokensWith("ember", {
      dark: { accent: "#fceaaa", meter: "#ddaaff" },
      light: { accent: "#612233" },
    });
    expect(tokens["--theme-dark-on-accent"]).toBe("#000");
    expect(tokens["--theme-light-on-accent"]).toBe("#fff");
    expect(tokens["--theme-dark-meter"]).toBe("#ddaaff");
    expect(themeTokensWith("ember", { light: { accent: "#612233", onAccent: "#ffeedd" } })["--theme-light-on-accent"]).toBe("#ffeedd");
  });

  it.each([
    ["#fb0", "#000"],
    ["#114f", "#fff"],
    ["#14145acc", "#fff"],
    ["rgb(20 20 90)", "#fff"],
    ["rgba(255, 176, 0, 0.9)", "#000"],
    ["rgb(100% 90% 20%)", "#000"],
    ["hsl(240 60% 20%)", "#fff"],
    ["hsl(-300deg 100% 50%)", "#000"],
    ["oklch(0.8 0.17 75)", "#000"],
    ["oklch(30% 0.12 0.75turn)", "#fff"],
    ["oklab(0.9 none 0.1)", "#000"],
    ["OKLAB(0.25 0 -0.1)", "#fff"],
  ])("chooses text that reads on the accent %s", (accent, ink) => {
    for (const appearance of ["dark", "light"] as const) {
      expect(themeTokensWith("ember", { [appearance]: { accent } })[`--theme-${appearance}-on-accent`]).toBe(ink);
    }
  });

  it("keeps the theme's own text colour over an accent it can't read", () => {
    const own = themeTokensWith("ember", {})["--theme-dark-on-accent"];
    for (const accent of ["#ffb00", "rgb(1 2)", "rgb(a b c)"]) {
      expect(themeTokensWith("ember", { dark: { accent } })["--theme-dark-on-accent"]).toBe(own);
    }
  });

  it("takes a theme file's colours and panel blur over the theme's, and ignores what it cannot use", () => {
    const stored = {
      ...themed("ember", "top").display.preset!,
      dark: { accent: "#ffb000", ink: "url(evil)", nonsense: "#000" },
      light: { surface: "rgb(240 230 220)" },
      panelBlur: 1200,
    };
    const style = presetStyle(stored).style;
    expect(style["--theme-dark-meter"]).toBe("#ffb000");
    expect(style["--theme-dark-chart"]).toBe("#ffb000");
    expect(style["--theme-dark-accent"]).toBe("#ffb000");
    expect(style["--theme-dark-ink"]).toBe(THEMES.ember.palettes.dark.ink);
    expect(style["--theme-light-surface"]).toBe("rgb(240 230 220)");
    expect(style["--theme-panel-blur"]).toBe("12px");
    expect(Object.keys(style).some((key) => key.includes("nonsense"))).toBe(false);
    expect(themeTokensWith("ember", { dark: { accent: "#ffb000" } })).toBe(themeTokensWith("ember", { dark: { accent: "#ffb000" } }));
    expect(themeTokensWith("ember", {})).toBe(themeTokens("ember"));
  });

  it.each(["left", "right", "bottom"] as const)("leaves Monolith's Workspaces to its notch tab on the %s edge of a notched display", (side) => {
    const state = themed("monolith", side);
    state.display = { ...state.display, notchWidth: 180, notchHeight: 32 };
    const bar = draw(state);
    expect(within(bar).queryByRole("navigation", { name: "Workspaces" })).not.toBeInTheDocument();
    expect(within(bar).getByRole("button", { name: /^CPU/ })).toBeInTheDocument();
    cleanup();
    const tab = themed("monolith", side);
    tab.display = { ...tab.display, notchWidth: 180, notchHeight: 32, layout: "notch-tab", shape: undefined };
    const drawn = draw(tab);
    expect(within(drawn).getByRole("navigation", { name: "Workspaces" })).toBeInTheDocument();
  });

  it.each([
    ["monolith", "top"], ["monolith", "bottom"], ["monolith", "left"], ["monolith", "right"],
    ["ember", "top"], ["ember", "bottom"], ["ember", "left"], ["ember", "right"],
  ] as const)("draws %s's bar error on the %s edge in a capsule of its own at the end of the bar", (skin, side) => {
    const bar = draw(themed(skin, side), "Window management is off.");
    const alert = within(bar).getByRole("alert");
    expect(alert).toHaveAttribute("title", "Window management is off.");
    const capsule = alert.parentElement!;
    expect(capsule).toHaveClass("bar-cap", "bar-error-cap");
    expect(capsule.parentElement).toHaveClass("bar-preset-zone", "bar-preset-end");
    expect(capsule).toBe(capsule.parentElement!.lastElementChild);
    expect(alert.querySelector("svg, .i")).toBeTruthy();
  });

  it.each(["monolith", "ember"] as const)("keeps %s's Workspaces in the middle place down a side, as the page shows them", (skin) => {
    for (const side of ["left", "right"] as const) {
      const bar = draw(themed(skin, side));
      expect(bar.querySelector(".bar-preset-centre")).toContainElement(within(bar).getByRole("navigation", { name: "Workspaces" }));
      expect(bar.querySelector(".bar-preset-start .bar-front-app")).toBeTruthy();
      cleanup();
    }
  });

  it.each([
    ["monolith", "left"], ["monolith", "right"], ["ember", "left"], ["ember", "right"],
  ] as const)("gives %s's bar error icon its full size on the %s rail", (skin, side) => {
    const removeCss = applyCss("src/bar/bar.css", "src/bar/themes/themes.css");
    try {
      const alert = within(draw(themed(skin, side), "Window management is off.")).getByRole("alert");
      const icon = getComputedStyle(alert.querySelector(".i")!);
      expect(icon.flexShrink).toBe("0");
      expect(icon.width).toBe("16px");
      expect(icon.height).toBe("16px");
      // The rail's own width, not a share of it, bounds the capsule.
      expect(getComputedStyle(alert).maxWidth).toBe("none");
    } finally {
      removeCss();
    }
  });

  // jsdom lays nothing out, so this checks the rules that keep the zones
  // apart at 1440 pt: the end zone has only the room the centred Workspaces
  // leave it, and the error capsule is the one part of it that shrinks.
  it.each([
    ["monolith", "top"], ["monolith", "bottom"], ["ember", "top"], ["ember", "bottom"],
  ] as const)("keeps %s's end zone off the Workspaces on the %s edge while the bar error shows", (skin, side) => {
    const removeCss = applyCss("src/bar/bar.css", "src/bar/themes/themes.css");
    try {
      const bar = draw(themed(skin, side, 6), "Window management is off because another window manager is running.");
      bar.style.width = "1440px";
      const surface = bar.querySelector(".bar-preset-surface")!;
      const surfaceStyle = getComputedStyle(surface);
      expect(surfaceStyle.display).toBe("grid");
      expect(surfaceStyle.gridTemplateColumns).toBe("minmax(0, 1fr) auto minmax(0, 1fr)");

      const centre = getComputedStyle(surface.querySelector(".bar-preset-centre")!);
      expect(centre.position).toBe("static");
      expect(centre.gridColumn).toBe("2");
      expect(within(surface.querySelector<HTMLElement>(".bar-preset-centre")!).getAllByRole("button", { name: /^Workspace \d/ })).toHaveLength(6);

      const end = surface.querySelector(".bar-preset-end")!;
      const endStyle = getComputedStyle(end);
      expect(endStyle.gridColumn).toBe("3");
      expect(endStyle.maxWidth).toBe("100%");
      expect(getComputedStyle(surface.querySelector(".bar-preset-start")!).gridColumn).toBe("1");

      const caps = Array.from(end.children);
      const problem = caps[caps.length - 1];
      expect(problem).toHaveClass("bar-error-cap");
      for (const cap of caps.slice(0, -1)) expect(getComputedStyle(cap).flexShrink).toBe("0");
      const problemStyle = getComputedStyle(problem);
      expect(problemStyle.flexShrink).toBe("1");
      expect(problemStyle.minWidth).toMatch(/^calc\(var\(--error-least\) \+ \d+px\)$/);
      expect(getComputedStyle(problem.querySelector(".bar-error")!).minWidth).toBe("0px");
    } finally {
      removeCss();
    }
  });

  it.each([
    ["monolith", "top"], ["monolith", "bottom"], ["ember", "top"], ["ember", "bottom"],
  ] as const)("ends %s's long bar error on the %s edge in an ellipsis, the whole of it in the tooltip", (skin, side) => {
    const removeCss = applyCss("src/bar/bar.css", "src/bar/themes/themes.css");
    try {
      const failure = "Window management is off.";
      const alert = within(draw(themed(skin, side), failure)).getByRole("alert");
      expect(alert).toHaveAttribute("title", failure);
      expect(getComputedStyle(alert.querySelector(".i")!).flexShrink).toBe("0");
      const text = alert.querySelector(".bar-error-text")!;
      expect(text).toHaveTextContent(failure);
      const style = getComputedStyle(text);
      expect(style.textOverflow).toBe("ellipsis");
      expect(style.overflow).toBe("hidden");
      expect(style.whiteSpace).toBe("nowrap");
      expect(style.minWidth).toBe("0px");
    } finally {
      removeCss();
    }
  });

  it.each(["monolith", "ember"] as const)("draws a low battery's value in %s's bad tone with its icon", (skin) => {
    const removeCss = applyCss("src/bar/device/device.css", "src/bar/bar.css", "src/bar/themes/themes.css");
    try {
      const readings = new DeviceReadings();
      readings.observe({
        revision: 1,
        clock: { time: "9:41", minuteMs: Date.UTC(2026, 5, 9, 9, 41), offsetSeconds: 0, firstWeekday: 1 },
        battery: { percent: 15, power: { kind: "discharging", minutes: 40 } },
        audio: null,
        displayAwake: null,
      });
      const bar = render(
        <SampleReadings><DeviceReadingsContext.Provider value={readings}><BarFace state={themed(skin, "top")} failure={null} /></DeviceReadingsContext.Provider></SampleReadings>,
      ).container.querySelector("main")!;
      const battery = within(bar).getByRole("button", { name: /^Battery/ });
      expect(battery).toHaveAttribute("data-power", "low");
      expect(battery).toHaveTextContent("15%");
      expect(getComputedStyle(battery).color).toBe("var(--theme-bad)");
    } finally {
      removeCss();
    }
  });

  it("hides a side bar's error text but keeps it for screen readers", () => {
    const bar = draw(themed("ember", "left"), "The Workspace bar could not take the keyboard.");
    const alert = within(bar).getByRole("alert");
    expect(alert.querySelector(".visually-hidden")).toHaveTextContent("The Workspace bar could not take the keyboard.");
  });

  it("gives panels the theme's surface, chart, meter, tone and pace tokens, leaving the original themes alone", () => {
    for (const id of ["monolith", "ember"] as const) {
      const tokens = themeTokens(id);
      for (const appearance of ["dark", "light"] as const) {
        const palette = THEMES[id].palettes[appearance];
        for (const [name, value] of [["panel", palette.panel], ["chart", palette.chart], ["meter", palette.meter], ["pace", palette.pace], ["track", palette.track], ["line", palette.line], ["ok", palette.ok], ["warn", palette.warn], ["bad", palette.bad]]) {
          expect(tokens[`--theme-${appearance}-${name}`]).toBe(value);
        }
      }
    }
    const removeCss = applyCss("src/bar/panels/panels.css", "src/bar/themes/theme-panels.css");
    try {
      const plain = render(<main className="workspace-bar bar-preset"><section className="bar-panel" /></main>).container.querySelector(".bar-panel")!;
      expect(getComputedStyle(plain).getPropertyValue("--p-surface").trim()).toBe("");
    } finally {
      removeCss();
    }
  });

  it.each([
    ["monolith", "top"], ["monolith", "bottom"], ["monolith", "left"], ["monolith", "right"],
    ["ember", "top"], ["ember", "bottom"], ["ember", "left"], ["ember", "right"],
  ] as const)("opens %s's panels from the %s edge in the theme's panel colours", async (skin, side) => {
    const removeCss = applyCss("src/bar/panels/panels.css", "src/bar/themes/theme-panels.css");
    try {
      const state = themed(skin, side);
      const detail = (
        <PanelHost panel={{ id: "clock", session: 1, width: 312, height: 400, inset: 24, lastStart: 0, overview: null }}
          displayId="local" layout={state.display.layout} trigger={null} onSwitch={() => {}} />
      );
      const bar = render(<SampleReadings><BarFace state={state} failure={null} detail={detail} /></SampleReadings>).container.querySelector("main")!;
      const panel = await within(bar).findByRole("dialog");
      expect(bar).toHaveAttribute("data-side", side);
      const style = getComputedStyle(panel);
      expect(style.getPropertyValue("--p-surface").trim()).toBe("var(--theme-dark-panel)");
      expect(style.getPropertyValue("--p-pace").trim()).toBe("var(--theme-dark-pace)");
      expect(style.getPropertyValue("--chart-top").trim()).toBe("var(--p-chart)");
      expect(style.animationName).not.toContain("wipe");
    } finally {
      removeCss();
    }
  });

  it("marks a narrow themed bar so the AI capsule drops its extras", () => {
    const state = themed("monolith", "top");
    state.display = { ...state.display, narrow: true };
    expect(draw(state)).toHaveAttribute("data-narrow");
    cleanup();
    expect(draw(themed("monolith", "top"))).not.toHaveAttribute("data-narrow");
  });

  it("turns a behind-pace AI meter amber under a theme, and keeps Monolith's memory parts apart", () => {
    const removeCss = applyCss("src/bar/ai-usage/ai-usage-panel.css", "src/bar/themes/theme-panels.css");
    try {
      const { container } = render(
        <main className="workspace-bar bar-preset" data-skin="monolith">
          <section className="bar-panel">
            <ul><li className="bar-ai-limit" data-tone="ok" data-behind="true"><span className="bar-ai-fill" /></li>
              <li className="bar-ai-limit" data-tone="ok"><span className="bar-ai-fill" /></li></ul>
            <div className="bar-system-card">{["apps", "wired", "compressed", "cached"].map((part) => <span key={part} data-part={part} />)}</div>
          </section>
        </main>,
      );
      const [behind, keeping] = container.querySelectorAll(".bar-ai-fill");
      expect(getComputedStyle(behind).background || getComputedStyle(behind).backgroundColor).toContain("var(--p-warn)");
      expect(getComputedStyle(keeping).background || getComputedStyle(keeping).backgroundColor).toContain("var(--p-good)");
      const parts = Array.from(container.querySelectorAll("[data-part]"), (part) => getComputedStyle(part).getPropertyValue("--memory-part").trim());
      expect(new Set(parts).size).toBe(4);
      expect(parts.every((part) => part.includes("var(--p-ink)"))).toBe(true);
    } finally {
      removeCss();
    }
  });

  it("declares every shipped theme's default tokens in CSS and only inlines overrides on the bar", () => {
    const removeCss = applyCss("src/bar/bar.css", "src/bar/themes/themes.css", "src/bar/themes/capsule.css", "src/bar/themes/overdrive.css", "src/bar/themes/orchid.css", "src/bar/themes/folio.css", "src/bar/themes/transit.css", "src/bar/themes/tide.css");
    try {
      for (const id of Object.keys(THEMES) as ThemeId[]) {
        const bar = draw(themed(id, "top"));
        const computed = getComputedStyle(bar);
        const tidy = (value: string) => value.trim().replace(/\s*([,/])\s*/g, "$1");
        for (const [token, expected] of Object.entries(themeTokens(id))) {
          expect(tidy(computed.getPropertyValue(token)), `${id} ${token}`).toBe(tidy(expected));
          expect(bar.style.getPropertyValue(token), `${id} ${token} inline`).toBe("");
        }
        cleanup();
      }
      const plain = themed("monolith", "top");
      plain.display = { ...plain.display, preset: storedPreset(DEFAULT_PRESET) };
      const plainBar = draw(plain);
      const plainComputed = getComputedStyle(plainBar);
      const tidy = (value: string) => value.trim().replace(/\s*([,/])\s*/g, "$1");
      for (const [token, expected] of Object.entries(presetStyle(storedPreset(DEFAULT_PRESET)).style)) {
        expect(tidy(plainComputed.getPropertyValue(token)), `default ${token}`).toBe(tidy(expected));
        expect(plainBar.style.getPropertyValue(token), `default ${token} inline`).toBe("");
      }
      cleanup();
      const overridden = barPresetStyle({ ...themed("ember", "top").display.preset!, dark: { accent: "#ffb000" }, panelBlur: 1200 }).style;
      expect(overridden["--theme-dark-accent"]).toBe("#ffb000");
      expect(overridden["--theme-panel-blur"]).toBe("12px");
      expect(overridden["--theme-dark-ink"]).toBeUndefined();
    } finally {
      removeCss();
    }
  });
});
