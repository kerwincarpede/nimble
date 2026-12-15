import { describe, expect, it } from "vitest";
import { silhouette } from "./silhouette";

const inside = (rects: ReturnType<typeof silhouette>) => rects.every(({ x, y, width, height }) =>
  x >= 0 && y >= 0 && width > 0 && height > 0 && x + width <= 1 + 1e-9 && y + height <= 1 + 1e-9);

describe("a Workspace's layout silhouette", () => {
  it("fills the screen with one window, whatever the layout", () => {
    for (const layout of ["tiles", "accordion", "scrolling", "zones"] as const) {
      expect(silhouette(layout, 1)).toHaveLength(1);
      expect(inside(silhouette(layout, 1))).toBe(true);
    }
  });

  it("draws Tiles as a main window with the rest stacked beside it", () => {
    const [main, ...stack] = silhouette("tiles", 4);
    expect(main.height).toBeCloseTo(1);
    expect(stack).toHaveLength(3);
    expect(stack.every((rect) => rect.x > main.x + main.width && rect.width === stack[0].width)).toBe(true);
    expect(stack[1].y).toBeGreaterThan(stack[0].y + stack[0].height);
  });

  it("draws Accordion as one open window and the others as slivers, and Scrolling as columns running off the edge", () => {
    const [open, ...slivers] = silhouette("accordion", 6);
    expect(slivers).toHaveLength(5);
    expect(slivers.every((rect) => rect.width < open.width / 5 && rect.height === open.height)).toBe(true);
    const columns = silhouette("scrolling", 3);
    expect(columns[0].width).toBeGreaterThan(0.3);
    expect(columns.length).toBeLessThanOrEqual(3);
    expect(inside(columns)).toBe(true);
  });

  it("caps a crowded Workspace and draws an empty one as its layout's outline", () => {
    expect(silhouette("tiles", 12).length).toBeLessThanOrEqual(6);
    expect(silhouette("accordion", 20).length).toBeLessThanOrEqual(7);
    expect(silhouette("zones", 9)).toHaveLength(4);
    expect(silhouette("tiles", 0)).toHaveLength(3);
    expect(inside(silhouette("tiles", 12))).toBe(true);
  });
});
