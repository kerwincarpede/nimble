import { expect, it } from "vitest";
import { BATTERY_BAR_SECONDS, historyBars } from "./batteryHistory";

it("draws 24 half-hour bars ending with the live charge", () => {
  const end = 1_000_000;
  const bars = historyBars([
    { at: end - 3 * BATTERY_BAR_SECONDS, percent: 30, onPower: false },
    { at: end - 2 * BATTERY_BAR_SECONDS, percent: 15, onPower: false },
    { at: end, percent: 40, onPower: true },
  ], end);
  expect(bars).toHaveLength(24);
  expect(bars.slice(0, 20).every((bar) => bar.state === "none")).toBe(true);
  expect(bars.slice(20)).toEqual([
    { percent: 30, state: "battery" },
    { percent: 15, state: "low" },
    { percent: 15, state: "low" },
    { percent: 40, state: "charging" },
  ]);
});

it("does not count a plugged-in computer as on battery, full or not", () => {
  const end = 1_000_000;
  const bars = historyBars([
    { at: end - BATTERY_BAR_SECONDS, percent: 100, onPower: true },
    { at: end, percent: 12, onPower: true },
  ], end);
  expect(bars.slice(22).map((bar) => bar.state)).toEqual(["charging", "charging"]);
});
