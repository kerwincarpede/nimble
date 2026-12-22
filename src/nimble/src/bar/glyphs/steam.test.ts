import { readFileSync } from "node:fs";
import { expect, it } from "vitest";

const styles = readFileSync("src/bar/glyphs/glyphs.css", "utf8");

it("wakes the bar only when the cup's steam visibly changes", () => {
  expect(styles).toContain("animation: bar-cup-steam 1.4s step-end infinite alternate;");
  const steps = /@keyframes bar-cup-steam \{\n([\s\S]*?)\n\}/.exec(styles)?.[1] ?? "";
  const opacity = steps.split("\n").map((step) => Number(/opacity: ([\d.]+)/.exec(step)?.[1]));
  expect(opacity.length).toBeLessThan(20);
  expect([opacity[0], opacity[opacity.length - 1]]).toEqual([0.999, 0.35]);
  opacity.slice(1).forEach((value, index) => expect(opacity[index] - value).toBeLessThan(0.06));
});

it("rests the steam where WebKit clips it as it does while it moves", () => {
  const rest = /@keyframes bar-cup-steam \{\n\s*0% \{ opacity: ([\d.]+); translate: 0 (-?[\d.]+)px; \}/.exec(styles);
  expect(Number(rest?.[1])).toBeLessThan(1);
  expect(Number(rest?.[1])).toBeGreaterThan(0.99);
  expect(Number(rest?.[2])).toBeLessThan(0);
  expect(Number(rest?.[2])).toBeGreaterThan(-0.0923);
});
