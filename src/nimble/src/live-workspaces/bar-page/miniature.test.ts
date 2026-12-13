import { describe, expect, it } from "vitest";
import { barsFor, HISENSE, MACBOOK, ownerSetup } from "../../test/mockBarSettings";
import { fitCanvas, placeIn } from "./miniature";

const frames = (bars: { frame: number[] }[]) => bars.map(({ frame }) => frame);

describe("fitCanvas", () => {
  it("keeps a display that already fits", () => {
    const bars = barsFor(ownerSetup(), MACBOOK, "nimble", "top");
    expect(fitCanvas(MACBOOK.size, bars)).toEqual({ size: MACBOOK.size, bars });
  });

  it("shrinks a wide display's bars along their side and keeps their thickness and edge", () => {
    const setup = ownerSetup();
    expect(frames(fitCanvas(HISENSE.size, barsFor(setup, HISENSE, "strip", "top")).bars)).toEqual([[0, 0, 2560, 32]]);
    expect(frames(fitCanvas(HISENSE.size, barsFor(setup, HISENSE, "rail", "right")).bars)).toEqual([[2516, 0, 44, 1600]]);
    expect(frames(fitCanvas(HISENSE.size, barsFor(setup, HISENSE, "nimble", "left")).bars)).toEqual([[0, 0, 48, 1600], [1010, 0, 540, 46]]);
  });
});

describe("placeIn", () => {
  it("covers a tile and holds the bar's edge", () => {
    expect(placeIn({ width: 160, height: 100 }, [3200, 1800], "right")).toEqual({ scale: 100 / 1800, x: 160 - 3200 * 100 / 1800, y: 0 });
    expect(placeIn({ width: 160, height: 100 }, [1600, 1000], null)).toEqual({ scale: 0.1, x: 0, y: 0 });
  });
});
