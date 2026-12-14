import { cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { applyCss } from "../../test/css";
import type { BarShape, BarState } from "../api";
import { BarFace } from "../BarFace";
import { DEFAULT_PRESET, storedPreset } from "../preset";
import { presetStyle } from "../presetStyle";
import { SampleReadings } from "../SampleReadings";
import { THEMES, themeOf, themeTokens, type ThemeId } from "./themes";

afterEach(cleanup);

function themed(skin: ThemeId, side: BarShape["side"], rows = 4, managing = true): BarState {
  const vertical = side === "left" || side === "right";
  const edge = THEMES[skin].edges[vertical ? "vertical" : "horizontal"];
  const shape: BarShape = {
    side, length: skin === "ember" ? "full" : "floating", ...edge, align: "centre",
    finish: skin === "ember" ? "segments" : "plain",
    start: ["workspaces", "frontApp"], centre: [], end: ["cpu", "memory", "battery", "volume", "clock"],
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
      widgets: [...shape.start, ...shape.end].map((id) => ({ id, enabled: true })),
      preset: { ...storedPreset({ ...DEFAULT_PRESET, curFill: skin === "ember" ? "accent" : "ink" }), skin },
    },
    workspaces: {
      managing,
      rows: Array.from({ length: rows }, (_, index) => ({
        name: String(index + 1), displayId: "local", focused: index === 0, showing: index === 0, windows: index < 2 ? 2 : 0,
      })),
    },
  };
}

const draw = (state: BarState, failure: string | null = null) =>
  render(<SampleReadings><BarFace state={state} failure={failure} /></SampleReadings>).container.querySelector("main")!;

describe("Workspace bar themes", () => {
  it("works out each theme's tokens once and keeps them", () => {
    for (const id of ["monolith", "ember"] as const) {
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
      if (skin === "ember") expect(style.background || style.backgroundColor).toContain("var(--bar-accent)");
      else expect(style.background || style.backgroundColor).toMatch(/#ecedef|rgb\(236, 237, 239\)/i);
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

  it("keeps Ember's Workspaces on its strip at a notched display, with the camera in its own segment", () => {
    const state = themed("ember", "top", 5);
    state.display = { ...state.display, notchWidth: 180, notchHeight: 32 };
    const bar = draw(state);
    expect(bar).toHaveAttribute("data-notch");
    expect(bar.querySelector(".bar-theme-sleeve")).toBeNull();
    expect(bar.querySelector(".bar-preset-surface .bar-preset-workspaces")).not.toBeNull();
  });

  it.each(["monolith", "ember"] as const)("compacts %s on a narrow display", (skin) => {
    const state = themed(skin, "top");
    state.display = { ...state.display, narrow: true };
    const bar = draw(state);
    expect(bar.querySelector(".bar-device-date")).toBeNull();
    expect(within(bar).getByRole("button", { name: /^Memory/ })).not.toHaveTextContent("%");
  });

  it("gives capsule states the theme's own tones", () => {
    const removeCss = applyCss("src/bar/themes/themes.css");
    try {
      const bar = draw(themed("ember", "top"));
      const style = getComputedStyle(bar);
      expect(style.getPropertyValue("--bad").trim()).toBe("var(--theme-bad)");
      expect(style.getPropertyValue("--signal").trim()).toBe("var(--theme-warn)");
    } finally {
      removeCss();
    }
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

  it("hides a side bar's error text but keeps it for screen readers", () => {
    const bar = draw(themed("ember", "left"), "The Workspace bar could not take the keyboard.");
    const alert = within(bar).getByRole("alert");
    expect(alert.querySelector(".visually-hidden")).toHaveTextContent("The Workspace bar could not take the keyboard.");
  });
});
