import { describe, expect, it } from "vitest";
import type { Placement, SavedLayout, WorkspaceDisplay } from "./api";
import { dropPosition, displayGeometry, windowStacks, WINDOW_TITLE_HEIGHT } from "./benchMapGeometry";
import { closestSetup } from "./layouts";

function slot(id: string, x: number, y: number, width: number, height: number): Placement {
  return { id, itemId: id, title: "", displayId: "laptop", rect: { x, y, width, height } };
}

describe("Bench map", () => {
  it("ranks display setups by missing and extra displays and rejects ties", () => {
    const single: SavedLayout = { platform: "macos", displays: ["built-in"], placements: [] };
    const withStudio = { ...single, displays: ["built-in", "studio"] };
    const externalOnly = { ...single, displays: ["external"] };
    const live = [{ id: "built-in", name: "Laptop", workArea: { x: 0, y: 0, width: 1440, height: 900 }, primary: true }];
    expect(closestSetup([externalOnly, withStudio, single], live)).toBe(2);
    expect(closestSetup([externalOnly, withStudio], live)).toBe(1);
    expect(closestSetup([withStudio, { ...single, displays: ["built-in", "external"] }], live)).toBeNull();
    expect(closestSetup([], live)).toBeNull();
  });

  it("keeps left-to-right order, scale and aspect ratios for connected displays", () => {
    const displays: WorkspaceDisplay[] = [
      { id: "portrait", name: "Portrait", primary: false, workArea: { x: -900, y: -300, width: 900, height: 1800 } },
      { id: "laptop", name: "Laptop", primary: true, workArea: { x: 0, y: 0, width: 1600, height: 1000 } },
    ];
    const layout: SavedLayout = { platform: "macos", displays: ["laptop", "portrait"], placements: [] };
    const { exact, span, screens } = displayGeometry(layout, displays);
    expect(exact).toBe(true);
    expect(screens.map(({ id, scale, ratio }) => ({ id, scale, ratio }))).toEqual([
      { id: "portrait", scale: 1, ratio: 0.5 },
      { id: "laptop", scale: 1000 / 1800, ratio: 1.6 },
    ]);
    expect(span).toBeCloseTo(0.5 + 1600 / 1800);

    const preview = displayGeometry({ ...layout, displayNames: { portrait: "My portrait" } }, [displays[1]]);
    expect(preview.exact).toBe(false);
    expect(preview.screens[1]).toMatchObject({ name: "My portrait", connected: false });
  });

  it("groups identical positions and puts overlapping titles behind smaller windows", () => {
    const placements = [
      slot("small", 0, 0, 25, 100),
      slot("big", 0, 0, 100, 100),
      slot("right", 50, 0, 50, 100),
      slot("same-spot", 50, 0, 50, 100),
      slot("middle", 0, 4, 50, 96),
    ];
    const groups = windowStacks(placements, 200);
    expect(groups.map(({ windows, offset }) => ({ ids: windows.map(({ id }) => id), offset }))).toEqual([
      { ids: ["big"], offset: 0 },
      { ids: ["right", "same-spot"], offset: WINDOW_TITLE_HEIGHT },
      { ids: ["middle"], offset: WINDOW_TITLE_HEIGHT },
      { ids: ["small"], offset: WINDOW_TITLE_HEIGHT * 3 },
    ]);
  });

  it("keeps a title and body even when there is too little room to move a window", () => {
    const ghost = slot("short", 0, 0, 50, 33);
    const groups = windowStacks([slot("big", 0, 0, 100, 100), ghost], 66);
    expect(groups[1].offset).toBe(0);
    expect(groups[1].rect).toEqual(ghost.rect);
  });

  it.each([[0.1, 0.5, "Left half"], [0.9, 0.5, "Right half"], [0.5, 0.1, "Top half"], [0.5, 0.9, "Bottom half"], [0.1, 0.1, "Top-left quarter"], [0.9, 0.9, "Bottom-right quarter"], [0.5, 0.5, "Full"]])("drops at %s, %s as %s", (x, y, name) => {
    expect(dropPosition(x, y).name).toBe(name);
  });
});
