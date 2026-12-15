import { describe, expect, it } from "vitest";
import { barsFor, HISENSE, MACBOOK, ownerSetup } from "../../test/mockBarSettings";
import { barShapes, SHAPE_VIEW } from "./shapeGeometry";

const [W, H] = SHAPE_VIEW;
const kinds = (parts: ReturnType<typeof barShapes>, kind: string) => parts.filter((part) => part.kind === kind);

describe("a theme tile's drawing", () => {
  it("draws a bar down the side it resolves to, with the window beside it", () => {
    const left = barShapes(HISENSE.size, barsFor(ownerSetup(), HISENSE, "monolith", "left"));
    const [panel] = kinds(left, "panel");
    expect(panel.x).toBeLessThan(W / 10);
    expect(panel.height).toBeGreaterThan(H * .8);
    expect(kinds(left, "window")[0].x).toBeGreaterThan(panel.x + panel.width);
    const right = kinds(barShapes(HISENSE.size, barsFor(ownerSetup(), HISENSE, "monolith", "right")), "panel")[0];
    expect(right.x + right.width).toBeGreaterThan(W * .9);
  });

  it("draws the camera only on a notched display", () => {
    expect(kinds(barShapes(MACBOOK.size, barsFor(ownerSetup(), MACBOOK, "ember", "top")), "notch")).toHaveLength(1);
    expect(kinds(barShapes(HISENSE.size, barsFor(ownerSetup(), HISENSE, "ember", "top")), "notch")).toHaveLength(0);
  });

  it("follows the position: the same theme at the bottom moves its band and window", () => {
    const top = barShapes(HISENSE.size, barsFor(ownerSetup(), HISENSE, "ember", "top"));
    const bottom = barShapes(HISENSE.size, barsFor(ownerSetup(), HISENSE, "ember", "bottom"));
    expect(kinds(top, "panel")[0]).toMatchObject({ x: 0, y: 0, width: W });
    expect(kinds(bottom, "panel")[0].y + kinds(bottom, "panel")[0].height).toBe(H);
    expect(kinds(bottom, "window")[0].y).toBeLessThan(kinds(top, "window")[0].y);
  });

  it("tells Monolith's floating bar from Ember's full-width band, and draws nothing without bars", () => {
    const monolith = kinds(barShapes(HISENSE.size, barsFor(ownerSetup(), HISENSE, "monolith", "top")), "panel")[0];
    expect(monolith.x).toBeGreaterThan(0);
    expect(monolith.y).toBeGreaterThan(0);
    expect(kinds(barShapes(HISENSE.size, barsFor(ownerSetup(), HISENSE, "ember", "top")), "panel")[0].x).toBe(0);
    expect(barShapes(HISENSE.size, [])).toEqual([]);
  });
});
