import { describe, expect, it } from "vitest";
import { labelSpace } from "./overviewLabels";

const tile = (x: number, y: number, width: number, height: number) => ({ x, y, width, height });

describe("where an Overview tile shows its app", () => {
  it("uses the whole tile when nothing is in front of it", () => {
    const tiles = [tile(0, 0, 0.5, 1), tile(0.5, 0, 0.5, 1)];
    expect(tiles.map((_, index) => labelSpace(tiles, index))).toEqual(tiles);
  });

  it("uses the part of a tucked window beside the main one", () => {
    const tucked = [tile(0, 0, 0.75, 1), tile(0.125, 0, 0.75, 1)];
    expect(labelSpace(tucked, 0)).toEqual(tile(0, 0, 0.125, 1));
    expect(labelSpace(tucked, 1)).toEqual(tucked[1]);
    const portrait = [tile(0, 0, 1, 0.75), tile(0, 0.25, 1, 0.75)];
    expect(labelSpace(portrait, 0)).toEqual(tile(0, 0, 1, 0.25));
  });

  it("stays clear of every window that shares the main area", () => {
    const tiles = [tile(0, 0, 0.75, 1), tile(0.125, 0, 0.375, 1), tile(0.5, 0, 0.375, 1)];
    expect(labelSpace(tiles, 0)).toEqual(tile(0, 0, 0.125, 1));
  });

  it("stays behind the front window when too little of the tile shows", () => {
    const tiles = [tile(0, 0, 0.9, 1), tile(0.02, 0, 0.98, 1)];
    expect(labelSpace(tiles, 0)).toEqual(tiles[0]);
  });
});
