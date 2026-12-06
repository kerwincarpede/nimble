import { describe, expect, it } from "vitest";
import { accordionPreview } from "./accordionPreview";

const landscape = { x: 10, y: 20, width: 1000, height: 500 };

describe("Accordion preview", () => {
  it("draws the front window last and exposes the neighbouring edges", () => {
    expect(accordionPreview(landscape, 30, "2")).toEqual([
      { window: "1", frame: { ...landscape, width: 970 } },
      { window: "3", frame: { ...landscape, x: 40, width: 970 } },
      { window: "2", frame: { ...landscape, x: 40, width: 940 } },
    ]);
    expect(accordionPreview(landscape, 30, "1")[0].frame.x).toBe(70);
    expect(accordionPreview(landscape, 30, "3")[1].frame.x).toBe(10);
  });

  it("uses the vertical axis on a portrait display and caps the offset at a quarter", () => {
    const portrait = { ...landscape, width: 500, height: 1000 };
    expect(accordionPreview(portrait, 500, "3")).toEqual([
      { window: "1", frame: { ...portrait, height: 750 } },
      { window: "2", frame: { ...portrait, height: 500 } },
      { window: "3", frame: { ...portrait, y: 270, height: 750 } },
    ]);
  });

  it.each([0, -30])("fully overlaps the windows at offset %i", (offset) => {
    expect(accordionPreview(landscape, offset, "3").map(({ frame }) => frame)).toEqual([landscape, landscape, landscape]);
  });
});
