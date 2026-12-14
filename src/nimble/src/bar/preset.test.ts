import { readFileSync } from "node:fs";
import { expect, it } from "vitest";
import { DEFAULT_PRESET, copyName, presetValues, storedPreset } from "./preset";

const studio = JSON.parse(readFileSync("../../docs/design/workspace-bar-studio/settings.json", "utf8")) as { default: unknown };

it("ships the studio's Default preset, inset from the side and with the capsules at the edges", () => {
  expect(DEFAULT_PRESET).toEqual({ ...(studio.default as object), inset: 6, edge: 28, capAlign: "edges", curFill: "ink", effects: "nimble" });
});

it("round-trips stored hundredths and fills gaps from Default", () => {
  const stored = storedPreset({ ...DEFAULT_PRESET, tint: 0.37, tracking: -0.015, theme: "black" });
  expect(stored.tint).toBe(37);
  expect(stored.tracking).toBe(-150);
  expect(presetValues(stored)).toEqual({ ...DEFAULT_PRESET, tint: 0.37, tracking: -0.015, theme: "black" });
  expect(presetValues({ capH: 9900, theme: "neon" as never })).toEqual({ ...DEFAULT_PRESET, capH: 36 });
  expect(presetValues(null)).toEqual(DEFAULT_PRESET);
});

it("fills the marker with the accent only when the look asks for it, and reads any other value as ink", async () => {
  const { presetStyle } = await import("./presetStyle");
  expect(presetValues({ curFill: "accent" }).curFill).toBe("accent");
  expect(presetValues({ curFill: "glitter" as never }).curFill).toBe("ink");
  expect(presetStyle(storedPreset({ ...DEFAULT_PRESET, curFill: "accent" })).data["data-marker-fill"]).toBe("accent");
  expect(presetStyle(storedPreset(DEFAULT_PRESET)).data["data-marker-fill"]).toBeUndefined();
  expect(presetStyle({ ...storedPreset(DEFAULT_PRESET), curFill: "glitter" as never }).data["data-marker-fill"]).toBeUndefined();
});

it("reads the motion profile, falling back to Nimble's for anything unknown, and marks the bar only for another profile", async () => {
  const { presetStyle } = await import("./presetStyle");
  expect(presetValues({ effects: "morph" }).effects).toBe("morph");
  expect(presetValues({ effects: "wobble" as never }).effects).toBe("nimble");
  expect(presetValues({ effects: 3 as never }).effects).toBe("nimble");
  expect(presetValues({}).effects).toBe("nimble");
  expect(presetStyle(storedPreset({ ...DEFAULT_PRESET, effects: "quiet" })).data["data-effects"]).toBe("quiet");
  expect(presetStyle(storedPreset(DEFAULT_PRESET)).data["data-effects"]).toBeUndefined();
  expect(presetStyle({ ...storedPreset(DEFAULT_PRESET), effects: "wobble" as never }).data["data-effects"]).toBeUndefined();
});

it("sizes the capsule row as Rust does, with shadow room and the notch tab", async () => {
  const { capsuleRow } = await import("./preset");
  expect(capsuleRow(DEFAULT_PRESET, true)).toBe(46);
  expect(capsuleRow({ ...DEFAULT_PRESET, extH: 40, capH: 20, inset: 0 }, false)).toBe(40);
  expect(capsuleRow({ ...DEFAULT_PRESET, extH: 40, capH: 20, inset: 0 }, true)).toBe(28);
});

it("names copies without clashing", () => {
  expect(copyName("Default", ["Default"])).toBe("Default copy");
  expect(copyName("Default", ["Default copy", "Default copy 2"])).toBe("Default copy 3");
});
