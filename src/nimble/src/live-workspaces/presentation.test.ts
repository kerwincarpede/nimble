import { describe, expect, it } from "vitest";
import { displayPreference, matchDisplay, reorderHint, type Displays } from "./presentation";

const main: Displays[number] = {
  id: "laptop", name: "Retina Display", primary: true, builtIn: true,
  workArea: { x: 0, y: 0, width: 1200, height: 800 },
};
const external: Displays[number] = {
  id: "original", name: "Écran Pro", primary: false,
  workArea: { x: 1200, y: 0, width: 1920, height: 1080 },
};

describe("Workspace display preferences", () => {
  it("saves the name and finds it when the display comes back with a new ID", () => {
    const preference = displayPreference(external, [main, external]);
    const reconnected = { ...external, id: "reconnected" };
    expect(preference).toBe("Écran Pro");
    expect(matchDisplay(preference, [main, reconnected])).toBe(reconnected);
    expect(matchDisplay("écran", [main, reconnected])).toBe(reconnected);
    expect(matchDisplay(external.id, [main, external])).toBe(external);
    expect(displayPreference(main, [main, external])).toBe("built-in");
  });

  it("finds a display by the name it was saved under before it had a readable one", () => {
    const hkm = { ...external, name: "HKM 2700", formerName: "\\\\.\\DISPLAY1" };
    expect(matchDisplay("\\\\.\\display1", [main, hkm])).toBe(hkm);
    expect(matchDisplay("\\\\.\\DISPLAY2", [main, hkm])).toBeUndefined();
    expect(displayPreference(hkm, [main, hkm])).toBe("HKM 2700");
  });

  it("keeps distinct IDs for duplicate labels and does not resolve an ambiguous name", () => {
    const twin = { ...external, id: "twin", name: " éCRAN PRO " };
    const displays = [main, external, twin];
    expect(displayPreference(twin, displays)).toBe("twin");
    expect(displayPreference(external, displays)).toBe("original");
    expect(matchDisplay("Écran Pro", displays)).toBeUndefined();
    expect(matchDisplay("écran", displays)).toBeUndefined();
    expect(matchDisplay("twin", displays)).toBe(twin);
    const blank = { ...twin, name: " " };
    expect(displayPreference(blank, [main, blank])).toBe("twin");
  });
});

describe("reorder hint", () => {
  it("writes the keys the way each system writes its other keys", () => {
    expect(reorderHint("macos")).toBe("Drag, or press ⌥ ↑ or ⌥ ↓, to reorder.");
    expect(reorderHint("windows")).toBe("Drag, or press Alt+↑ or Alt+↓, to reorder.");
    expect(reorderHint("linux")).toBe("Drag, or press Alt+↑ or Alt+↓, to reorder.");
  });
});
