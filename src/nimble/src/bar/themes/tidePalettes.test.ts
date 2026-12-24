import { describe, expect, it } from "vitest";
import { paletteOptions } from "./paletteChoices";
import { THEMES, type ThemePalette } from "./themes";

type Rgb = number[];
type Colour = { rgb: Rgb; alpha: number };

const SIGHTS: Record<string, number[][]> = {
  normal: [[1, 0, 0], [0, 1, 0], [0, 0, 1]],
  protanopia: [[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]],
  deuteranopia: [[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.01182, 0.04294, 0.968881]],
  tritanopia: [[1.255528, -0.076749, -0.178779], [-0.078411, 0.930809, 0.147602], [0.004733, 0.691367, 0.3039]],
};

function parse(colour: string): Colour {
  if (colour.startsWith("#")) return { rgb: [1, 3, 5].map((at) => Number.parseInt(colour.slice(at, at + 2), 16) / 255), alpha: 1 };
  const [red, green, blue, alpha = 100] = colour.match(/[\d.]+/g)!.map(Number);
  return { rgb: [red / 255, green / 255, blue / 255], alpha: alpha / 100 };
}

const over = ({ rgb, alpha }: Colour, below: Rgb) => rgb.map((channel, index) => channel * alpha + below[index] * (1 - alpha));
const linear = (rgb: Rgb) => rgb.map((channel) => channel <= 0.04045 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4);
const luminance = (rgb: Rgb) => linear(rgb).reduce((sum, channel, index) => sum + channel * [0.2126, 0.7152, 0.0722][index], 0);

function contrast(a: Rgb, b: Rgb) {
  const [light, dark] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (light + 0.05) / (dark + 0.05);
}

function seen(rgb: Rgb, sight: number[][]) {
  const light = linear(rgb);
  const [red, green, blue] = sight.map((row) => Math.min(1, Math.max(0, row.reduce((sum, weight, index) => sum + weight * light[index], 0))));
  const l = Math.cbrt(0.4122214708 * red + 0.5363325363 * green + 0.0514459929 * blue);
  const m = Math.cbrt(0.2119034982 * red + 0.6806995451 * green + 0.1073969566 * blue);
  const s = Math.cbrt(0.0883024619 * red + 0.2817188376 * green + 0.6299787005 * blue);
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ];
}

const apart = (a: Rgb, b: Rgb, sight: number[][]) => Math.hypot(...seen(a, sight).map((value, index) => value - seen(b, sight)[index]));

const mix = (a: Rgb, b: Rgb, part: number) => a.map((channel, index) => channel * (1 - part) + b[index] * part);
const along = (stops: Rgb[]) => Array.from({ length: 21 }, (_, step) => {
  const at = step / 20 * (stops.length - 1);
  const from = Math.min(stops.length - 2, Math.floor(at));
  return mix(stops[from], stops[from + 1], at - from);
});

const PALETTES = paletteOptions(THEMES.tide).flatMap(({ title, colours }) => (["dark", "light"] as const).map((appearance) =>
  [`${title}, ${appearance}`, { ...THEMES.tide.palettes[appearance], ...colours?.[appearance] }] as [string, ThemePalette]));

const darkCard = (palette: ThemePalette) => luminance(parse(palette.surface).rgb) < 0.5;

function surfaces(palette: ThemePalette): Record<string, Rgb> {
  const teal = parse(palette.accent).rgb;
  const grounds: Record<string, Rgb> = {};
  for (const [behind, below] of [["black", [0, 0, 0]], ["white", [1, 1, 1]]] as [string, Rgb][]) {
    const card = over(parse(palette.surface), below);
    grounds[`the card over ${behind}`] = card;
    grounds[`the card's lit corner over ${behind}`] = over({ rgb: teal, alpha: darkCard(palette) ? 0.09 : 0.07 }, card);
    grounds[`a well in a panel over ${behind}`] = over(parse(palette.fill!), card);
  }
  return grounds;
}

describe("Tide's palettes", () => {
  it("has an Original and five named palettes, each dark and light", () => {
    expect(PALETTES).toHaveLength(12);
  });

  it.each(PALETTES)("makes the bar and its panels one material in %s", (_, palette) => {
    expect(palette.panel).toBe(palette.surface);
  });

  it.each(PALETTES)("keeps text at 4.5:1 and marks at 3:1 with no blur behind them in %s", (_, palette) => {
    const rgb = (key: keyof ThemePalette) => parse(palette[key]!).rgb;
    for (const [name, ground] of Object.entries(surfaces(palette))) {
      for (const key of ["ink", "inkMuted", "ok", "warn", "bad"] as const) expect(contrast(rgb(key), ground), `${key} on ${name}`).toBeGreaterThanOrEqual(4.5);
      for (const key of ["accent", "accent2", "accent3"] as const) expect(contrast(rgb(key), ground), `${key} on ${name}`).toBeGreaterThanOrEqual(3);
    }
  });

  it.each(PALETTES)("keeps the brightest charging green at 3:1 in %s", (_, palette) => {
    const green = parse(darkCard(palette) ? palette.ok : "#1fa346").rgb;
    const lit = parse(palette.surface).rgb;
    expect(contrast(green, lit)).toBeGreaterThanOrEqual(3);
  });

  it.each(PALETTES)("keeps good, warning and bad words at 4.5:1 on their own tint in %s", (_, palette) => {
    for (const key of ["ok", "warn", "bad"] as const) {
      for (const below of [[0, 0, 0], [1, 1, 1]]) {
        const tint = over({ rgb: parse(palette[key]).rgb, alpha: 0.1 }, over(parse(palette.surface), below));
        expect(contrast(parse(palette[key]).rgb, tint), key).toBeGreaterThanOrEqual(4.5);
        expect(contrast(parse(palette.ink).rgb, tint), `ink on ${key}`).toBeGreaterThanOrEqual(4.5);
      }
    }
  });

  it.each(PALETTES)("keeps a glyph or a word readable all the way across the disc's gradient in %s", (_, palette) => {
    for (const ground of along([parse(palette.accent).rgb, parse(palette.accent2!).rgb])) {
      expect(contrast(parse(palette.onAccent).rgb, ground)).toBeGreaterThanOrEqual(4.5);
    }
    for (const ground of along([parse(palette.accent2!).rgb, parse(palette.accent3!).rgb])) {
      expect(contrast(parse(palette.onAccent).rgb, ground)).toBeGreaterThanOrEqual(3);
    }
  });

  it.each(PALETTES)("keeps the rim and the rings at 3:1 along their whole gradient in %s", (_, palette) => {
    const stops = [palette.accent, palette.accent2!, palette.accent3!].map((colour) => parse(colour).rgb);
    for (const [name, ground] of Object.entries(surfaces(palette))) {
      for (const colour of along(stops)) expect(contrast(colour, ground), name).toBeGreaterThanOrEqual(3);
    }
  });

  it.each(PALETTES)("keeps good, warning and bad apart for every kind of colour vision in %s", (_, { ok, warn, bad }) => {
    for (const [sight, matrix] of Object.entries(SIGHTS)) {
      for (const [a, b] of [[ok, warn], [warn, bad], [ok, bad]]) {
        expect(apart(parse(a).rgb, parse(b).rgb, matrix), `${a} and ${b} with ${sight}`).toBeGreaterThan(0.09);
      }
    }
  });

  it.each(PALETTES)("has no theme colour that reads as good or as a warning in %s", (_, palette) => {
    for (const own of ["accent", "accent2", "accent3"] as const) {
      expect(apart(parse(palette[own]!).rgb, parse(palette.ok).rgb, SIGHTS.normal), `${own} and ok`).toBeGreaterThan(0.1);
      expect(apart(parse(palette[own]!).rgb, parse(palette.warn).rgb, SIGHTS.normal), `${own} and warn`).toBeGreaterThan(0.07);
    }
    for (const own of ["accent", "accent2"] as const) {
      expect(apart(parse(palette[own]!).rgb, parse(palette.bad).rgb, SIGHTS.normal), `${own} and bad`).toBeGreaterThan(0.1);
    }
  });
});
