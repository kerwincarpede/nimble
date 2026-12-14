import { describe, expect, it } from "vitest";
import type { CapsuleId, CapsuleZone } from "../../bar/api";
import { barStatus, ownerSetup, threeDisplaySetup } from "../../test/mockBarSettings";
import { columnsOf, moved, neighbour, ordinal, zoneLabel, type Placed } from "./arrangement";

const ALL: CapsuleId[] = ["frontApp", "workspaces", "cpu", "memory", "ai", "battery", "volume", "clock"];
const ZONES: CapsuleZone[] = ["start", "centre", "end"];
const row = (id: CapsuleId, zone: CapsuleZone, zones: CapsuleZone[] = ZONES): Placed => ({ id, zone, zones, enabled: true });
const ids = (list: Placed[]) => list.map(({ id, zone }) => `${id}:${zone}`);

describe("a display's places", () => {
  it("names each place by the preset and where the bar sits", () => {
    expect(zoneLabel("centre", { preset: "nimble", side: "top", notched: true })).toBe("At the notch");
    expect(zoneLabel("centre", { preset: "islands", side: "top", notched: false })).toBe("Centre");
    expect(ZONES.map((zone) => zoneLabel(zone, { preset: "rail", side: "left", notched: false }))).toEqual(["Top", "Middle", "Bottom"]);
    expect(zoneLabel("centre", { preset: "nimble", side: "right", notched: true })).toBe("Tab at the top");
  });

  it("lists the places in bar order with the capsules this system draws, Nimble's tab first down a side", () => {
    const [studio, macbook] = barStatus(threeDisplaySetup()).displays;
    expect(columnsOf(macbook, macbook.whatShows, ALL).map(({ label, rows }) => [label, rows.length])).toEqual([["Left", 2], ["At the notch", 1], ["Right", 5]]);
    expect(columnsOf(macbook, macbook.whatShows, ALL.filter((id) => id !== "ai"))[0].rows.map(({ id }) => id)).toEqual(["frontApp"]);
    const side = { ...studio, using: { ...studio.using, preset: "nimble" } };
    expect(columnsOf(side, side.whatShows, ALL).map(({ label, axis }) => [label, axis])).toEqual([["Tab at the top", "tab"], ["Top", "down"], ["Bottom", "down"]]);
  });

  it("keeps the places a status without zones reports", () => {
    const macbook = barStatus(ownerSetup()).displays[0];
    const old = { ...macbook, zones: undefined, whatShows: macbook.whatShows.map(({ id, enabled, zone }) => ({ id, enabled, zone })) };
    expect(columnsOf(old, old.whatShows, ALL).map(({ zone }) => zone)).toEqual(ZONES);
    expect(neighbour(columnsOf(old, old.whatShows, ALL), old.whatShows[0], 1)).toBeNull();
  });
});

describe("moving a capsule", () => {
  const list = [row("frontApp", "start"), row("workspaces", "centre", ["start", "centre", "end"]), row("cpu", "end"), row("clock", "end", ["start", "end"])];

  it("puts it before the capsule at that place's index, or last, and keeps the list place by place", () => {
    expect(ids(moved(list, "clock", "start", 0, ALL, ZONES))).toEqual(["clock:start", "frontApp:start", "workspaces:centre", "cpu:end"]);
    expect(ids(moved(list, "clock", "start", 9, ALL, ZONES))).toEqual(["frontApp:start", "clock:start", "workspaces:centre", "cpu:end"]);
    expect(ids(moved(list, "clock", "end", 0, ALL, ZONES))).toEqual(["frontApp:start", "workspaces:centre", "clock:end", "cpu:end"]);
    expect(moved(list, "battery", "start", 0, ALL, ZONES)).toBe(list);
  });

  it("finds the next place that takes it, skipping one that doesn't", () => {
    const columns = columnsOf({ ...barStatus(ownerSetup()).displays[1], zones: ZONES, whatShows: list }, list, ALL);
    expect(neighbour(columns, list[3], -1)?.zone).toBe("start");
    expect(neighbour(columns, list[0], -1)).toBeNull();
    expect(neighbour(columns, list[0], 1)?.zone).toBe("centre");
  });

  it("counts in words", () => {
    expect([0, 2, 7].map(ordinal)).toEqual(["first", "third", "eighth"]);
    expect(ordinal(12)).toBe("number 13");
  });
});
