import { describe, expect, it } from "vitest";
import { islandNotice, type IslandNoticeSpace } from "./islandNotice";

const space = (over: Partial<IslandNoticeSpace> = {}): IslandNoticeSpace => ({
  bar: { width: 1440, height: 60 }, edge: "top", inset: { near: 10, far: 44 }, margin: 10,
  workspaces: { left: 14, right: 154 }, island: { left: 10, right: 260 }, camera: null, ...over,
});

describe("a layout notice on a bar of islands", () => {
  it.each([["drop", 36], ["all", 62]] as const)("floats %s under the Workspaces, clear of their island", (style, height) => {
    const card = islandNotice(style, 120, space());
    expect(card.offset).toBeGreaterThan(44);
    expect(card).toMatchObject({ middle: 84, width: 120, height });
    expect(card.closed).toMatch(new RegExp(`^inset\\(0px .* ${height}px round`));
    expect(card.opened).toBe("inset(0px 0px 0px round 18px)");
  });

  it("makes room for a second row of layouts", () => {
    expect(islandNotice("all", 248, space(), 2).height).toBe(112);
  });

  it("opens away from a bottom bar", () => {
    expect(islandNotice("drop", 120, space({ edge: "bottom" })).closed).toMatch(/^inset\(36px .* 0px round/);
  });

  it("stays inside the bar's ends", () => {
    expect(islandNotice("all", 400, space()).middle).toBe(210);
    expect(islandNotice("all", 400, space({ workspaces: { left: 1300, right: 1430 } })).middle).toBe(1230);
  });

  it("covers only the Workspaces when it shows in the bar, so the rest of their island stays readable", () => {
    const card = islandNotice("bar", 120, space({ workspaces: { left: 38, right: 178 } }));
    expect(card).toMatchObject({ middle: 108, width: 142, height: 28, offset: 13, radius: 14 });
  });

  it("grows past a short row of Workspaces without leaving their island", () => {
    expect(islandNotice("bar", 120, space({ workspaces: { left: 38, right: 66 } }))).toMatchObject({ middle: 70, width: 120 });
  });

  it("spans both islands beside a camera", () => {
    const around = space({ camera: { middle: 720, width: 180 }, island: { left: 560, right: 870 } });
    expect(islandNotice("bar", 120, around)).toMatchObject({ middle: 720, width: 320, height: 34, offset: 10 });
    expect(islandNotice("drop", 120, around).middle).toBe(720);
  });
});
