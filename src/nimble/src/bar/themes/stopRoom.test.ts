import { describe, expect, it } from "vitest";
import { placeMessage, stopRoom, type StopSide } from "./stopRoom";

const side = (room: number, extra: Partial<StopSide> = {}): StopSide => ({ room, bare: 200, date: 60, figures: 90, hot: 30, low: 30, squeezed: 10, pinched: 4, ...extra });
const gave = (room: number) => stopRoom([side(room)], 3).fits[0].gave;

describe("room beside Transit's stations", () => {
  it("shows everything while it fits", () => {
    expect(stopRoom([side(410)], 3)).toEqual({ fits: [{ gave: [], squeeze: 0 }], pinch: 0 });
  });

  it("gives up the date, then the ordinary figures, then the high ones, and a low battery's last", () => {
    expect([410, 400, 340, 220, 185].map(gave)).toEqual([[], ["date"], ["date", "figures"], ["date", "figures", "hot"], ["date", "figures", "hot", "low"]]);
  });

  it("brings nothing back as the room shrinks", () => {
    let before: string[] = [];
    for (let room = 420; room > 100; room -= 1) {
      const now: string[] = gave(room);
      expect(now).toEqual(expect.arrayContaining(before));
      before = now;
    }
  });

  it("closes up the readings before it drops a high figure, and the stations before a low battery's", () => {
    expect(stopRoom([side(240)], 3)).toEqual({ fits: [{ gave: ["date", "figures"], squeeze: 2 }], pinch: 0 });
    expect(stopRoom([side(192)], 3)).toEqual({ fits: [{ gave: ["date", "figures", "hot"], squeeze: 3 }], pinch: 2 });
  });

  it("keeps both halves of the line in step", () => {
    expect(stopRoom([side(500), side(192)], 3)).toMatchObject({ fits: [{ gave: [] }, { gave: ["date", "figures", "hot"] }], pinch: 2 });
  });
});

describe("a place for a message in Transit", () => {
  const none = { left: 0, right: 0 };

  it("prefers the side beside the readings, then the other one", () => {
    expect(placeMessage(150, { left: 200, right: 160 }, none)).toEqual({ side: "right", room: 160, makeWay: false });
    expect(placeMessage(150, { left: 200, right: 90 }, { left: 0, right: 100 })).toEqual({ side: "left", room: 200, makeWay: false });
  });

  it("asks something to make way only when neither side holds the message", () => {
    expect(placeMessage(150, { left: 100, right: 90 }, { left: 0, right: 80 })).toEqual({ side: "right", room: 170, makeWay: true });
    expect(placeMessage(150, { left: 120, right: 90 }, { left: 40, right: 0 })).toEqual({ side: "left", room: 160, makeWay: true });
  });

  it("takes the wider side when no side is wide enough", () => {
    expect(placeMessage(150, { left: 100, right: 60 }, none)).toEqual({ side: "left", room: 100, makeWay: false });
  });
});
