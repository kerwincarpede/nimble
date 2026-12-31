import { describe, expect, it } from "vitest";
import type { SnippetGroup } from "./snippetFilter";
import { drawnRows, placesOf, ROW, roomFor, rowTop, scrollFor, TITLE } from "./snippetRoom";

const group = (title: string, count: number): SnippetGroup => ({ title, snippets: Array.from({ length: count }, (_, at) => ({ name: `${title} ${at}`, text: "", apps: [] })) });

describe("the room for snippets", () => {
  const { places, count, height } = placesOf([group("Slack", 3), group("Everywhere", 997)]);

  it("places every row under its group's title", () => {
    expect(count).toBe(1000);
    expect(rowTop(places, 0)).toBe(TITLE);
    expect(rowTop(places, 2)).toBe(TITLE + 2 * ROW);
    expect(rowTop(places, 3)).toBe(2 * TITLE + 3 * ROW);
    expect(rowTop(places, 999) + ROW).toBeLessThanOrEqual(height);
  });

  it("draws the rows in view and the rows round the choice", () => {
    const rows = drawnRows(places, count, 900, 0);
    expect(rows.slice(0, 5)).toEqual([0, 1, 2, 3, 4]);
    expect(rows).toEqual(expect.arrayContaining([895, 900, 905]));
    expect(rows).not.toContain(500);
    expect(rows.length).toBeLessThan(60);
    expect(drawnRows([], 0, 0, 0)).toEqual([]);
  });

  it("scrolls only when the choice leaves the view, and leaves its neighbour peeking", () => {
    const view = 264;
    expect(scrollFor(places, count, 1, 0, view)).toBe(0);
    const down = scrollFor(places, count, 20, 0, view);
    expect(down + view).toBeGreaterThan(rowTop(places, 20) + ROW);
    expect(scrollFor(places, count, 19, down, view)).toBe(down);
    expect(scrollFor(places, count, 0, down, view)).toBe(0);
    expect(scrollFor(places, count, 999, 0, view)).toBe(height - view);
  });

  it("keeps room for other apps' snippets without growing past a few rows", () => {
    expect(roomFor([group("Everywhere", 2)], 0)).toBe(placesOf([group("Everywhere", 2)]).height);
    expect(roomFor([group("Everywhere", 2)], 40)).toBe(TITLE + 5 * ROW + 6);
    expect(roomFor([group("Everywhere", 30)], 40)).toBe(placesOf([group("Everywhere", 30)]).height);
    expect(roomFor([], 0)).toBe(0);
  });
});
