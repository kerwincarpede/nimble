import { describe, expect, it } from "vitest";
import { mainAndStackFor, mainAndStackFrames, mainAndStackSettings, resolveSide, setDisplayMainAndStack } from "./mainAndStack";

const laptop = { id: "B-1", name: "Built-in" };
const wide = { id: "W-1", name: "Wide" };
const area = { x: 0, y: 0, width: 1000, height: 500 };

describe("Main and stack settings", () => {
  it("starts with Auto, 60%, a Tiles stack and new windows on the stack", () => {
    expect(mainAndStackSettings(null)).toEqual({ side: "auto", size: 60, stack: "tiles", newWindow: "stack" });
    expect(mainAndStackSettings({ mainAndStack: { size: 95 } }).size).toBe(80);
  });

  it("picks the centre on wide displays, the left on landscape and the top on portrait", () => {
    expect(resolveSide("auto", 3440, 1440)).toBe("centre");
    expect(resolveSide("auto", 1600, 1000)).toBe("left");
    expect(resolveSide("auto", 1000, 1600)).toBe("top");
    expect(resolveSide("bottom", 3440, 1440)).toBe("bottom");
  });

  it("lets a display set its own side and size, and drops an entry left empty", () => {
    const own = setDisplayMainAndStack({ mainAndStack: { size: 70 } }, wide, [laptop, wide], "side", "right");
    expect(own.displays).toEqual([{ name: "Wide", mainAndStack: { side: "right" } }]);
    const sized = setDisplayMainAndStack(own, wide, [laptop, wide], "size", 10);
    expect(mainAndStackFor(sized, wide, [laptop, wide])).toMatchObject({ side: "right", size: 20 });
    expect(mainAndStackFor(sized, laptop, [laptop, wide])).toMatchObject({ side: "auto", size: 70 });
    const cleared = setDisplayMainAndStack(setDisplayMainAndStack(sized, wide, [laptop, wide], "side", null), wide, [laptop, wide], "size", null);
    expect(cleared).toEqual({ mainAndStack: { size: 70 } });
  });

  it("draws the main window on its side with the stack beside it", () => {
    const [main, ...stack] = mainAndStackFrames(area, { side: "right", size: 60, stack: "tiles" }, 3);
    expect(main).toEqual({ x: 400, y: 0, width: 600, height: 500 });
    expect(stack).toEqual([{ x: 0, y: 0, width: 400, height: 250 }, { x: 0, y: 250, width: 400, height: 250 }]);
    const [top] = mainAndStackFrames(area, { side: "bottom", size: 50, stack: "tiles" }, 2);
    expect(top).toEqual({ x: 0, y: 250, width: 1000, height: 250 });
  });

  it("fills both stacks in turn in the centre and overlaps an Accordion stack", () => {
    const frames = mainAndStackFrames(area, { side: "centre", size: 60, stack: "tiles" }, 4);
    expect(frames[0]).toEqual({ x: 200, y: 0, width: 600, height: 500 });
    expect(frames.slice(1).map((frame) => frame.x)).toEqual([0, 800, 0]);
    const accordion = mainAndStackFrames(area, { side: "left", size: 60, stack: "accordion" }, 3).slice(1);
    expect(accordion[0].y).toBeLessThan(accordion[1].y);
    expect(accordion[0].y + accordion[0].height).toBeGreaterThan(accordion[1].y);
    expect(mainAndStackFrames(area, { side: "auto", size: 60, stack: "tiles" }, 1)).toEqual([area]);
  });
});
