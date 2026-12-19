import { describe, expect, it } from "vitest";
import { clearDisplayPeek, layoutsInCycle, saveScrolling, scrollingFor, scrollingSettings, setDisplayPeek, setInCycle, setOwnPeek, stripWindows, type Scrolling, type StripScene } from "./scrolling";
import type { DisplayInfo, TilingSettings } from "./tiling";

const gaps = { horizontal: 8, vertical: 8, top: 10, bottom: 10, left: 10, right: 10 };

function scene(change: Partial<Scrolling> = {}, rest: Partial<StripScene> = {}) {
  return stripWindows({
    area: { width: 1000, height: 600 }, gaps, scrolling: { ...scrollingSettings(null), ...change }, windows: 5, centre: 2, ...rest,
  });
}

const across = (windows: ReturnType<typeof scene>, index: number) => [windows[index].x, windows[index].x + windows[index].width];

describe("where Scrolling puts windows", () => {
  it("centres the focused window, tucks the left one and runs the right one off the edge", () => {
    const windows = scene();
    expect(across(windows, 2)).toEqual([128, 872]);
    expect(across(windows, 1)).toEqual([10, 754]);
    expect(across(windows, 3)).toEqual([880, 1624]);
    expect(windows.map(({ hidden }) => hidden)).toEqual([true, false, false, false, true]);
    expect(across(windows, 0)).toEqual([128, 872]);
  });

  it("keeps the right window on its display when another is beside it", () => {
    expect(across(scene({}, { after: true }), 3)).toEqual([880, 990]);
    expect(across(scene({ shared: "tuck" }, { after: true }), 3)).toEqual([246, 990]);
    expect(across(scene({ peek: { left: 40, right: 40 } }, { after: true }), 3)).toEqual([600, 784]);
  });

  it("runs both off the edge, tucks where a display is, or resizes both to fit", () => {
    expect(across(scene({ sides: "edge" }), 1)).toEqual([-624, 120]);
    expect(across(scene({ sides: "edge" }, { before: true }), 1)).toEqual([10, 754]);
    expect(across(scene({ sides: "fit" }), 1)).toEqual([10, 120]);
    expect(across(scene({ sides: "fit" }), 3)).toEqual([880, 990]);
  });

  it("scrolls up and down on a portrait display and tucks the window above", () => {
    const windows = scene({ sides: "edge" }, { area: { width: 600, height: 1000 } });
    expect(windows.slice(1, 4).map(({ x, y, width, height }) => [x, y, width, height])).toEqual([[10, 10, 580, 744], [10, 128, 580, 744], [10, 880, 580, 744]]);
  });

  it("leaves space at the ends or wraps around", () => {
    expect(scene({}, { centre: 0 })[4].hidden).toBe(true);
    expect(across(scene({ ends: "wrap" }, { centre: 0 }), 4)).toEqual([10, 754]);
  });

  it("keeps a single window centred or fills the display", () => {
    expect(across(scene({}, { windows: 1, centre: 0 }), 0)).toEqual([128, 872]);
    expect(across(scene({ single: "fill" }, { windows: 1, centre: 0 }), 0)).toEqual([10, 990]);
  });

  it("splits the main area and scrolls the group together", () => {
    const halves = scene({ zones: "halves" }, { windows: 4, centre: 0 });
    expect([0, 1, 2].map((index) => across(halves, index))).toEqual([[128, 496], [504, 872], [880, 1248]]);
    const rows = scene({ zones: "top-and-bottom" }, { windows: 2, centre: 0 });
    expect(rows.map(({ y, height }) => [y, height])).toEqual([[10, 286], [304, 286]]);
    const three = scene({ zones: "main-and-two" }, { windows: 3, centre: 0 });
    expect(three).toHaveLength(3);
    expect(three[1].x).toBe(three[2].x);
    expect(three[0].width).toBeGreaterThan(three[1].width);
  });

  it("gives the main window the whole width when the sides show nothing", () => {
    expect(across(scene({ peek: { left: 0, right: 0 } }), 2)).toEqual([10, 990]);
  });
});

describe("Scrolling settings", () => {
  const studio: DisplayInfo = { id: "S", name: "Studio" };
  const side: DisplayInfo = { id: "P", name: "Portrait" };
  const displays = [studio, side];

  it("reads one amount, each side, and a display's own", () => {
    expect(scrollingSettings({ scrolling: { peek: 90 } }).peek).toEqual({ left: 40, right: 40 });
    const tiling: TilingSettings = { scrolling: { peek: { left: 5 } }, displays: [{ name: "Studio", scrolling: { peek: { right: 20 } } }] };
    expect(scrollingFor(tiling, studio, displays).peek).toEqual({ left: 5, right: 20 });
    expect(scrollingFor(tiling, side, displays).peek).toEqual({ left: 5, right: 12 });
  });

  it("saves one setting and keeps fields it doesn't know", () => {
    expect(saveScrolling({ scrolling: { ends: "wrap", later: 1 } }, { sides: "fit" }).scrolling).toEqual({ ends: "wrap", later: 1, sides: "fit" });
  });

  it("gives a display its own amount and returns it to the default", () => {
    const one = setDisplayPeek({ inner: 4 }, studio, displays, "left", 18);
    expect(one).toEqual({ inner: 4, displays: [{ name: "Studio", scrolling: { peek: { left: 18 } } }] });
    const both = setDisplayPeek(one, studio, displays, "right", 18);
    expect(both.displays?.[0].scrolling).toEqual({ peek: 18 });
    const left = setDisplayPeek(both, studio, displays, "left", null);
    expect(left.displays?.[0].scrolling).toEqual({ peek: { right: 18 } });
    expect(setDisplayPeek(left, studio, displays, "right", null)).toEqual({ inner: 4 });
    expect(setDisplayPeek({ inner: 4 }, studio, displays, "right", null)).toEqual({ inner: 4 });
  });

  it("keeps the display's other settings when its amount is cleared", () => {
    const tiling: TilingSettings = { displays: [{ id: "P", layout: "tiles", scrolling: { peek: 9 } }] };
    const left = setDisplayPeek(tiling, side, displays, "left", null);
    expect(setDisplayPeek(left, side, displays, "right", null).displays).toEqual([{ id: "P", layout: "tiles" }]);
  });

  it("saves a display's amounts as given, even when both sides match", () => {
    const tiling: TilingSettings = { displays: [{ id: "P", layout: "tiles" }] };
    const split = setOwnPeek(tiling, side, displays, { left: 20, right: 20 });
    expect(split.displays).toEqual([{ id: "P", layout: "tiles", scrolling: { peek: { left: 20, right: 20 } } }]);
    expect(setOwnPeek(split, side, displays, 20).displays).toEqual([{ id: "P", layout: "tiles", scrolling: { peek: 20 } }]);
    expect(clearDisplayPeek(split, side, displays)).toEqual(tiling);
  });

  it("leaves Float out of the cycle until it is added", () => {
    expect(layoutsInCycle({})).not.toContain("float");
    const withFloat = setInCycle({}, "float", true);
    expect(withFloat.cycleLayouts).toEqual(["tiles", "accordion", "scrolling", "zones", "float"]);
    expect(layoutsInCycle(withFloat)).toContain("float");
    expect(setInCycle(withFloat, "float", false)).toEqual({});
  });

  it("keeps the cycle in order, never empty, and unsaved when it holds the default layouts", () => {
    expect(layoutsInCycle(null)).toEqual(["tiles", "accordion", "scrolling", "zones"]);
    const some = setInCycle(setInCycle({}, "accordion", false), "zones", false);
    expect(some.cycleLayouts).toEqual(["tiles", "scrolling"]);
    const last = setInCycle(some, "tiles", false);
    expect(setInCycle(last, "scrolling", false)).toBe(last);
    expect(setInCycle(setInCycle(some, "zones", true), "accordion", true)).toEqual({});
    expect(layoutsInCycle({ cycleLayouts: ["zones", "tiles"] })).toEqual(["tiles", "zones"]);
  });
});
