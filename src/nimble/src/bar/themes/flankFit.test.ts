import { describe, expect, it } from "vitest";
import { BEFORE_WORKSPACES, flankRoom, GIVES, type FlankSide } from "./flankFit";

const SAVED: Partial<Record<typeof GIVES[number], number>> = { date: 50, space: 20, figures: 100, hot: 30, low: 30, teams: 30, github: 30, volume: 30 };
const side = (room: number, { content = 400, slot = 30 } = {}): FlankSide => ({
  room,
  needs: (count) => content - GIVES.slice(0, count).reduce((sum, name) => sum + (SAVED[name] ?? 0), 0),
  workspaces: (most) => most * slot,
});
const gone = (room: number) => {
  const { most, given } = flankRoom([side(room)], 5);
  return { most, gone: GIVES.slice(0, given[0]).filter((name) => SAVED[name]) };
};

describe("room beside a camera", () => {
  it("keeps everything while it fits", () => {
    expect(gone(550)).toEqual({ most: 5, gone: [] });
  });

  it("closes up the spacing, then gives up the date, then the everyday percentages, and only then a Workspace", () => {
    expect(gone(549)).toEqual({ most: 5, gone: ["space"] });
    expect(gone(529)).toEqual({ most: 5, gone: ["space", "date"] });
    expect(gone(479)).toEqual({ most: 5, gone: ["space", "date", "figures"] });
    expect(gone(379)).toEqual({ most: 4, gone: ["space", "date", "figures"] });
  });

  it("keeps the current Workspace and the count of the rest before it gives up a high reading, a low battery or a widget", () => {
    expect(gone(290)).toEqual({ most: 2, gone: ["space", "date", "figures"] });
    expect(gone(289)).toEqual({ most: 2, gone: ["space", "date", "figures", "hot"] });
    expect(gone(200)).toEqual({ most: 2, gone: ["space", "date", "figures", "hot", "low", "teams"] });
  });

  it("lets a side with room keep what the other side gives up", () => {
    expect(flankRoom([side(900), side(499)], 5).given).toEqual([0, GIVES.indexOf("date") + 1]);
  });

  it("keeps the Workspaces whole when folding them can't help the side that is short", () => {
    const { most, given } = flankRoom([side(900), { ...side(150), workspaces: () => 0 }], 5);
    expect(most).toBe(5);
    expect(GIVES.slice(0, given[1])).toContain("teams");
  });

  it("chooses the same way at every width, however many Workspaces are drawn, and never brings one back as it narrows", () => {
    let before = 5;
    for (let room = 600; room > 100; room -= 1) {
      const { most, given } = flankRoom([side(room)], 5);
      expect(most).toBeLessThanOrEqual(before);
      if (given[0] > BEFORE_WORKSPACES) expect(most).toBe(2);
      before = most;
    }
  });
});
