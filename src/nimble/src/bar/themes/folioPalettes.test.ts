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
const mix = (a: Rgb, b: Rgb, share: number) => over({ rgb: a, alpha: share }, b);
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

const PALETTES = paletteOptions(THEMES.folio).flatMap(({ title, colours }) => (["dark", "light"] as const).map((appearance) =>
  [`${title}, ${appearance}`, { ...THEMES.folio.palettes[appearance], ...colours?.[appearance] }] as [string, ThemePalette]));

const INK_ON_A_CARD = 0.06;
const INK_UNDER_THE_POINTER = 0.11;
const STRONGEST_TONE_TINT = 0.12;

describe("Folio's palettes", () => {
  it("has an Original and five named palettes, each dark and light", () => {
    expect(PALETTES).toHaveLength(12);
  });

  it.each(PALETTES)("prints on solid paper in %s", (_, { surface, panel }) => {
    expect([parse(surface).alpha, parse(panel).alpha]).toEqual([1, 1]);
    expect(panel).toBe(surface);
  });

  it.each(PALETTES)("keeps text at 4.5:1 on every ground in %s", (_, palette) => {
    const rgb = (key: keyof ThemePalette) => parse(palette[key]!).rgb;
    const paper = rgb("surface");
    const grounds: Record<string, Rgb> = {
      paper,
      "an open reading": over(parse(palette.segment), paper),
      "a card": mix(rgb("ink"), paper, INK_ON_A_CARD),
      "a card under the pointer": mix(rgb("ink"), paper, INK_UNDER_THE_POINTER),
    };
    for (const [name, ground] of Object.entries(grounds)) {
      for (const key of ["ink", "inkMuted"] as const) expect(contrast(rgb(key), ground), `${key} on ${name}`).toBeGreaterThanOrEqual(4.5);
    }
    for (const key of ["ok", "warn", "bad"] as const) {
      for (const [name, ground] of [["paper", paper], ["an open reading", grounds["an open reading"]], ["a card", grounds["a card"]], ["its own tint", mix(rgb(key), paper, STRONGEST_TONE_TINT)]] as const) {
        expect(contrast(rgb(key), ground), `${key} on ${name}`).toBeGreaterThanOrEqual(4.5);
      }
    }
  });

  it.each(PALETTES)("keeps the ink tab readable in %s", (_, palette) => {
    const tab = parse(palette.accent).rgb;
    const name = parse(palette.onAccent).rgb;
    expect(contrast(tab, parse(palette.surface).rgb), "the tab on paper").toBeGreaterThanOrEqual(4.5);
    expect(contrast(name, tab), "its name").toBeGreaterThanOrEqual(4.5);
    expect(contrast(mix(name, tab, 0.78), tab), "its number").toBeGreaterThanOrEqual(4.5);
  });

  it.each(PALETTES)("keeps marks at 3:1 in %s", (_, palette) => {
    const paper = parse(palette.surface).rgb;
    const ink = parse(palette.ink).rgb;
    const marks: Record<string, Rgb> = {
      chart: parse(palette.chart!).rgb,
      meter: parse(palette.meter!).rgb,
      pace: parse(palette.pace!).rgb,
      accent2: parse(palette.accent2!).rgb,
      "the outline of a Workspace showing elsewhere": mix(ink, paper, 0.6),
      "an efficiency core": mix(ink, paper, 0.56),
    };
    for (const [name, mark] of Object.entries(marks)) expect(contrast(mark, paper), name).toBeGreaterThanOrEqual(3);
  });

  it.each(PALETTES)("keeps good, warning and bad apart for every kind of colour vision in %s", (_, { ok, warn, bad }) => {
    for (const [sight, matrix] of Object.entries(SIGHTS)) {
      for (const [a, b] of [[ok, warn], [warn, bad], [ok, bad]]) {
        expect(apart(parse(a).rgb, parse(b).rgb, matrix), `${a} and ${b} with ${sight}`).toBeGreaterThan(0.09);
      }
    }
  });
});
