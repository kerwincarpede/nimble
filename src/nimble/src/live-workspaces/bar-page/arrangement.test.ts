import { describe, expect, it } from "vitest";
import type { BarDisplayStatus, BarSide, CapsuleId, CapsuleZone, WhatShows } from "../../bar/api";
import { columnsOf, moved, neighbour, ordinal, widgetsOf, zoneLabel } from "./arrangement";

const ALL: CapsuleId[] = ["frontApp", "workspaces", "cpu", "memory", "ai", "battery", "volume", "clock"];
const ZONES: CapsuleZone[] = ["start", "centre", "end"];
const row = (id: CapsuleId, zone: CapsuleZone, zones: CapsuleZone[] = ZONES): WhatShows => ({ id, zone, zones, enabled: true });
const ids = (list: WhatShows[]) => list.map(({ id, zone }) => `${id}:${zone}`);
const display = (whatShows: WhatShows[], zones: CapsuleZone[] | undefined = ZONES, side: BarSide = "top", aroundNotch: CapsuleId[] = []): BarDisplayStatus => ({
  id: "1", name: "Studio", notched: false, main: true, builtIn: false, size: [1920, 1080], kind: "external", using: { position: side, side },
  whatShows, whatShowsDiffers: false, zones, bars: [], previews: {}, notch: "automatic", atNotch: aroundNotch.length > 0, aroundNotch,
});

describe("a display's places", () => {
  it("names each place by where the bar sits", () => {
    expect(ZONES.map((zone) => zoneLabel(zone, "top"))).toEqual(["Left", "Centre", "Right"]);
    expect(ZONES.map((zone) => zoneLabel(zone, "left"))).toEqual(["Top", "Middle", "Bottom"]);
  });

  it("lists the display's places in bar order with the widgets given", () => {
    const list = [row("frontApp", "start"), row("ai", "start"), row("clock", "end")];
    const columns = columnsOf(display(list, ["start", "end"], "right"), list, ["frontApp", "clock"]);
    expect(columns.map(({ label, rows }) => [label, ids(rows)])).toEqual([["Top", ["frontApp:start"]], ["Bottom", ["clock:end"]]]);
  });

  it("works out the places of a status without any", () => {
    const list: WhatShows[] = [{ id: "frontApp", zone: "start", enabled: true }, { id: "clock", zone: "end", enabled: true }];
    const columns = columnsOf({ ...display(list), zones: undefined }, list, ALL);
    expect(columns.map(({ zone }) => zone)).toEqual(["start", "end"]);
    expect(neighbour(columns, list[0], 1)).toBeNull();
  });
});

describe("moving a widget", () => {
  const list = [row("frontApp", "start"), row("workspaces", "centre"), row("cpu", "end"), row("clock", "end", ["start", "end"])];

  it("puts it before the widget at that place's index, or last, and keeps the list place by place", () => {
    expect(ids(moved(list, "clock", "start", 0, ALL, ZONES))).toEqual(["clock:start", "frontApp:start", "workspaces:centre", "cpu:end"]);
    expect(ids(moved(list, "clock", "start", 9, ALL, ZONES))).toEqual(["frontApp:start", "clock:start", "workspaces:centre", "cpu:end"]);
    expect(ids(moved(list, "clock", "end", 0, ALL, ZONES))).toEqual(["frontApp:start", "workspaces:centre", "clock:end", "cpu:end"]);
    expect(moved(list, "battery", "start", 0, ALL, ZONES)).toBe(list);
  });

  it("finds the next place that takes it, skipping one that doesn't", () => {
    const columns = columnsOf(display(list), list, ALL);
    expect(neighbour(columns, list[3], -1)?.zone).toBe("start");
    expect(neighbour(columns, list[0], -1)).toBeNull();
    expect(neighbour(columns, list[0], 1)?.zone).toBe("centre");
  });

  it("saves a new place only for a widget that changes place", () => {
    const kept: WhatShows[] = [list[0], list[1], { ...list[2], saved: "centre" }, list[3]];
    expect(widgetsOf(moved(kept, "cpu", "end", 1, ALL, ZONES))).toEqual([
      { id: "frontApp", enabled: true }, { id: "workspaces", enabled: true }, { id: "clock", enabled: true }, { id: "cpu", enabled: true, zone: "centre" },
    ]);
    expect(widgetsOf(moved(kept, "clock", "start", 0, ALL, ZONES))).toEqual([
      { id: "clock", enabled: true, zone: "start" }, { id: "frontApp", enabled: true }, { id: "workspaces", enabled: true }, { id: "cpu", enabled: true, zone: "centre" },
    ]);
  });

  it("counts in words", () => {
    expect([0, 2, 7].map(ordinal)).toEqual(["first", "third", "eighth"]);
    expect(ordinal(12)).toBe("number 13");
  });
});
