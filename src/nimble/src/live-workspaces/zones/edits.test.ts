import { describe, expect, it } from "vitest";
import { setLocale } from "../../test/locale";
import { dividers, dividerLabel, mergeZones, moveDivider, neighbours, reorderZones, setZoneSize, sliceAt, sliceAxis, snapDivider, splitZone, stepDivider, zoneAt, zonesWithin, zoneToward } from "./edits";
import { transpose, zoneFrame, zoneGeometry } from "./geometry";
import { HALVES, MIN_ZONE } from "./presets";
import { fromWindows, windowEdges } from "./referenceWindows";

const area = { x: -1600, y: 40, width: 1600, height: 900 };
const display = { id: "a", name: "Desk", workArea: area, availableArea: { ...area, y: 74, height: 866 } };
const geometry = zoneGeometry(display, { top: 12, bottom: 20, left: 15, right: 5, horizontal: 9, vertical: 4 });
const [left, right] = HALVES.zones;

describe("zone edits", () => {
  it("labels a divider with the system's decimal mark", () => {
    expect(dividerLabel(4100)).toBe("41%");
    expect(dividerLabel(4120)).toBe("41.2%");
    setLocale("de-DE");
    expect(dividerLabel(4120)).toBe("41,2%");
  });

  it("moves a straight line through a corner and stops at the minimum width", () => {
    const upper = splitZone(HALVES.zones, right, "y", 0.5, "new");
    const full = splitZone(upper, left, "y", 0.5, "left-below");
    expect(dividers(full)).toHaveLength(2);
    const vertical = dividers(full).find((line) => line.axis === "x")!;
    expect(vertical).toMatchObject({ from: 0, to: 10_000, min: 800, max: 9200 });
    expect(moveDivider(full, vertical, 9900).map(({ width }) => width)).toEqual([9200, 9200, MIN_ZONE, MIN_ZONE]);
    expect(snapDivider(vertical, 6650, 1200, [], false).at).toBe(6667);
    expect(snapDivider(vertical, 6650, 1200, [], true).at).toBe(6650);
    expect(dividerLabel(6667)).toBe("2/3");
    expect(stepDivider(vertical, 1000, 1, false, false)).toBe(5010);
    expect(stepDivider(vertical, 1000, -1, true, false)).toBe(4900);
    expect(stepDivider(vertical, 1000, 1, false, true)).toBe(6667);
  });

  it("splits, merges rectangles, fills in a changed order and keeps the right IDs", () => {
    const split = splitZone(HALVES.zones, right, "y", 0.36, "right-below");
    expect(split.map(({ id }) => id)).toEqual([left.id, right.id, "right-below"]);
    expect(splitZone(split, left, "x", 0.1, "unused")).toBe(split);
    expect(neighbours(split, left.id)).toEqual([]);
    expect(zoneToward(split, right.id, "ArrowDown")?.id).toBe("right-below");
    expect(zoneToward(split, right.id, "ArrowLeft")?.id).toBe(left.id);
    expect(zoneToward(split, left.id, "ArrowLeft")).toBeUndefined();
    expect(mergeZones(split, [left.id, right.id])).toBe(split);
    expect(mergeZones(split, [right.id, "right-below"])).toEqual(HALVES.zones);
    expect(mergeZones(split, [right.id, "right-below"], "right-below").map(({ id }) => id)).toEqual([left.id, "right-below"]);
    expect(reorderZones(split, left.id, -1)).toBe(split);
    expect(reorderZones(split, left.id, 1).map(({ id }) => id)).toEqual([right.id, left.id, "right-below"]);
  });

  it("uses actual point sizes, bar reservation and gaps for either edge", () => {
    const a = zoneFrame(left, geometry);
    const b = zoneFrame(right, geometry);
    expect(a.y).toBe(86);
    expect(b.x - a.x - a.width).toBe(9);
    expect(a.x).toBe(-1585);
    const resized = setZoneSize(HALVES.zones, left, "x", 932, geometry);
    expect(resized.constrained).toBe(false);
    expect(zoneFrame(resized.zones[0], geometry).width).toBe(932);
    const fromNear = setZoneSize(HALVES.zones, right, "x", 600, geometry);
    expect(zoneFrame(fromNear.zones[1], geometry).width).toBe(600);
    expect(setZoneSize(HALVES.zones, left, "y", 12, geometry).constrained).toBe(true);
    expect(setZoneSize(HALVES.zones, left, "x", 12, geometry).constrained).toBe(true);
    expect(transpose(transpose(right))).toEqual(right);
  });

  it("snaps to visible window edges and builds columns and rows from their frames", () => {
    const windows = [
      { app: "Zed", frame: { x: -1600, y: 40, width: 950, height: 900 } },
      { app: "Mail", frame: { x: -640, y: 40, width: 640, height: 450 } },
      { app: "Notes", frame: { x: -640, y: 500, width: 640, height: 440 } },
    ];
    const edges = windowEdges(windows, area);
    const line = dividers(HALVES.zones)[0];
    expect(snapDivider(line, 5950, 1600, edges, false).label).toMatch(/Zed’s right edge|Mail’s left edge/);
    expect(snapDivider(line, 5950, 1600, edges, true)).toEqual({ at: 5950 });
    let i = 0;
    const inferred = fromWindows(windows, area, () => String(++i));
    expect(inferred).toHaveLength(3);
    expect(inferred[0]).toMatchObject({ x: 0, y: 0, height: 10_000, width: 5979 });
    expect(inferred.map(({ id }) => id)).toEqual(["1", "2", "3"]);
    expect(fromWindows([], area, () => "unused")).toEqual([]);
  });

  it("slices where the pointer is, snapping to the middle and to lines that are already there", () => {
    const stacked = splitZone(HALVES.zones, right, "y", 0.5, "below");
    expect(zoneAt(stacked, { x: 2000, y: 9000 })?.id).toBe(left.id);
    expect(sliceAxis(left, geometry, false)).toBe("y");
    expect(sliceAxis(left, geometry, true)).toBe("x");
    expect(sliceAt(stacked, left, "y", 4900, false)).toMatchObject({ at: 5000, fraction: 0.5 });
    expect(sliceAt(stacked, left, "y", 4900, true)).toMatchObject({ at: 4900 });
    expect(sliceAt(stacked, left, "y", 300, false)?.at).toBe(MIN_ZONE);
    expect(sliceAt(stacked, left, "x", 2000, false)).toMatchObject({ at: 2000, fraction: 0.4 });
    expect(sliceAt(stacked, left, "x", null, false)?.at).toBe(2500);
    expect(sliceAt(stacked, { ...left, width: 1000 }, "x", 500, false)).toBeNull();
  });

  it("selects every zone a dragged box touches", () => {
    const stacked = splitZone(HALVES.zones, right, "y", 0.5, "below");
    expect(zonesWithin(stacked, { x: 6000, y: 1000 }, { x: 7000, y: 9000 })).toEqual([right.id, "below"]);
    expect(zonesWithin(stacked, { x: 4000, y: 6000 }, { x: 6000, y: 7000 })).toEqual([left.id, "below"]);
    expect(zonesWithin(stacked, { x: 1000, y: 1000 }, { x: 1000, y: 1000 })).toEqual([left.id]);
  });
});
