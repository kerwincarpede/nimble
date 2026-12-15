import { describe, expect, it } from "vitest";
import { barsFor, HISENSE, MACBOOK, ownerSetup } from "../../test/mockBarSettings";
import { fitCanvas, placeIn } from "./miniature";

const frames = (bars: { frame: number[] }[]) => bars.map(({ frame }) => frame);

describe("fitCanvas", () => {
  it("keeps a display that already fits", () => {
    const small = { ...MACBOOK, size: [700, 440] as [number, number] };
    const bars = barsFor(ownerSetup(), small, "monolith", "top");
    expect(fitCanvas(small.size, bars)).toEqual({ size: small.size, bars });
  });

  it("redraws a display on a tile-sized canvas: bars shrink along their side and keep their thickness and edge", () => {
    const setup = ownerSetup();
    const [ember] = barsFor(setup, HISENSE, "ember", "top");
    const [right] = barsFor(setup, HISENSE, "monolith", "right");
    expect(fitCanvas(MACBOOK.size, barsFor(setup, MACBOOK, "ember", "top"))).toMatchObject({ size: [720, 450] });
    expect(frames(fitCanvas(HISENSE.size, [ember]).bars)).toEqual([[0, 0, 720, ember.frame[3]]]);
    const fitted = fitCanvas(HISENSE.size, [right]).bars[0].frame;
    expect(fitted[2]).toBe(right.frame[2]);
    expect(fitted[0]).toBeGreaterThan(720 / 2);
    expect(fitted[0] + fitted[2]).toBeLessThanOrEqual(720);
  });
});

describe("placeIn", () => {
  it("covers a tile and holds the bar's edge", () => {
    expect(placeIn({ width: 160, height: 100 }, [3200, 1800], "right")).toEqual({ scale: 100 / 1800, x: 160 - 3200 * 100 / 1800, y: 0 });
    expect(placeIn({ width: 160, height: 100 }, [1600, 1000], null)).toEqual({ scale: 0.1, x: 0, y: 0 });
  });
});
