import { describe, expect, it } from "vitest";
import { paletteOf, paletteOptions } from "./paletteChoices";
import { THEMES } from "./themes";

describe("a theme's palettes", () => {
  it.each(Object.values(THEMES))("offers $name’s original colours first, then each palette once with dark and light colours", (theme) => {
    const [original, ...palettes] = paletteOptions(theme);
    expect(original).toMatchObject({ name: "", title: "Original" });
    expect(palettes.length).toBeGreaterThan(0);
    expect(new Set(palettes.map(({ name }) => name)).size).toBe(palettes.length);
    for (const palette of palettes) {
      expect(palette.colours?.dark.accent, palette.name).toMatch(/^#/);
      expect(palette.colours?.light.accent, palette.name).toMatch(/^#/);
    }
  });

  it("falls back to the original colours for a palette the theme doesn't have", () => {
    expect(paletteOf(THEMES.ember, "Garnet").title).toBe("Garnet");
    expect(paletteOf(THEMES.ember, "Iris").title).toBe("Original");
    expect(paletteOf(THEMES.ember, undefined).title).toBe("Original");
  });
});
