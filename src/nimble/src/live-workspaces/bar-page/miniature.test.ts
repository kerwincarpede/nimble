import { describe, expect, it } from "vitest";
import { barsFor, HISENSE, MACBOOK, ownerSetup } from "../../test/mockBarSettings";
import { fitCanvas, placeIn } from "./miniature";

const frames = (bars: { frame: number[] }[]) => bars.map(({ frame }) => frame);

describe("fitCanvas", () => {
  it("keeps a display that already fits", () => {
    const small = { ...MACBOOK, size: [700, 440] as [number, number] };
    const bars = barsFor(ownerSetup(), small, "nimble", "top");
    expect(fitCanvas(small.size, bars)).toEqual({ size: small.size, bars });
  });

  it("redraws a display on a tile-sized canvas: bars shrink along their side and keep their thickness and edge", () => {
    const setup = ownerSetup();
    expect(fitCanvas(MACBOOK.size, barsFor(setup, MACBOOK, "nimble", "top"))).toMatchObject({ size: [720, 450] });
    expect(frames(fitCanvas(MACBOOK.size, barsFor(setup, MACBOOK, "nimble", "top")).bars)).toEqual([[0, 0, 720, 70]]);
    expect(frames(fitCanvas(HISENSE.size, barsFor(setup, HISENSE, "strip", "top")).bars)).toEqual([[0, 0, 720, 32]]);
    expect(frames(fitCanvas(HISENSE.size, barsFor(setup, HISENSE, "rail", "right")).bars)).toEqual([[676, 0, 44, 450]]);
    expect(frames(fitCanvas(HISENSE.size, barsFor(setup, HISENSE, "nimble", "left")).bars)).toEqual([[0, 0, 48, 450], [90, 0, 540, 46]]);
  });
});

describe("placeIn", () => {
  it("covers a tile and holds the bar's edge", () => {
    expect(placeIn({ width: 160, height: 100 }, [3200, 1800], "right")).toEqual({ scale: 100 / 1800, x: 160 - 3200 * 100 / 1800, y: 0 });
    expect(placeIn({ width: 160, height: 100 }, [1600, 1000], null)).toEqual({ scale: 0.1, x: 0, y: 0 });
  });
});
