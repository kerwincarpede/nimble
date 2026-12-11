import { describe, expect, it } from "vitest";
import { fitDisplays, freeArea, inOrder, MAX_DRAWN, windowFrames } from "./layout";

const screen = (id: string, x: number, width: number, height: number) => ({ id, name: id, primary: false, workArea: { x, y: 0, width, height } });
const gaps = { horizontal: 10, vertical: 10, top: 10, bottom: 10, left: 10, right: 10 };

describe("fitDisplays", () => {
  it("draws every display at one scale, inside the board", () => {
    const { widths, gap } = fitDisplays([{ width: 2000, height: 1250 }, { width: 2500, height: 1400 }, { width: 1080, height: 1920 }], 900, 600);
    expect(widths[1] / widths[0]).toBeCloseTo(1.25, 1);
    expect(widths.reduce((sum, width) => sum + width, 0) + gap * 2).toBeLessThanOrEqual(860);
  });

  it("keeps the map to part of the page, between a smallest and a largest height", () => {
    const display = [{ width: 1600, height: 1000 }];
    const height = (page: number) => Math.round(fitDisplays(display, 2000, page).widths[0] / 1.6);
    expect(height(200)).toBe(112);
    expect(height(800)).toBe(240);
    expect(height(3000)).toBe(330);
    expect(fitDisplays([], 900, 600).widths).toEqual([]);
  });

  it("orders displays from left to right", () => {
    expect(inOrder([screen("B", 100, 10, 10), screen("A", 0, 10, 10)]).map(({ id }) => id)).toEqual(["A", "B"]);
  });
});

describe("windowFrames", () => {
  const area = { width: 1000, height: 500 };
  it("fills the area with one window and stacks the rest beside the first, up to a limit", () => {
    expect(windowFrames(area, "tiles", gaps, 30, 0)).toEqual([]);
    expect(windowFrames(area, "tiles", gaps, 30, 1)).toEqual([{ x: 1, y: 2, width: 98, height: 96 }]);
    const three = windowFrames(area, "tiles", gaps, 30, 3);
    expect(three[1].x).toBe(three[2].x);
    expect(three[2].y + three[2].height).toBeCloseTo(98);
    expect(windowFrames(area, "tiles", gaps, 30, 40)).toHaveLength(MAX_DRAWN);
  });

  it("puts the first window on top on a portrait display, and offsets Accordion windows", () => {
    const portrait = windowFrames({ width: 500, height: 1000 }, "tiles", gaps, 30, 2);
    expect(portrait[1].y).toBeGreaterThan(portrait[0].y + portrait[0].height);
    const accordion = windowFrames(area, "accordion", gaps, 30, 3);
    expect(accordion.map(({ x }) => x)).toEqual([1, 4, 7]);
    expect(accordion[2].x + accordion[2].width).toBeCloseTo(99);
  });
});

describe("freeArea", () => {
  it("uses the space the bar leaves, or makes room for one", () => {
    const display = screen("A", 100, 1000, 800);
    expect(freeArea({ ...display, availableArea: { x: 148, y: 32, width: 952, height: 768 } }, true)).toEqual({ x: 48, y: 32, width: 952, height: 768 });
    expect(freeArea(display, true)).toEqual({ x: 0, y: 34, width: 1000, height: 766 });
    expect(freeArea(display, false)).toEqual({ x: 0, y: 0, width: 1000, height: 800 });
  });
});
