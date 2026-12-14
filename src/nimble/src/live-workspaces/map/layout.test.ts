import { describe, expect, it } from "vitest";
import { scrollingSettings } from "../scrolling";
import type { BarLayout, BarPreview } from "../../bar/api";
import { barMagnify, besideDisplay, fitDisplays, freeArea, inOrder, MAX_DRAWN, scrollingFrames, windowFrames } from "./layout";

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
    expect(height(200)).toBe(96);
    expect(height(800)).toBe(192);
    expect(height(3000)).toBe(280);
    expect(Math.round(fitDisplays(display, 2000, 800, 150).widths[0] / 1.6)).toBe(150);
    expect(Math.round(fitDisplays(display, 2000, 800, 40).widths[0] / 1.6)).toBe(96);
    expect(fitDisplays(display, 2000, 800, 150).height).toBe(150);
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

describe("Scrolling on the map", () => {
  const none = { horizontal: 0, vertical: 0, top: 0, bottom: 0, left: 0, right: 0 };
  const scene = { area: { width: 1000, height: 500 }, scrolling: scrollingSettings({ scrolling: { peek: 10 } }), gaps: none, windows: 4, before: false, after: false };

  it("puts the centred window last, in front of its neighbours, and leaves out the windows behind it", () => {
    expect(scrollingFrames({ ...scene, centred: 2 })).toEqual([
      { window: 1, main: false, frame: { x: 0, y: 0, width: 80, height: 100 } },
      { window: 3, main: false, frame: { x: 90, y: 0, width: 80, height: 100 } },
      { window: 2, main: true, frame: { x: 10, y: 0, width: 80, height: 100 } },
    ]);
    expect(scrollingFrames(scene).find(({ main }) => main)?.window).toBe(1);
    expect(scrollingFrames({ ...scene, windows: 1 }).map(({ window }) => window)).toEqual([0]);
    expect(scrollingFrames({ ...scene, windows: 0 })).toEqual([]);
  });

  it("narrows the right window where another display is beside it, and marks the focused window in a split main area", () => {
    expect(scrollingFrames({ ...scene, after: true }).find(({ window }) => window === 2)?.frame).toEqual({ x: 90, y: 0, width: 10, height: 100 });
    const halves = scrollingFrames({ ...scene, scrolling: { ...scene.scrolling, zones: "halves" }, centred: 3 });
    expect(halves.map(({ window, main }) => [window, main])).toEqual([[0, false], [1, false], [2, false], [3, true]]);
  });

  it("finds a display on each side, or above and below a portrait one", () => {
    const left = screen("A", 0, 1000, 800);
    const right = screen("B", 1000, 1000, 800);
    expect(besideDisplay(left, [left, right])).toEqual({ before: false, after: true });
    expect(besideDisplay(right, [left, right])).toEqual({ before: true, after: false });
    const portrait = screen("P", 0, 600, 1000);
    expect(besideDisplay(portrait, [portrait, screen("B", 600, 1000, 800)])).toEqual({ before: false, after: false });
    const below = { ...left, workArea: { ...left.workArea, y: 1000 } };
    expect(besideDisplay(portrait, [portrait, below])).toEqual({ before: false, after: true });
    expect(besideDisplay({ id: "Z", name: "Z" }, [left])).toEqual({ before: false, after: false });
  });
});

describe("freeArea", () => {
  it("uses the space the tiler reports, or the space the display's bars leave", () => {
    const display = screen("A", 100, 1000, 800);
    const bar = (layout: BarLayout, frame: BarPreview["frame"], notchHeight = 0): BarPreview =>
      ({ frame, display: { id: "A", layout, notchWidth: 0, notchHeight, notchOffset: 0, narrow: false, widgets: [] } });
    expect(freeArea({ ...display, availableArea: { x: 148, y: 32, width: 952, height: 768 } }, [])).toEqual({ x: 48, y: 32, width: 952, height: 768 });
    expect(freeArea(display, null)).toEqual({ x: 0, y: 0, width: 1000, height: 800 });
    expect(freeArea(display, [bar("capsules", [0, 0, 1000, 70])])).toEqual({ x: 0, y: 46, width: 1000, height: 754 });
    expect(freeArea(display, [bar("full", [0, 0, 1000, 32])])).toEqual({ x: 0, y: 32, width: 1000, height: 768 });
    expect(freeArea(display, [bar("bottom", [0, 748, 1000, 52])])).toEqual({ x: 0, y: 0, width: 1000, height: 772 });
    expect(freeArea(display, [bar("rail-right", [956, 0, 44, 800])])).toEqual({ x: 0, y: 0, width: 956, height: 800 });
    expect(freeArea(display, [bar("rail-left", [0, 0, 48, 800]), bar("notch-tab", [230, 0, 540, 46])])).toEqual({ x: 48, y: 46, width: 952, height: 754 });
    expect(freeArea(display, [bar("rail-left", [0, 0, 48, 800]), bar("notch-tab", [230, 0, 540, 46], 38)])).toEqual({ x: 48, y: 0, width: 952, height: 800 });
    expect(freeArea(display, [bar("rail-right", [956, 0, 44, 800])], 2)).toEqual({ x: 0, y: 0, width: 912, height: 800 });
  });

  it("draws bars thicker only where they would be too thin to see", () => {
    const rail: BarPreview = { frame: [0, 0, 44, 2160], display: { id: "A", layout: "rail-left", notchWidth: 0, notchHeight: 0, notchOffset: 0, narrow: false, widgets: [] } };
    expect(barMagnify([rail], { width: 3840, height: 2160 }, 0.25)).toBe(1);
    expect(barMagnify([rail], { width: 3840, height: 2160 }, 0.1)).toBeCloseTo(10 / 4.4);
    expect(barMagnify([rail], { width: 3840, height: 2160 }, 0.01)).toBe(4);
    expect(barMagnify([], { width: 3840, height: 2160 }, 0.01)).toBe(1);
  });
});
