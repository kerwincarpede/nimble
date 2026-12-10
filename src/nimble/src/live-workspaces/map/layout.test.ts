import { describe, expect, it } from "vitest";
import { LABEL_ROOM, placeDisplays, sampleWindows, TOUCH_GAP } from "./layout";

const screen = (id: string, x: number, width: number, height: number, primary = false) =>
  ({ id, name: id, primary, workArea: { x, y: 0, width, height } });

describe("placeDisplays", () => {
  it("orders displays by frame, keeps their tops where the system puts them and picks bar sizes", () => {
    const { placed } = placeDisplays([screen("B", 2000, 1600, 1000, true), screen("A", 0, 1080, 1920), screen("C", 4000, 600, 400), screen("D", 5000, 300, 200)], 4000);
    expect(placed.map(({ display }) => display.id)).toEqual(["A", "B", "C", "D"]);
    expect(placed[0].portrait).toBe(true);
    expect(placed[1].rect.y).toBeCloseTo(placed[0].rect.y);
    expect(placed.map(({ bar }) => bar)).toEqual(["full", "full", "compact", "numbers"]);
  });

  it("arranges displays the way the system does, with room for names between rows", () => {
    const { placed, height } = placeDisplays([
      { id: "main", name: "Wide", primary: true, workArea: { x: 0, y: 0, width: 5120, height: 1440 } },
      { id: "above", name: "TV", primary: false, workArea: { x: 1296, y: -1800, width: 3200, height: 1800 } },
      { id: "laptop", name: "Built-in", primary: false, builtIn: true, workArea: { x: -2056, y: 38, width: 2056, height: 1291 } },
    ], 2000);
    const place = (id: string) => placed.find(({ display }) => display.id === id)!;
    const rect = (id: string) => place(id).rect;
    expect(rect("main").y - rect("above").y - rect("above").height).toBeCloseTo(TOUCH_GAP);
    expect(rect("above").y).toBeGreaterThanOrEqual(LABEL_ROOM);
    expect(rect("main").x - rect("laptop").x - rect("laptop").width).toBeCloseTo(TOUCH_GAP);
    expect(placed.map(({ display, labels, stand }) => [display.id, labels, stand])).toEqual([
      ["laptop", "below", true], ["main", "below", true], ["above", "above", false],
    ]);
    expect(rect("above").x).toBeGreaterThan(rect("main").x);
    expect(rect("above").x + rect("above").width).toBeLessThan(rect("main").x + rect("main").width);
    expect(rect("laptop").y).toBeGreaterThan(rect("main").y);
    expect(rect("laptop").y).toBeLessThan(rect("main").y + rect("main").height);
    expect(height).toBeGreaterThanOrEqual(rect("main").y + rect("main").height + LABEL_ROOM);
  });

  it("shrinks to the height it has, with room for names, and pans below 20%", () => {
    const stacked = [
      { id: "main", name: "Wide", primary: true, workArea: { x: 0, y: 0, width: 5120, height: 1440 } },
      { id: "above", name: "TV", primary: false, workArea: { x: 1296, y: -1800, width: 3200, height: 1800 } },
    ];
    const roomy = placeDisplays(stacked, 2000);
    const fitted = placeDisplays(stacked, 2000, 500);
    expect(fitted.height).toBeLessThanOrEqual(500.01);
    expect(fitted.scale).toBeLessThan(roomy.scale);
    expect(fitted.scrolls).toBe(false);
    expect(placeDisplays(stacked, 2000, 260).scrolls).toBe(true);
  });

  it("fits four displays in a row, scales down to 20% and then scrolls", () => {
    const four = placeDisplays([screen("A", 0, 1080, 1920), screen("B", 1080, 2560, 1440), screen("C", 3640, 1512, 982), screen("D", 5152, 2560, 1440)], 640);
    expect(four.scrolls).toBe(false);
    expect(four.width).toBeLessThanOrEqual(640);
    const wide = placeDisplays([screen("A", 0, 3000, 1000), screen("B", 3000, 3000, 1000)], 300);
    expect(wide.scale).toBeCloseTo(0.2);
    expect(wide.scrolls).toBe(true);
    expect(placeDisplays([screen("A", 0, 1000, 600)], 2000).scale).toBe(1);
    expect(placeDisplays([], 500).placed).toEqual([]);
  });
});

describe("sampleWindows", () => {
  const area = { x: 0, y: 0, width: 300, height: 200 };
  it("draws three tiles on a monitor and two on a laptop", () => {
    expect(sampleWindows(area, "tiles", 4, false)).toHaveLength(3);
    expect(sampleWindows(area, "tiles", 4, true)).toHaveLength(2);
  });
  it("draws a given number of windows, one filling the area and the rest stacked beside the first, up to six", () => {
    expect(sampleWindows(area, "tiles", 4, false, 0)).toEqual([]);
    expect(sampleWindows(area, "tiles", 4, false, 1)).toEqual([{ x: 4, y: 4, width: 292, height: 192 }]);
    const four = sampleWindows(area, "tiles", 4, false, 4);
    expect(four).toHaveLength(4);
    expect(four[3].y + four[3].height).toBeCloseTo(196);
    expect(sampleWindows(area, "tiles", 4, false, 9)).toHaveLength(6);
  });

  it("stacks portrait windows and offsets accordion windows", () => {
    const portrait = sampleWindows({ x: 0, y: 0, width: 100, height: 200 }, "tiles", 4, true);
    expect(portrait[1].y).toBeGreaterThan(portrait[0].y);
    const accordion = sampleWindows(area, "accordion", 4, false);
    expect(accordion[1].x).toBeGreaterThan(accordion[0].x);
    expect(accordion[1].height).toBe(accordion[0].height);
  });
});
