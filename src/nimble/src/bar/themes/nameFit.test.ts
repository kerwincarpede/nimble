import { describe, expect, it } from "vitest";
import { nameRoom, type NameSide } from "./nameFit";

const BARE = 34;

function side(room: number, names: number[], { current = -1, front = 0, date = 80, values = 120, hot = 0 }: { current?: number; front?: number; date?: number; values?: number; hot?: number } = {}): NameSide {
  return { room, front, date, values, hot, slots: names.map((name, index) => ({ bare: BARE, name, current: index === current })) };
}

const one = (only: NameSide) => {
  const { sides: [fit], ...rest } = nameRoom([only]);
  return { ...fit, ...rest };
};

describe("room for Workspace names beside a camera", () => {
  it("names every Workspace when both halves have room", () => {
    expect(nameRoom([side(300, [40, 50, 40], { current: 1 }), side(300, [40, 40])])).toEqual({
      sides: [{ names: true, dropped: [] }, { names: true, dropped: [] }], lead: BARE + 50, front: Infinity,
    });
  });

  it("closes up, and then gives up the date, before a name", () => {
    expect(one(side(140, [40, 40]))).toMatchObject({ names: true, dropped: ["tight"] });
    expect(one(side(100, [40, 40]))).toMatchObject({ names: true, dropped: ["tight", "date"] });
  });

  it("lets one half keep its names, its date and its percentages when the other runs short", () => {
    const { sides } = nameRoom([side(400, [40, 50, 40], { current: 1, date: 0, values: 0 }), side(100, [50, 50, 50], { date: 40 })]);
    expect(sides).toEqual([{ names: true, dropped: [] }, { names: false, dropped: ["tight", "date"] }]);
  });

  it("keeps room for a current name no longer than that half's own", () => {
    const beside = (names: number[]) => nameRoom([side(400, [150], { current: 0 }), side(160, names, { date: 0, values: 0 })]).sides[1];
    expect(beside([40, 40, 40])).toEqual({ names: false, dropped: [] });
    expect(beside([40, 40, 150])).toEqual({ names: false, dropped: ["tight"] });
  });

  it("closes up, then gives up the date, then the everyday values, then a high reading's", () => {
    const crowded = (room: number) => one(side(room, [50, 50, 50, 50, 50], { date: 60, values: 100, hot: 40 })).dropped;
    expect([230, 219, 179, 119, 19].map(crowded)).toEqual([[], ["tight"], ["tight", "date"], ["tight", "date", "values"], ["tight", "date", "values", "hot"]]);
  });

  it("makes the same choice whichever Workspace is current, so a switch moves nothing else", () => {
    for (const room of [120, 200, 260, 330, 420]) {
      const choices = [0, 1, 2, 3].map((current) => {
        const { names, dropped } = one(side(room, [30, 150, 60, 45], { current, front: 90 }));
        return `${names} ${dropped}`;
      });
      expect(new Set(choices).size).toBe(1);
    }
  });

  it("never brings back what it gave up as the room shrinks", () => {
    let before: string[] = [];
    for (let room = 500; room > 0; room -= 1) {
      const { names, dropped } = one(side(room, [50, 50, 50, 50], { date: 60, values: 100, hot: 40 }));
      if (names) continue;
      expect(dropped).toEqual(expect.arrayContaining(before));
      before = dropped;
    }
  });

  it("shortens the current name rather than pushing the others out", () => {
    const lead = (room: number) => one(side(room, [40, 150, 58], { current: 1, date: 0 }));
    expect(lead(360)).toMatchObject({ names: true, lead: BARE + 150 });
    expect(lead(300)).toMatchObject({ names: true, lead: 300 - 2 * BARE - 40 - 58 });
  });

  it("shortens a long front app's name before a Workspace loses its own", () => {
    const { names, front } = one(side(340, [40, 50, 40], { current: 1, front: 190 }));
    expect(names).toBe(true);
    expect(front).toBe(108);
  });
});
