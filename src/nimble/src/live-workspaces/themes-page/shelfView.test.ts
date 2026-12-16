import { describe, expect, it } from "vitest";
import { scrollToShow, SHELF_GAP, shelfView } from "./shelfView";

const CARD = 200;
const STEP = CARD + SHELF_GAP;
const four = (count: number, scroll = 0) => shelfView({ count, scroll, width: 4 * CARD + 3 * SHELF_GAP, card: CARD });

describe("the cards a shelf shows", () => {
  it("shows every card when they fit, or before it is measured", () => {
    expect(four(4)).toEqual({ first: 1, last: 4, shown: 4, fits: true });
    expect(four(2)).toMatchObject({ first: 1, last: 2, fits: true });
    expect(shelfView({ count: 12, scroll: 0, width: 0, card: 0 })).toMatchObject({ first: 1, last: 12, fits: true });
  });

  it("follows the scroll and stops at the last card", () => {
    expect(four(12)).toEqual({ first: 1, last: 4, shown: 4, fits: false });
    expect(four(12, 4 * STEP + 6)).toMatchObject({ first: 5, last: 8 });
    expect(four(12, 99 * STEP)).toMatchObject({ first: 9, last: 12 });
    expect(shelfView({ count: 3, scroll: STEP, width: 90, card: CARD })).toMatchObject({ first: 2, last: 2, shown: 1 });
  });

  it("scrolls only as far as it takes to show a card", () => {
    const view = four(12, 4 * STEP);
    expect(scrollToShow({ index: 5, view, card: CARD })).toBeNull();
    expect(scrollToShow({ index: 1, view, card: CARD })).toBe(STEP);
    expect(scrollToShow({ index: 9, view, card: CARD })).toBe(6 * STEP);
    expect(scrollToShow({ index: 1, view: four(2), card: CARD })).toBeNull();
  });
});
