import { describe, expect, it } from "vitest";
import type { DeviceAudio, DevicePower } from "../device/api";
import { batteryLook, cpuLook, memoryLook, RING_LENGTH, ringLook, volumeLook } from "./glyphState";

const battery = (percent: number, power: DevicePower = { kind: "discharging", minutes: 60 }) => batteryLook({ percent, power });
const audio = (volume: number | null, muted = false): DeviceAudio =>
  ({ outputId: 1, name: "Speakers", volume, volumeSettable: true, muted, muteSettable: true });

describe("state glyphs", () => {
  it("fills the battery's four cells by level, none below 5%, and badges a low battery off power", () => {
    expect([100, 88, 87, 63, 62, 38, 37, 5, 4, 0].map((level) => battery(level).cells)).toEqual([4, 4, 3, 3, 2, 2, 1, 1, 0, 0]);
    expect(battery(21)).toMatchObject({ tone: undefined, badge: false, power: "battery" });
    expect(battery(20)).toMatchObject({ tone: "bad", badge: true });
    expect(battery(12, { kind: "charging", minutes: 50 })).toMatchObject({ power: "charging", tone: "power", badge: false });
    expect(battery(80, { kind: "pluggedIn" })).toMatchObject({ power: "plugged", tone: "power" });
    expect(battery(100, { kind: "charged" })).toMatchObject({ power: "plugged", tone: "power" });
  });

  it("draws volume as up to three waves, a cross when muted, a dash for an unknown level and a dashed speaker with no output", () => {
    expect([0, 1, 33, 34, 66, 67, 100].map((level) => volumeLook(audio(level)).waves)).toEqual([0, 1, 1, 2, 2, 3, 3]);
    expect(volumeLook(audio(45, true))).toMatchObject({ kind: "muted", waves: 0, tone: "muted" });
    expect(volumeLook(audio(null)).kind).toBe("unknown");
    expect(volumeLook(audio(null)).tone).toBeUndefined();
    expect(volumeLook(null)).toMatchObject({ kind: "none", tone: "muted", badge: false });
  });

  it("fills the CPU's core by load, amber when high, red with a badge when very high", () => {
    expect([0, 29, 30, 69, 70, 89, 90, 100].map((load) => cpuLook(load).band)).toEqual([0, 0, 1, 1, 2, 2, 3, 3]);
    expect(cpuLook(75)).toMatchObject({ tone: "warn", badge: false, word: "high load" });
    expect(cpuLook(95)).toMatchObject({ tone: "bad", badge: true, word: "very high load" });
    expect(cpuLook(null)).toMatchObject({ band: null, tone: "muted", word: "no reading" });
  });

  it("lights memory's dies by use and colours them only by pressure", () => {
    expect([10, 39, 40, 74, 75, 99].map((used) => memoryLook(used, "normal").lit)).toEqual([1, 1, 2, 2, 3, 3]);
    expect(memoryLook(60, "warning")).toMatchObject({ tone: "warn", badge: false });
    expect(memoryLook(60, "critical")).toMatchObject({ tone: "bad", badge: true });
    expect(memoryLook(95, null)).toMatchObject({ tone: undefined, badge: false, word: null });
    expect(memoryLook(null, "critical")).toMatchObject({ lit: null, tone: "muted", badge: false });
  });

  it("draws an AI ring's arc for what is left, its tone and pace, and each state apart", () => {
    const live = ringLook(58, "live", false, 25);
    expect(live.arc).toBeCloseTo(0.58 * RING_LENGTH);
    expect(live.pip!.x).toBeCloseTo(23);
    expect(live.pip!.y).toBeCloseTo(12);
    expect(live).toMatchObject({ tone: undefined, badge: false, dashed: false, faded: false });
    expect(ringLook(29, "live", false, null)).toMatchObject({ tone: "warn", pip: null });
    expect(ringLook(9, "live", false, null).tone).toBe("bad");
    expect(ringLook(0, "live", false, 50)).toMatchObject({ arc: 0, badge: true, tone: "bad" });
    expect(ringLook(40, "stale", false, null)).toMatchObject({ dashed: true, stale: true, faded: false });
    expect(ringLook(40, "waiting", false, null)).toMatchObject({ faded: true, tone: "muted", badge: false });
    expect(ringLook(40, "live", true, null)).toMatchObject({ state: "checking", faded: true });
    expect(ringLook(40, "error", false, null)).toMatchObject({ faded: true, tone: "muted" });
    expect(ringLook(40, "signin", false, 30)).toMatchObject({ arc: 0, pip: null, dashed: true, dim: true, badge: true });
    expect(ringLook(null, "none", false, null)).toMatchObject({ arc: 0, dashed: true, dim: true, badge: false });
  });
});
