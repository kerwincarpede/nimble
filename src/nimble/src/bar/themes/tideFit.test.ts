import { describe, expect, it } from "vitest";
import { noticeRoom, tideRoom, TIGHTER, type TideSide } from "./tideFit";

const side = (room: number, over: Partial<TideSide> = {}): TideSide => ({
  room, width: 400, date: 50, figures: 120, alerts: 40, battery: 30, dividers: 2, slots: 0, message: 0, ...over,
});

describe("room on Tide's cards", () => {
  it("keeps everything while it fits", () => {
    expect(tideRoom([side(400), side(500)])).toEqual([]);
  });

  it("closes its gaps up, then lets the date go and then every ordinary figure at once", () => {
    expect(tideRoom([side(399)])).toEqual(["space"]);
    expect(tideRoom([side(400 - 2 * TIGHTER - 1)])).toEqual(["space", "date"]);
    expect(tideRoom([side(341)])).toEqual(["space", "date", "figures"]);
    expect(tideRoom([side(230 - 2 * TIGHTER)])).toEqual(["space", "date", "figures"]);
  });

  it("keeps a critical figure, and then a low battery's, until nothing else is left to give", () => {
    expect(tideRoom([side(230 - 2 * TIGHTER)])).not.toContain("alerts");
    expect(tideRoom([side(230 - 2 * TIGHTER - 1)])).toContain("alerts");
    expect(tideRoom([side(230 - 2 * TIGHTER - 40)])).not.toContain("battery");
    expect(tideRoom([side(0)])).toContain("battery");
  });

  it("shortens a failure's message once the figures have gone, and keeps its sign to the end", () => {
    const failed = side(460, { message: 200, date: 0, figures: 0 });
    expect(tideRoom([{ ...failed, room: 600 }])).toEqual([]);
    expect(tideRoom([{ ...failed, room: 468 }])).toEqual(["space", "date", "figures", "message"]);
    expect(tideRoom([{ ...failed, room: 420 }])).toContain("text");
  });

  it("closes a rail's slots up before a critical figure goes", () => {
    const gone = tideRoom([side(180, { slots: 12 })]);
    expect(gone).toContain("close");
    expect(gone).not.toContain("alerts");
  });

  it("treats both cards alike, so that the fuller one decides", () => {
    expect(tideRoom([side(900), side(300)])).toEqual(["space", "date", "figures"]);
  });

  it("gives a notice the room it asks for, or what is left beside the readings", () => {
    expect(noticeRoom(side(600), [], 80, 200)).toBe(200);
    expect(noticeRoom(side(450), [], 80, 200)).toBe(130);
    expect(noticeRoom(side(450), ["date"], 80, 200)).toBe(180);
    expect(noticeRoom(side(200), [], 80, 200)).toBe(0);
  });
});
