import { readFileSync } from "node:fs";
import { act, render, renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import { applyCss } from "../../test/css";
import { mockCommands } from "../../test/mockCommands";
import type { BarState } from "../api";
import { BarFace } from "../BarFace";
import { DEFAULT_PRESET, storedPreset } from "../preset";
import { SampleReadings } from "../SampleReadings";
import { chooseWallpaper, chosenWallpaper, useWallpaperAppearance, wallpaperAppearance } from "./wallpaperInk";

beforeEach(() => {
  localStorage.clear();
  mockCommands({});
});

function bar(skin?: string): BarState {
  return {
    revision: 1, frontApp: null, panel: null, platform: "macos",
    display: {
      id: "local", notchWidth: 0, notchHeight: 0, notchOffset: 0, layout: "capsules", narrow: false,
      widgets: [{ id: "workspaces", enabled: true }, { id: "clock", enabled: true }],
      shape: {
        side: "top", length: "floating", thickness: 30, margin: 4, radius: 9, align: "centre", finish: "plain",
        start: ["workspaces"], centre: [], end: ["clock"],
      },
      // Ember is solid, Monolith glass, as their looks in styles.rs are.
      preset: { ...storedPreset({ ...DEFAULT_PRESET, theme: skin === "ember" ? "black" : DEFAULT_PRESET.theme }), ...(skin ? { skin } : {}) },
    },
    workspaces: { managing: true, rows: [{ name: "1", displayId: "local", focused: true, showing: true, windows: 1 }] },
  };
}

const main = (state: BarState, appearance?: "light" | "dark") =>
  render(<SampleReadings><BarFace state={state} appearance={appearance} /></SampleReadings>).container.querySelector("main")!;

describe("Bar ink and the chosen wallpaper", () => {
  it("follows the system until a theme wallpaper is chosen in Nimble", () => {
    expect(wallpaperAppearance()).toBeUndefined();
    chooseWallpaper("monolith-limestone");
    expect(wallpaperAppearance()).toBe("light");
    expect(chosenWallpaper()).toBe("monolith-limestone");
    chooseWallpaper("ember-dusk");
    expect(wallpaperAppearance()).toBe("dark");
    chooseWallpaper(null);
    expect(wallpaperAppearance()).toBeUndefined();
    chooseWallpaper("not-a-wallpaper");
    expect(chosenWallpaper()).toBeNull();
  });

  it("updates every bar when the wallpaper changes in another window", () => {
    const { result } = renderHook(() => useWallpaperAppearance());
    expect(result.current).toBeUndefined();
    act(() => {
      localStorage.setItem("nimble.themeWallpaper", "ember-noon");
      window.dispatchEvent(new StorageEvent("storage"));
    });
    expect(result.current).toBe("light");
  });

  it("marks a themed bar with the wallpaper's appearance, and leaves other bars alone", () => {
    expect(main(bar("ember"), "light")).toHaveAttribute("data-appearance", "light");
    expect(main(bar("ember"))).not.toHaveAttribute("data-appearance");
    expect(main(bar(), "dark")).not.toHaveAttribute("data-appearance");
  });

  it("switches the theme's ink and its panels' ink to the wallpaper's palette", () => {
    const removeCss = applyCss("src/bar/themes/themes.css");
    try {
      const light = main(bar("monolith"), "light");
      expect(getComputedStyle(light).getPropertyValue("--bar-ink").trim()).toBe("var(--theme-light-ink)");
      expect(getComputedStyle(light).getPropertyValue("--glass-rgb").trim()).toBe("255 255 255");
      const dark = main(bar("monolith"), "dark");
      expect(getComputedStyle(dark).getPropertyValue("--bar-ink").trim()).toBe("var(--theme-dark-ink)");
      const panel = document.createElement("section");
      panel.className = "bar-panel";
      panel.dataset.panel = "cpu";
      light.append(panel);
      const tokens = getComputedStyle(panel);
      expect(tokens.getPropertyValue("--p-ink").trim()).toBe("var(--bar-ink)");
      expect(tokens.getPropertyValue("--p-line")).toMatch(/color-mix\(in oklab, ?var\(--bar-ink\) 14%, ?transparent\)/);
      expect(tokens.getPropertyValue("--p-cur-ink").trim()).toBe("var(--bar-on-accent)");
    } finally {
      removeCss();
    }
  });

  it("switches Ember's high segment to the light palette under a light wallpaper on a dark system", () => {
    const removeCss = applyCss("src/bar/themes/themes.css");
    try {
      const light = main(bar("ember"), "light");
      expect(getComputedStyle(light).getPropertyValue("--theme-segment-high").trim()).toBe("var(--theme-light-segment-high)");
      expect(getComputedStyle(light).getPropertyValue("--bar-ink").trim()).toBe("var(--theme-light-ink)");
      const dark = main(bar("ember"), "dark");
      expect(getComputedStyle(dark).getPropertyValue("--theme-segment-high").trim()).toBe("var(--theme-dark-segment-high)");
    } finally {
      removeCss();
    }
  });

  it("draws Ember's date in the theme's text amber, which reads on the clock segment in both appearances", () => {
    const removeCss = applyCss("src/bar/themes/themes.css");
    try {
      for (const appearance of ["light", "dark"] as const) {
        const date = main(bar("ember"), appearance).querySelector(".bar-device-date")!;
        expect(date).not.toBeNull();
        expect(getComputedStyle(date).color).toBe("var(--theme-warn)");
      }
    } finally {
      removeCss();
    }
  });

  it("keeps the dark-sleeve current Workspace on Monolith's black sleeve under a light wallpaper", () => {
    const removeCss = applyCss("src/bar/bar.css", "src/bar/themes/themes.css");
    try {
      for (const appearance of ["light", "dark"] as const) {
        const state = bar("monolith");
        state.display = { ...state.display, notchWidth: 180, notchHeight: 32 };
        const sleeve = main(state, appearance).querySelector(".bar-theme-sleeve")!;
        expect(sleeve).not.toBeNull();
        const current = getComputedStyle(sleeve.querySelector(".bar-slot[aria-current]")!);
        expect(current.backgroundColor.replace(/\s/g, "")).toBe("rgb(244,245,248)");
        expect(current.color.replace(/\s/g, "")).toBe("rgb(9,10,13)");
      }
    } finally {
      removeCss();
    }
  });

  it("sets the same tokens for a light wallpaper as for a light system, and as the dark default", () => {
    const css = readFileSync("src/bar/themes/themes.css", "utf8");
    const tokens = (block: string) => [...block.matchAll(/(--[\w-]+):/g)].map((m) => m[1]).sort();
    const body = (start: string) => {
      const from = css.indexOf("{", css.indexOf(start)) + 1;
      return css.slice(from, css.indexOf("}", from));
    };
    const dark = tokens(body(".workspace-bar.bar-preset[data-skin] {"));
    const system = tokens(body('.workspace-bar.bar-preset[data-skin]:not([data-appearance="dark"]) {'));
    const wallpaper = tokens(body('.workspace-bar.bar-preset[data-skin][data-appearance="light"] {'));
    expect(wallpaper).toEqual(system);
    expect(dark.filter((name) => name !== "--bar-ui")).toEqual(system);
  });

  it("gives a glass theme's panels the highlight, edge and lift of the wallpaper's appearance", () => {
    const removeCss = applyCss("src/bar/panels/panels.css", "src/bar/themes/themes.css");
    try {
      const panelIn = (bar: HTMLElement) => {
        const panel = document.createElement("section");
        panel.className = "bar-panel";
        panel.dataset.panel = "cpu";
        bar.append(panel);
        return getComputedStyle(panel).boxShadow;
      };
      const light = main(bar("monolith"), "light");
      expect(light).toHaveAttribute("data-bar-theme", "glass");
      expect(getComputedStyle(light).getPropertyValue("--theme-glass-edge").replace(/\s/g, "")).toBe("rgb(000/10%)");
      expect(getComputedStyle(light).getPropertyValue("--theme-glass-rim").replace(/\s/g, "")).toBe("rgb(255255255/85%)");
      expect(panelIn(light)).toContain("var(--theme-glass-rim)");
      expect(panelIn(light)).toContain("var(--theme-glass-lift)");
      const dark = main(bar("monolith"), "dark");
      expect(getComputedStyle(dark).getPropertyValue("--theme-glass-edge")).toMatch(/var\(--glass-edge/);
      expect(getComputedStyle(dark).getPropertyValue("--theme-glass-lift").replace(/\s/g, "")).toBe("rgb(000/55%)");
    } finally {
      removeCss();
    }
  });

  it("gives a solid theme's panels the surface of the wallpaper's appearance", () => {
    const removeCss = applyCss("src/bar/panels/panels.css", "src/bar/themes/themes.css");
    try {
      const light = main(bar("ember"), "light");
      expect(getComputedStyle(light).getPropertyValue("--theme-panel").trim()).toBe("var(--theme-light-panel)");
      const panel = document.createElement("section");
      panel.className = "bar-panel";
      panel.dataset.panel = "cpu";
      light.append(panel);
      expect(getComputedStyle(panel).background).toContain("var(--theme-panel)");
      expect(getComputedStyle(main(bar("ember"), "dark")).getPropertyValue("--theme-panel").trim()).toBe("var(--theme-dark-panel)");
    } finally {
      removeCss();
    }
  });
});
