import { describe, expect, it } from "vitest";
import { readCss } from "../test/css";

const styles = readCss("src/App.css");
const light = styles.slice(0, styles.indexOf("@media (prefers-color-scheme: dark)"));
const token = (name: string) => {
  const colour = light.match(new RegExp(`--${name}: #([0-9a-f]{6});`))![1];
  return [0, 2, 4].map((at) => Number.parseInt(colour.slice(at, at + 2), 16) / 255);
};
const luminance = (rgb: number[]) => rgb
  .map((channel) => channel <= 0.04045 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4)
  .reduce((sum, channel, index) => sum + channel * [0.2126, 0.7152, 0.0722][index], 0);
const contrast = (a: number[], b: number[]) => {
  const [lighter, darker] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (lighter + 0.05) / (darker + 0.05);
};
const TAG_TINT = 0.13;

describe("small text in the light theme", () => {
  it.each(["app", "folder", "url", "cmd", "launch", "rearrange", "menu", "workspace"])("keeps the %s tag readable, chosen or not", (kind) => {
    const text = token(`ty-${kind}`);
    const page = token("bg");
    const tint = text.map((channel, index) => channel * TAG_TINT + page[index] * (1 - TAG_TINT));
    expect(contrast(text, tint)).toBeGreaterThanOrEqual(4.5);
    expect(contrast(text, page)).toBeGreaterThanOrEqual(4.5);
  });

  it.each(["ok", "bad"])("keeps %s text readable on the page and on a card", (name) => {
    expect(contrast(token(name), token("bg"))).toBeGreaterThanOrEqual(4.5);
    expect(contrast(token(name), token("surface"))).toBeGreaterThanOrEqual(4.5);
  });
});
