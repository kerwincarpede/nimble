import { describe, expect, it } from "vitest";
import { THEMES } from "./themes";
import { dune, themeWallpaper, wallpaperFile, wallpaperSvg, wallpaperUrl } from "./wallpapers";

const parse = (svg: string) => new DOMParser().parseFromString(svg, "image/svg+xml").documentElement;

describe("Theme wallpapers", () => {
  it("draws at least two named wallpapers for every theme, one dark and one light", () => {
    for (const theme of Object.values(THEMES)) {
      expect(theme.wallpapers.length).toBeGreaterThanOrEqual(2);
      expect(new Set(theme.wallpapers.map((wallpaper) => wallpaper.appearance))).toEqual(new Set(["dark", "light"]));
      for (const wallpaper of theme.wallpapers) {
        expect(wallpaper.name).not.toBe("");
        expect(wallpaper.description).toMatch(/\.$/);
        expect(() => wallpaperSvg(wallpaper.id, 10, 10)).not.toThrow();
      }
    }
  });

  it("keeps the prototypes' names", () => {
    expect(THEMES.monolith.wallpapers.map((wallpaper) => wallpaper.name)).toEqual(["Obsidian Monolith", "Limestone Gallery"]);
    expect(THEMES.ember.wallpapers.map((wallpaper) => wallpaper.name)).toEqual(["Dusk dunes", "Sandstone"]);
  });

  it.each([[3024, 1964], [1440, 900], [5120, 2880]])("draws each wallpaper at a %i × %i display's own resolution, cropped to fill", (width, height) => {
    for (const id of ["monolith-obsidian", "monolith-limestone", "ember-dusk", "ember-noon"]) {
      const svg = parse(wallpaperSvg(id, width, height));
      expect(svg.getAttribute("width")).toBe(String(width));
      expect(svg.getAttribute("height")).toBe(String(height));
      expect(svg.getAttribute("preserveAspectRatio")).toBe("xMidYMid slice");
      expect(svg.querySelector("parsererror")).toBeNull();
    }
  });

  it("draws Monolith's slanted slabs over obsidian and limestone, with a stone grain", () => {
    const obsidian = parse(wallpaperSvg("monolith-obsidian", 1512, 982));
    expect(obsidian.getAttribute("viewBox")).toBe("0 0 1512 982");
    expect(obsidian.querySelectorAll("polygon")).toHaveLength(3);
    expect(obsidian.querySelector("#bg stop")?.getAttribute("stop-color")).toBe("#06070a");
    expect(obsidian.querySelector("feTurbulence")).not.toBeNull();
    const limestone = parse(wallpaperSvg("monolith-limestone", 1512, 982));
    expect(limestone.querySelectorAll("polygon")).toHaveLength(6);
    expect(limestone.querySelectorAll("[filter='url(#sh)']")).toHaveLength(3);
    expect(limestone.querySelector("#bg stop")?.getAttribute("stop-color")).toBe("#eceff4");
  });

  it("draws Ember's dunes with the bar's −14° streaks, the sun low at dusk and high at noon", () => {
    const dusk = parse(wallpaperSvg("ember-dusk", 1600, 1000));
    const noon = parse(wallpaperSvg("ember-noon", 1600, 1000));
    for (const art of [dusk, noon]) {
      expect(art.getAttribute("viewBox")).toBe("0 0 1600 1000");
      expect(art.querySelectorAll("path")).toHaveLength(5);
      expect(art.querySelector("g")?.getAttribute("transform")).toBe("skewX(-14)");
      expect(art.querySelectorAll("g rect")).toHaveLength(6);
    }
    expect(dusk.querySelectorAll("circle")[1].getAttribute("cy")).toBe("620");
    expect(noon.querySelectorAll("circle")[1].getAttribute("cy")).toBe("300");
    expect(dusk.querySelector("path")?.getAttribute("fill")).toBe("#3d1d10");
    expect(noon.querySelector("path:last-of-type")?.getAttribute("fill")).toBe("#c9854f");
  });

  it("draws the same ridge every time", () => {
    expect(dune(600, 34, 0.4, "#000")).toBe(dune(600, 34, 0.4, "#000"));
    expect(dune(600, 34, 0.4, "#000")).toMatch(/^<path d="M0 600 L0 620\.1 .* L1600 1000 L0 1000Z" fill="#000"\/>$/);
  });

  it("finds wallpapers by ID and refuses others", () => {
    expect(themeWallpaper("ember-noon")?.appearance).toBe("light");
    expect(themeWallpaper("nope")).toBeNull();
    expect(themeWallpaper(7)).toBeNull();
    expect(() => wallpaperSvg("nope", 1, 1)).toThrow("No wallpaper called nope");
  });

  it("names each display's image by its size, and offers a thumbnail", () => {
    expect(wallpaperFile("ember-dusk", 3024, 1964)).toBe("ember-dusk-3024x1964");
    expect(wallpaperUrl("ember-dusk", 320, 200)).toMatch(/^data:image\/svg\+xml;charset=utf-8,%3Csvg/);
  });
});
