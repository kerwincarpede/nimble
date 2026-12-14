import { describe, expect, it } from "vitest";
import { barsFor, barStatus, HISENSE, MACBOOK, ownerSetup } from "../../test/mockBarSettings";
import { barShapes, SHAPE_VIEW } from "./shapeGeometry";

const [W, H] = SHAPE_VIEW;
const kinds = (parts: ReturnType<typeof barShapes>, kind: string) => parts.filter((part) => part.kind === kind);

describe("a preset tile's drawing", () => {
  it("draws a rail as one column down the side it resolves to, with the window beside it", () => {
    const left = barShapes(HISENSE.size, barsFor(ownerSetup(), HISENSE, "rail", "left"));
    const [panel] = kinds(left, "panel");
    expect(panel).toMatchObject({ x: 0, y: 0, height: H });
    expect(panel.width).toBeLessThan(12);
    expect(kinds(left, "window")[0].x).toBeGreaterThan(panel.width);
    const right = kinds(barShapes(HISENSE.size, barsFor(ownerSetup(), HISENSE, "rail", "right")), "panel")[0];
    expect(right.x + right.width).toBe(W);
  });

  it("draws the camera on a notched display, and Nimble's black sleeve round it with the current Workspace marked", () => {
    const strip = barShapes(MACBOOK.size, barsFor(ownerSetup(), MACBOOK, "strip", "top"));
    expect(kinds(strip, "notch")).toHaveLength(1);
    expect(kinds(barShapes(HISENSE.size, barsFor(ownerSetup(), HISENSE, "strip", "top")), "notch")).toHaveLength(0);
    const nimble = barShapes(MACBOOK.size, barsFor(ownerSetup(), MACBOOK, "nimble", "top"));
    const [sleeve] = kinds(nimble, "notch");
    expect(sleeve.width).toBeGreaterThan(185 / 1512 * W);
    expect(kinds(nimble, "on")).toHaveLength(1);
    expect(kinds(nimble, "panel")).toHaveLength(0);
  });

  it("follows the position: the same preset at the bottom moves its band and window", () => {
    const top = barShapes(HISENSE.size, barsFor(ownerSetup(), HISENSE, "strip", "top"));
    const bottom = barShapes(HISENSE.size, barsFor(ownerSetup(), HISENSE, "strip", "bottom"));
    expect(kinds(top, "panel")[0]).toMatchObject({ x: 0, y: 0, width: W });
    expect(kinds(bottom, "panel")[0].y + kinds(bottom, "panel")[0].height).toBe(H);
    expect(kinds(bottom, "window")[0].y).toBeLessThan(kinds(top, "window")[0].y);
  });

  it("tells the shapes apart: one inset card, separate islands, a small pill", () => {
    const status = barStatus(ownerSetup());
    const hisense = status.displays[1];
    const card = kinds(barShapes(HISENSE.size, hisense.previews.card), "panel");
    expect(card).toHaveLength(1);
    expect(card[0].x).toBeGreaterThan(0);
    expect(kinds(barShapes(HISENSE.size, hisense.previews.islands), "panel")).toHaveLength(3);
    const pill = kinds(barShapes(HISENSE.size, hisense.previews.pill), "panel");
    expect(pill).toHaveLength(1);
    expect(pill[0].width).toBeLessThan(W / 3);
    expect(Math.abs(pill[0].x + pill[0].width / 2 - W / 2)).toBeLessThan(1);
    expect(barShapes(HISENSE.size, [])).toEqual([]);
  });
});
