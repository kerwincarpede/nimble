import { readFileSync } from "node:fs";
import { expect, it } from "vitest";

const styles = readFileSync("src/App.css", "utf8");

it("wakes the page only when the status dot's ring visibly changes", () => {
  expect(/\n\.live \{[^}]*\}/.exec(styles)?.[0]).toContain("animation: live-steps 2.6s step-end infinite;");
  const steps = /@keyframes live-steps \{\n([\s\S]*?)\n\}/.exec(styles)?.[1] ?? "";
  const spread = steps.split("\n").map((step) => Number(/0 0 0 ([\d.]+)/.exec(step)?.[1]));
  expect(spread.length).toBeLessThan(20);
  expect([spread[0], spread[spread.length - 1]]).toEqual([0, 6]);
  spread.slice(1).forEach((value, index) => expect(value - spread[index]).toBeLessThan(0.4));
});
