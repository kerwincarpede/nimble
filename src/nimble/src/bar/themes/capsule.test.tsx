import { cleanup, render, within } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { applyCss } from "../../test/css";
import type { BarShape, BarState } from "../api";
import { BarFace } from "../BarFace";
import { DEFAULT_PRESET, storedPreset } from "../preset";
import { presetStyle } from "../presetStyle";
import { SampleReadings } from "../SampleReadings";
import { glassSelector } from "../glass";
import { growsIsland } from "../island";
import palettes from "./palettes.json";
import { THEMES, themeTokens, themeTokensWith } from "./themes";

afterEach(cleanup);

type Side = BarShape["side"];

/** Dynamic Capsule on `side`, at a camera `notch` tall, as styles.rs shapes it. */
function capsule(side: Side, notch = 0, rows = 5): BarState {
  const vertical = side === "left" || side === "right";
  const atCamera = notch > 0 && side === "top";
  const shape: BarShape = {
    side, length: "fit", align: "centre", finish: "plain",
    thickness: vertical ? 46 : atCamera ? notch + 6 : 34, margin: atCamera ? 0 : 8, radius: vertical ? 23 : 17,
    start: atCamera ? ["frontApp", "ai", "workspaces"] : ["frontApp", "ai"],
    centre: atCamera ? [] : ["workspaces"],
    end: ["cpu", "memory", "battery", "volume", "clock"],
  };
  return {
    revision: 1,
    frontApp: { pid: 7, name: "Ghostty", bundleId: "com.mitchellh.ghostty", icon: null },
    panel: null,
    platform: "macos",
    display: {
      id: "local", notchWidth: notch ? 192 : 0, notchHeight: notch, notchOffset: 0,
      layout: vertical ? (side === "left" ? "rail-left" : "rail-right") : side === "bottom" ? "bottom" : "capsules",
      narrow: false, shape,
      widgets: [...shape.start, ...shape.centre, ...shape.end].map((id) => ({ id, enabled: true })),
      preset: { ...storedPreset({ ...DEFAULT_PRESET, cur: "pill", curFill: "accent", effects: "morph" }), skin: "capsule" },
    },
    workspaces: {
      managing: true,
      rows: Array.from({ length: rows }, (_, index) => ({
        name: String(index + 1), displayId: index === 3 ? "other" : "local", focused: index === 0, showing: index === 0 || index === 3, windows: index < 3 ? 2 : 0,
      })),
    },
  };
}

const draw = (state: BarState) => render(<SampleReadings><BarFace state={state} /></SampleReadings>).container.querySelector("main")!;

/** The rules jsdom applies to a pseudo-element, which it does not compute. */
function pseudo(element: Element, which: "before" | "after", property: string) {
  return Array.from(document.styleSheets)
    .flatMap((sheet) => Array.from(sheet.cssRules))
    .filter((rule): rule is CSSStyleRule => rule instanceof CSSStyleRule && rule.selectorText.includes(`::${which}`))
    .filter((rule) => rule.selectorText.split(/,(?![^(]*\))/).some((part) => {
      const [target, kind] = part.trim().split("::");
      return kind === which && element.matches(target);
    }))
    .map((rule) => rule.style.getPropertyValue(property))
    .filter(Boolean)
    .pop();
}

describe("Dynamic Capsule", () => {
  it("is a shipped theme with its own palette, panels and two wallpapers, and grows no island", () => {
    const theme = THEMES.capsule;
    expect(theme.name).toBe("Dynamic Capsule");
    expect(theme.panel).toEqual({ radius: 18, blur: 36 });
    expect(theme.wallpapers.map((wallpaper) => wallpaper.name)).toEqual(["Velvet Eclipse", "Porcelain Halo"]);
    expect(themeTokens("capsule")["--theme-dark-accent"]).toBe("#8297ff");
    expect(growsIsland(capsule("top").display)).toBe(false);
    expect(glassSelector("glass", "black", "capsule")).toContain(".bar-preset-surface");
  });

  it.each(["top", "bottom", "left", "right"] as const)("draws one pill on the %s edge, the Workspaces leading it and the current one a disc", (side) => {
    const removeCss = applyCss("src/bar/bar.css", "src/bar/themes/themes.css", "src/bar/themes/capsule.css");
    try {
      const bar = draw(capsule(side));
      expect(bar).toHaveAttribute("data-skin", "capsule");
      expect(bar.querySelectorAll(".bar-preset-surface")).toHaveLength(1);
      expect(getComputedStyle(bar.querySelector(".bar-preset-centre")!).order).toBe("-1");
      const current = within(bar).getByRole("button", { current: true });
      expect(pseudo(current, "after", "background")).toBe("var(--capsule-disc)");
      expect(pseudo(current, "after", "border-radius")).toBe("50%");
      // The front app shows its icon; its name stays for assistive tech.
      expect(within(bar).getByRole("group", { name: "Front app" })).toHaveAttribute("title", "Ghostty");
    } finally {
      removeCss();
    }
  });

  it("wraps the camera in two ears with the Workspaces split either side and nothing under the camera", () => {
    const removeCss = applyCss("src/bar/bar.css", "src/bar/themes/themes.css", "src/bar/themes/capsule.css");
    try {
      const bar = draw(capsule("top", 32));
      expect(bar).toHaveAttribute("data-notch");
      const halves = bar.querySelectorAll("nav[data-half]");
      expect([...halves].map((half) => half.querySelectorAll(".bar-workspace").length)).toEqual([3, 2]);
      expect(halves[0].closest(".bar-preset-start")).not.toBeNull();
      expect(halves[1].closest(".bar-preset-end")).not.toBeNull();
      expect(bar.querySelector(".bar-preset-centre")!.children).toHaveLength(0);
      expect(getComputedStyle(bar.querySelector(".bar-preset-start")!).borderRadius).toBe("0 0 0 18px");
      expect(getComputedStyle(bar.querySelector(".bar-preset-end")!).borderRadius).toBe("0 0 18px 0");
      expect(pseudo(bar.querySelector(".bar-preset-surface")!, "after", "background")).toMatch(/^(#000|rgb\(0, 0, 0\))$/);
    } finally {
      removeCss();
    }
  });

  it("keeps the overflow, management-off and failure states in its own pill", () => {
    const removeCss = applyCss("src/bar/bar.css", "src/bar/themes/themes.css", "src/bar/themes/capsule.css");
    try {
      const crowded = draw(capsule("top", 0, 12));
      expect(within(crowded).getByRole("button", { name: "3 more Workspaces" })).toHaveTextContent("+3");
      cleanup();
      const off = capsule("top");
      off.workspaces.managing = false;
      expect(draw(off).querySelector(".bar-preset-workspaces")).not.toBeNull();
      cleanup();
      const failing = render(<SampleReadings><BarFace state={capsule("bottom")} failure="Window management is off." /></SampleReadings>).container.querySelector("main")!;
      expect(within(failing).getByRole("alert")).toHaveTextContent("Window management is off.");
      expect(failing.querySelector(".bar-preset-end > .bar-error-cap")).not.toBeNull();
    } finally {
      removeCss();
    }
  });

  it("takes a named palette over its own colours", () => {
    const named = palettes.capsule.Mauve;
    const tokens = themeTokensWith("capsule", { dark: named.dark, light: named.light });
    expect(tokens["--theme-dark-accent"]).toBe("#cba6f7");
    expect(tokens["--theme-light-ok"]).toBe(named.light.ok);
    const look = presetStyle({ ...capsule("top").display.preset!, dark: named.dark, light: named.light } as never);
    expect(look.style["--theme-dark-accent-2"]).toBe("#f5c2e7");
  });
});
