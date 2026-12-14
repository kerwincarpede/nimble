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
      preset: { ...storedPreset(DEFAULT_PRESET), ...(skin ? { skin } : {}) },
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
      light.append(panel);
      expect(getComputedStyle(panel).getPropertyValue("--p-ink").trim()).toBe("var(--bar-ink)");
    } finally {
      removeCss();
    }
  });
});
