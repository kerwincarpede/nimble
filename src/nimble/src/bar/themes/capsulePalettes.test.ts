import { describe, expect, it } from "vitest";
import palettes from "./palettes.json";
import { THEMES, type Appearance, type ThemePalette } from "./themes";

type Rgb = [number, number, number];

/** A hex or `rgb(r g b / a%)` colour as 0–1 channels and its alpha. */
function parse(colour: string): [Rgb, number] {
  const hex = /^#([0-9a-f]{6})$/i.exec(colour);
  if (hex) return [[0, 2, 4].map((at) => Number.parseInt(hex[1].slice(at, at + 2), 16) / 255) as Rgb, 1];
  const rgb = /^rgb\((\d+) (\d+) (\d+)(?: \/ ([\d.]+)%)?\)$/.exec(colour);
  if (!rgb) throw new Error(`Not a colour: ${colour}`);
  return [[Number(rgb[1]) / 255, Number(rgb[2]) / 255, Number(rgb[3]) / 255], rgb[4] ? Number(rgb[4]) / 100 : 1];
}

const over = (colour: string, below: Rgb): Rgb => {
  const [rgb, alpha] = parse(colour);
  return rgb.map((channel, at) => channel * alpha + below[at] * (1 - alpha)) as Rgb;
};
const linear = (channel: number) => channel <= 0.04045 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4;
const encode = (channel: number) => channel <= 0.0031308 ? 12.92 * channel : 1.055 * channel ** (1 / 2.4) - 0.055;
const luminance = ([r, g, b]: Rgb) => 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b);
function contrast(a: Rgb, b: Rgb) {
  const [light, dark] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (light + 0.05) / (dark + 0.05);
}

function oklab(rgb: Rgb): Rgb {
  const [r, g, b] = rgb.map(linear);
  const [l, m, s] = [
    0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b,
    0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b,
    0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b,
  ].map(Math.cbrt);
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ];
}
const distance = (a: Rgb, b: Rgb) => Math.hypot(...oklab(a).map((value, at) => value - oklab(b)[at]));

/** Machado, Oliveira and Fernandes (2009), full severity. */
const VISION: Record<string, number[][]> = {
  protanopia: [[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]],
  deuteranopia: [[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.01182, 0.04294, 0.968881]],
  tritanopia: [[1.255528, -0.076749, -0.178779], [-0.078411, 0.930809, 0.147602], [0.004733, 0.691367, 0.3039]],
};
const seenWith = (rgb: Rgb, matrix: number[][]): Rgb => {
  const lin = rgb.map(linear);
  return matrix.map((row) => encode(Math.min(1, Math.max(0, row.reduce((sum, weight, at) => sum + weight * lin[at], 0))))) as Rgb;
};

const NAMED = (palettes as unknown as Record<string, Record<string, Record<Appearance, ThemePalette>>>).capsule;
const ALL: [string, Appearance, ThemePalette][] = [
  ...(["dark", "light"] as const).map((appearance) => ["Original", appearance, THEMES.capsule.palettes[appearance]] as [string, Appearance, ThemePalette]),
  ...Object.entries(NAMED).flatMap(([name, palette]) => (["dark", "light"] as const).map((appearance) => [name, appearance, palette[appearance]] as [string, Appearance, ThemePalette])),
];

describe("Dynamic Capsule palettes", () => {
  it("ships an Original and five named palettes, each whole in dark and light", () => {
    expect(Object.keys(NAMED).sort()).toEqual(["Fern", "Fjord", "Mauve", "Neon", "Rosewood"]);
    const keys = Object.keys(THEMES.capsule.palettes.dark).sort();
    for (const [name, appearance, palette] of ALL) expect(Object.keys(palette).sort(), `${name} ${appearance}`).toEqual(keys);
  });

  // The bar and panels are glass, so each is measured over the wallpaper
  // that leaves it least contrast: white under a dark palette, black under
  // a light one.
  it.each(ALL)("%s %s: text reaches 4.5:1 and icons and meters 3:1 on the bar and the panel", (_name, appearance, palette) => {
    const wallpaper: Rgb = appearance === "dark" ? [1, 1, 1] : [0, 0, 0];
    for (const surface of [over(palette.surface, wallpaper), over(palette.panel, wallpaper)]) {
      for (const text of [palette.ink, palette.inkMuted, palette.ok, palette.warn, palette.bad]) {
        expect(contrast(over(text, surface), surface), text).toBeGreaterThanOrEqual(4.5);
      }
      expect(contrast(over(palette.accent, surface), surface)).toBeGreaterThanOrEqual(3);
    }
    const panel = over(palette.panel, wallpaper);
    for (const mark of [palette.chart, palette.meter, palette.pace]) expect(contrast(over(mark, panel), panel), mark).toBeGreaterThanOrEqual(3);
    // The current Workspace's number on its disc, at either end of the disc's gradient.
    const accent = over(palette.accent, panel);
    const lighter = accent.map((channel) => appearance === "dark" ? channel * 0.78 + 0.22 : channel) as Rgb;
    const darker = accent.map((channel) => appearance === "light" ? channel * 0.86 : channel) as Rgb;
    for (const disc of [accent, lighter, darker]) expect(contrast(over(palette.onAccent, disc), disc)).toBeGreaterThanOrEqual(4.5);
  });

  it.each(ALL)("%s %s: ok, warn and bad stay apart, also with each kind of colour blindness", (_name, appearance, palette) => {
    const panel = over(palette.panel, appearance === "dark" ? [1, 1, 1] : [0, 0, 0]);
    const tones = [palette.ok, palette.warn, palette.bad].map((tone) => over(tone, panel));
    // A meter that is fine must not read as the accent, nor as a warning.
    expect(distance(tones[0], over(palette.accent, panel))).toBeGreaterThanOrEqual(0.1);
    const pairs = [[0, 1], [0, 2], [1, 2]] as const;
    for (const [a, b] of pairs) {
      expect(distance(tones[a], tones[b])).toBeGreaterThanOrEqual(0.15);
      for (const matrix of Object.values(VISION)) {
        expect(distance(seenWith(tones[a], matrix), seenWith(tones[b], matrix))).toBeGreaterThanOrEqual(0.07);
      }
    }
  });
});
