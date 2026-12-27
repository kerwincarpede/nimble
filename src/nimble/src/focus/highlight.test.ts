import { describe, expect, it } from "vitest";
import type { FocusStyle } from "../bar/api";
import {
  DEFAULT_HIGHLIGHT,
  canDraw,
  currentChoice,
  deletePreset,
  effectiveFocus,
  focusSummary,
  hexOf,
  markColor,
  normalise,
  parseIgnore,
  presetLook,
  presetNameProblem,
  previewRects,
  radius,
  rangeFill,
  savePreset,
  sparseFocus,
  swapFocus,
  thumbWidth,
  validColor,
  waylandSnippet,
} from "./highlight";

const EMBER: FocusStyle = { mark: "frame", color: "theme", blend: 0, width: 2, opacity: 55, roundness: "auto", placement: "outside", motion: "jump" };
const ACCENT = { dark: "#f4a259", light: "#b0611a" };

describe("the settings every theme shares", () => {
  it("starts off, with signals and hidden in full screen", () => {
    expect(normalise(undefined)).toEqual(DEFAULT_HIGHLIGHT);
    expect(normalise("broken")).toEqual(DEFAULT_HIGHLIGHT);
    expect(DEFAULT_HIGHLIGHT).toEqual({ enabled: false, signals: true, hideInFullScreen: true, hideWhileMoving: false, ignore: [], presets: [] });
  });

  it("reads the switches and skipped apps, and drops the old look fields so a save never writes them", () => {
    const old = { enabled: true, mark: "aura", color: "#ABCDEF", width: 6, opacity: 40, blend: 4, roundness: 3, placement: "inside", motion: "glide", hideWhileMoving: true, signals: "yes", ignore: [" com.apple.Finder ", 3, ""] };
    expect(normalise(old)).toEqual({ ...DEFAULT_HIGHLIGHT, enabled: true, hideWhileMoving: true, ignore: ["com.apple.Finder"] });
  });

  it("reads saved looks, pulls their values into range and skips broken ones", () => {
    const { presets } = normalise({
      presets: [{ name: "Mine", mark: "aura", color: "#ABCDEF", width: 99, opacity: 2, roundness: "auto" }, { name: "mine" }, { name: "" }, { name: "Frame" }, "broken", { name: "Odd", mark: "glow", color: "red", roundness: "round", placement: "middle" }],
    });
    expect(presets).toEqual([
      { name: "Mine", mark: "aura", color: "#abcdef", blend: 0, width: 12, opacity: 10, roundness: "auto", placement: "outside", motion: "jump" },
      { name: "Odd", mark: "frame", color: "accent", blend: 0, width: 2, opacity: 100, roundness: "auto", placement: "outside", motion: "jump" },
    ]);
    expect(normalise({ presets: "x" }).presets).toEqual([]);
  });

  it("keeps an old custom look as a saved look, once", () => {
    const custom = { mark: "frame", color: "accent", blend: 0, width: 7, opacity: 100, roundness: 16, placement: "outside", motion: "jump" };
    const kept = normalise({ custom });
    expect(kept.presets).toEqual([{ name: "Custom look", ...custom, roundness: "auto" }]);
    expect(normalise({ ...kept, custom }).presets).toHaveLength(1);
    expect(normalise({ custom: { ...custom, width: 2 } }).presets).toEqual([]);
    expect(normalise({ custom: { ...custom, width: 5 }, presets: kept.presets }).presets).toEqual(kept.presets);
    expect(normalise({ custom: [] }).presets).toEqual([]);
  });

  it("reads the ignore list one app per line or comma", () => {
    expect(parseIgnore("Slack, zoom\n\n Slack \ncom.apple.Finder")).toEqual(["Slack", "zoom", "com.apple.Finder"]);
  });

});

describe("a theme's look", () => {
  it("is the theme's own style with the changes on top", () => {
    const look = effectiveFocus({ defaults: EMBER, overrides: { opacity: 80, mark: "aura" }, accent: ACCENT });
    expect(look).toEqual({ ...EMBER, opacity: 80, mark: "aura" });
    expect(sparseFocus(look, EMBER)).toEqual({ opacity: 80, mark: "aura" });
    expect(sparseFocus(EMBER, EMBER)).toEqual({});
  });

  it("reads in one line", () => {
    expect(focusSummary(EMBER)).toBe("Frame · theme colour · 55%");
    expect(focusSummary({ ...EMBER, mark: "aura", color: "desk" })).toBe("Aura · Workspace colour · 55%");
    expect(focusSummary({ ...EMBER, color: "#ff5fa2" })).toBe("Frame · #ff5fa2 · 55%");
  });

  it("knows the built-in looks in the theme's colour, then the saved ones", () => {
    const aura = presetLook("aura", EMBER);
    expect(aura).toMatchObject({ mark: "aura", color: "theme", width: 4, opacity: 65 });
    const wide = { ...EMBER, width: 9 };
    const saved = [{ name: "Wide", ...wide }];
    expect(currentChoice(EMBER, EMBER, saved)).toEqual({ kind: "preset", id: "frame" });
    expect(currentChoice(aura, EMBER, saved)).toEqual({ kind: "preset", id: "aura" });
    expect(currentChoice(wide, EMBER, saved)).toEqual({ kind: "saved", name: "Wide" });
    expect(currentChoice({ ...wide, blend: 3 }, EMBER, saved)).toBeNull();
  });

  it("is saved, replaced and deleted by name", () => {
    const saved = savePreset(DEFAULT_HIGHLIGHT, "  Bold ", { ...EMBER, width: 6 });
    expect(saved.presets).toEqual([{ name: "Bold", ...EMBER, width: 6 }]);
    const replaced = savePreset(saved, "bold", { ...EMBER, width: 8 });
    expect(replaced.presets).toEqual([{ name: "bold", ...EMBER, width: 8 }]);
    expect(savePreset(saved, "Frame", EMBER)).toBe(saved);
    expect(deletePreset(replaced, "bold").presets).toEqual([]);
    expect(presetNameProblem("frame")).toMatch(/built-in/);
    expect(presetNameProblem("  ")).toMatch(/name/);
    expect(presetNameProblem("x".repeat(40))).toMatch(/32/);
    expect(presetNameProblem("Mine")).toBeNull();
  });
});

describe("drawing the mark", () => {
  it("colours it by the look, with the theme's accent following light and dark", () => {
    expect(markColor("theme", ACCENT)).toBe("var(--light-only, #b0611a) var(--dark-only, #f4a259)");
    expect(markColor("theme", { dark: "#ffffff", light: "#ffffff" })).toBe("#ffffff");
    expect(markColor("accent", ACCENT)).toBe("var(--accent)");
    expect(markColor("system", ACCENT)).toBe("AccentColor");
    expect(markColor("desk", ACCENT, "#112233")).toBe("#112233");
    expect(markColor("desk", ACCENT)).toBe("var(--accent)");
    expect(markColor("#123456", ACCENT)).toBe("#123456");
    expect(["theme", "desk", "#12345"].map(validColor)).toEqual([true, true, false]);
    expect(hexOf("#ABCDEF")).toBe("#abcdef");
    expect(hexOf("theme", "#F4A259")).toBe("#f4a259");
    expect(hexOf("accent")).toBe("#4b62e3");
  });

  it("follows each platform's window corners unless set", () => {
    expect(["macos", "windows", "linux"].map((platform) => radius({ roundness: "auto" }, platform))).toEqual([10, 8, 6]);
    expect(radius({ roundness: 0 }, "macos")).toBe(0);
    expect(radius({ roundness: "auto" }, "windows", 0)).toBe(0);
    expect(radius({ roundness: 12 }, "windows", 0)).toBe(12);
  });

  it("writes each supported compositor's snippet from the look", () => {
    const look: FocusStyle = { ...EMBER, color: "#ff8800", width: 3, opacity: 50, roundness: 12 };
    expect(waylandSnippet("hyprland", look, ACCENT.dark)).toContain("col.active_border = rgba(ff880080)");
    expect(waylandSnippet("hyprland", look, ACCENT.dark)).toContain("border_size = 3");
    expect(waylandSnippet("hyprland", look, ACCENT.dark)).toContain("rounding = 12");
    expect(waylandSnippet("hyprland", { ...look, roundness: "auto" }, ACCENT.dark)).toContain("rounding = 8");
    expect(waylandSnippet("sway", look, ACCENT.dark)).toContain("client.focused #ff8800");
    expect(waylandSnippet("niri", look, ACCENT.dark)).toContain('active-color "#ff880080"');
    expect(waylandSnippet("niri", EMBER, ACCENT.dark)).toContain("#f4a2598c");
    expect(waylandSnippet("niri", { ...EMBER, color: "accent" }, ACCENT.dark)).toContain("#4b62e38c");
    expect(waylandSnippet("other", look, ACCENT.dark)).toBeNull();
    expect(waylandSnippet(null, look, ACCENT.dark)).toBeNull();
  });

  it("scales the preview's windows to its size", () => {
    expect(previewRects(446, 260)).toEqual({ focused: { x: 70, y: 58, width: 270, height: 160 }, other: { x: 236, y: 26, width: 180, height: 130 } });
    expect(previewRects(223, 130).focused).toEqual({ x: 35, y: 29, width: 135, height: 80 });
  });

  it("fills a slider up to its value, keeps small marks thin and swaps the preview's windows", () => {
    expect([rangeFill(12, 1, 12), rangeFill(5, 5, 5), rangeFill(99, 0, 60)]).toEqual([100, 0, 100]);
    expect([1, 4, 12].map(thumbWidth)).toEqual([1, 4, 4]);
    const rects = previewRects(446, 260);
    expect(swapFocus(rects, false)).toBe(rects);
    expect(swapFocus(rects, true)).toEqual({ focused: rects.other, other: rects.focused });
  });

  it("is Nimble's to draw unless the desktop doesn't allow it", () => {
    const on = (backend: "macos" | "gnome" | "wayland" | "none") => canDraw({ backend, compositor: null, composited: true, autoRadius: 6 });
    expect([on("macos"), on("gnome"), on("wayland"), on("none"), canDraw(null)]).toEqual([true, true, false, false, true]);
  });
});
