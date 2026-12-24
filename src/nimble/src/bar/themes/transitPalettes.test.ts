import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { apart, contrast, mix, VISIONS } from "../../test/colour";
import { paletteOptions } from "./paletteChoices";
import { THEMES, type ThemePalette } from "./themes";

const STYLES = readFileSync("src/bar/themes/transit.css", "utf8");
const ORIGINAL = THEMES.transit.palettes;
type Colours = Required<Omit<ThemePalette, "accent3">>;

const PALETTES = paletteOptions(THEMES.transit).flatMap(({ title, colours }) => (["dark", "light"] as const).map((appearance) =>
  [`${title}, ${appearance}`, { ...ORIGINAL[appearance], ...colours?.[appearance] }] as [string, Colours]));

function laid(colour: string, ground: string) {
  const [red, green, blue, percent] = colour.match(/[\d.]+/g)!.map(Number);
  const hex = `#${[red, green, blue].map((channel) => channel.toString(16).padStart(2, "0")).join("")}`;
  return mix(hex, percent / 100, ground);
}

function shareOf(token: string) {
  const share = STYLES.match(new RegExp(`${token}: color-mix\\(in oklab, var\\([^)]+\\) (\\d+)%`))?.[1];
  if (!share) throw new Error(`${token} is not a mix`);
  return Number(share) / 100;
}

const channels = (hex: string) => [1, 3, 5].map((at) => Number.parseInt(hex.slice(at, at + 2), 16) / 255);
const toLinear = (part: number) => part <= .04045 ? part / 12.92 : ((part + .055) / 1.055) ** 2.4;
const toGamma = (part: number) => part <= .0031308 ? part * 12.92 : 1.055 * part ** (1 / 2.4) - .055;

function lab(hex: string) {
  const [r, g, b] = channels(hex).map(toLinear);
  const l = Math.cbrt(.4122214708 * r + .5363325363 * g + .0514459929 * b);
  const m = Math.cbrt(.2119034982 * r + .6806995451 * g + .1073969566 * b);
  const s = Math.cbrt(.0883024619 * r + .2817188376 * g + .6299787005 * b);
  return [
    .2104542553 * l + .793617785 * m - .0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + .4505937099 * s,
    .0259040371 * l + .7827717662 * m - .808675766 * s,
  ];
}

function blended(one: string, share: number, other: string) {
  const below = lab(other);
  const [light, a, b] = lab(one).map((part, at) => part * share + below[at] * (1 - share));
  const l = (light + .3963377774 * a + .2158037573 * b) ** 3;
  const m = (light - .1055613458 * a - .0638541728 * b) ** 3;
  const s = (light - .0894841775 * a - 1.291485548 * b) ** 3;
  return `#${[
    4.0767416621 * l - 3.3077115913 * m + .2309699292 * s,
    -1.2684380046 * l + 2.6097574011 * m - .3413193965 * s,
    -.0041960863 * l - .7034186147 * m + 1.707614701 * s,
  ].map((part) => Math.round(Math.min(1, Math.max(0, toGamma(part))) * 255).toString(16).padStart(2, "0")).join("")}`;
}

function grounds({ surface, panel, segment, segmentHigh, fill }: Colours): Record<string, string> {
  return {
    "the bar": surface,
    "a panel": panel,
    "a card in a panel": laid(fill, panel),
    "a reading under the pointer": laid(segment, surface),
    "a reading whose panel is open": laid(segmentHigh, surface),
  };
}

describe("Transit's palettes", () => {
  it("has an Original and five named palettes, each dark and light", () => {
    expect(PALETTES).toHaveLength(12);
  });

  it.each(PALETTES)("keeps text at 4.5:1 on every surface in %s", (_, palette) => {
    for (const [name, ground] of Object.entries(grounds(palette))) {
      for (const key of ["ink", "inkMuted", "ok", "warn", "bad"] as const) {
        expect(contrast(palette[key], ground), `${key} on ${name}`).toBeGreaterThanOrEqual(4.5);
      }
    }
    for (const key of ["accent", "accent2"] as const) expect(contrast(palette[key], palette.panel), `${key} on a panel`).toBeGreaterThanOrEqual(4.5);
    for (const key of ["ok", "warn"] as const) {
      expect(contrast(palette[key], blended(palette[key], .14, palette.panel)), `${key} on its own tint`).toBeGreaterThanOrEqual(4.5);
    }
    expect(contrast(palette.ink, blended(palette.bad, .16, palette.surface)), "an error").toBeGreaterThanOrEqual(4.5);
    expect(contrast(palette.bad, blended(palette.bad, .16, palette.surface)), "an error's mark").toBeGreaterThanOrEqual(3);
    expect(contrast(palette.onAccent, palette.accent), "the current station's picture").toBeGreaterThanOrEqual(4.5);
    expect(contrast(palette.surface, palette.accent2), "a station's badge").toBeGreaterThanOrEqual(4.5);
  });

  it.each(PALETTES)("keeps the line, its stations and the dials at 3:1 in %s", (_, palette) => {
    for (const [name, ground] of Object.entries(grounds(palette))) {
      for (const key of ["accent", "accent2"] as const) expect(contrast(palette[key], ground), `${key} on ${name}`).toBeGreaterThanOrEqual(3);
    }
    const line = blended(palette.accent2, shareOf("--transit-line"), palette.surface);
    const quiet = blended(palette.inkMuted, shareOf("--transit-quiet"), palette.surface);
    expect(contrast(line, palette.surface), "the line").toBeGreaterThanOrEqual(3);
    expect(contrast(quiet, palette.surface), "an empty station").toBeGreaterThanOrEqual(3);
  });

  it.each(PALETTES)("keeps good, warning and bad apart for every kind of colour vision in %s", (_, { ok, warn, bad }) => {
    for (const vision of VISIONS) for (const [one, other] of [[ok, warn], [warn, bad], [ok, bad]]) {
      expect(apart(one, other, vision), `${one} and ${other} with ${vision}`).toBeGreaterThan(.09);
    }
  });

  it.each(PALETTES)("has no theme colour that reads as good, a warning or bad in %s", (_, palette) => {
    for (const own of ["accent", "accent2"] as const) {
      expect(apart(palette[own], palette.ok, "normal"), `${own} and ok`).toBeGreaterThan(.1);
      expect(apart(palette[own], palette.warn, "normal"), `${own} and warn`).toBeGreaterThan(.07);
      expect(apart(palette[own], palette.bad, "normal"), `${own} and bad`).toBeGreaterThan(.13);
    }
    expect(apart(palette.accent, palette.accent2, "normal"), "the current station and the line").toBeGreaterThan(.1);
  });

  it("writes the Original palette into the stylesheet", () => {
    for (const appearance of ["dark", "light"] as const) {
      const named = Object.entries(ORIGINAL[appearance]).map(([key, value]) =>
        `--theme-${appearance}-${key.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`).replace(/(\D)(\d)$/, "$1-$2")}: ${value};`);
      for (const token of named) expect(STYLES).toContain(token);
    }
  });
});
