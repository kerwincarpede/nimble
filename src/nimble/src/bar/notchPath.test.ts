import { expect, it } from "vitest";
import { notchPath } from "./notchPath";

const commands = (path: string) => path.replace(/[^MLCZ]/g, "");
const numbers = (path: string) => (path.match(/-?[\d.]+/g) ?? []).map(Number);

it("draws the body and both flares as one outline", () => {
  const path = notchPath(120, { width: 100, height: 40, corner: 12, flare: 10 });
  expect(path).toMatch(/^path\("M0 0 L0 0 C.* 10 10 L10 28 .* L110 10 C.* 120 0 L120 0 Z"\)$/);
});

it("keeps the same commands in every pose so the outline can animate", () => {
  const closed = notchPath(268, { width: 0, height: 0, corner: 18, flare: 10 });
  const open = notchPath(268, { width: 248, height: 94, corner: 18, flare: 10 });
  expect(commands(closed)).toBe(commands(open));
  expect(numbers(closed)).toHaveLength(numbers(open).length);
  expect(numbers(closed).every((value) => value === 0 || value === 134)).toBe(true);
});

it("starts the flares below the overlap with the extension above", () => {
  expect(notchPath(118, { width: 100, height: 36, corner: 13, flare: 9 }, 1)).toContain("M0 0 L0 1 C");
});
