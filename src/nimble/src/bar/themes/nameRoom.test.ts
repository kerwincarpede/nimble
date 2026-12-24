import { describe, expect, it } from "vitest";
import { nameRoom, type NameSide } from "./nameRoom";

const BARE = 34;

function side(room: number, names: number[], { current = -1, front = 0, date = 80, values = 120 }: { current?: number; front?: number; date?: number; values?: number } = {}): NameSide {
  return { room, front, date, values, slots: names.map((name, index) => ({ bare: BARE, name, current: index === current })) };
}

describe("room for Workspace names beside a camera", () => {
  it("names every Workspace when both halves have room", () => {
    expect(nameRoom([side(300, [40, 50, 40], { current: 1 }), side(300, [40, 40])])).toMatchObject({ names: true, dropped: "none", lead: BARE + 50 });
  });

  it("gives up the date before a name", () => {
    expect(nameRoom([side(300, [40, 50, 40], { current: 1 }), side(100, [40, 40])])).toMatchObject({ names: true, dropped: "date" });
  });

  it("names only the current Workspace when one half cannot hold its names", () => {
    expect(nameRoom([side(400, [40, 50, 40], { current: 1 }), side(160, [50, 50, 50], { date: 0 })])).toMatchObject({ names: false, dropped: "none" });
  });

  it("gives up the date, then the readings' values, then space around the numbers", () => {
    const crowded = (room: number) => nameRoom([side(room, [50, 50, 50, 50, 50], { date: 60, values: 100 })]).dropped;
    expect([230, 170, 70, 40].map(crowded)).toEqual(["none", "date", "values", "tight"]);
  });

  it("makes the same choice whichever Workspace is current, so a switch moves nothing else", () => {
    for (const room of [120, 200, 260, 330, 420]) {
      const choices = [0, 1, 2, 3].map((current) => {
        const { names, dropped } = nameRoom([side(room, [30, 150, 60, 45], { current, front: 90 })]);
        return `${names} ${dropped}`;
      });
      expect(new Set(choices).size).toBe(1);
    }
  });

  it("shortens the current name rather than pushing the others out", () => {
    const lead = (room: number) => nameRoom([side(room, [40, 150, 58], { current: 1, date: 0 })]);
    expect(lead(360)).toMatchObject({ names: true, lead: BARE + 150 });
    expect(lead(300)).toMatchObject({ names: true, lead: 300 - 2 * BARE - 40 - 58 });
  });

  it("shortens a long front app's name before a Workspace loses its own", () => {
    const { names, front } = nameRoom([side(340, [40, 50, 40], { current: 1, front: 190 })]);
    expect(names).toBe(true);
    expect(front).toBe(108);
  });
});
