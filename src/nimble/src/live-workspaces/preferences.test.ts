import { describe, expect, it } from "vitest";
import { added, preferring } from "./preferences";
import { firstConnected, type Displays } from "./presentation";

const desk = (...names: string[]): Displays => names.map((name, index) => ({
  id: `id-${name}`, name, primary: index === 0, builtIn: name === "Laptop",
  workArea: { x: index * 1000, y: 0, width: 1000, height: 800 },
}));
const home = desk("Laptop", "Samsung");
const office = desk("Left", "Right", "Laptop");
const goesTo = (preferred: string[], displays: Displays) => firstConnected(preferred, displays)?.name;
const moved = (preferred: string[], name: string, displays: Displays) =>
  preferring(preferred, displays.find((display) => display.name === name)!, displays);

describe("preferred displays", () => {
  it("uses the first one that is connected", () => {
    expect(goesTo(["Samsung", "Right"], home)).toBe("Samsung");
    expect(goesTo(["Samsung", "Right"], office)).toBe("Right");
    expect(goesTo(["Samsung", "Right"], desk("Laptop"))).toBeUndefined();
  });

  it("puts a moved Workspace's display ahead of the connected ones and keeps the others", () => {
    expect(moved(["Samsung"], "Right", office)).toEqual(["Samsung", "Right"]);
    expect(moved(["Samsung", "Right"], "Left", office)).toEqual(["Samsung", "Left", "Right"]);
    expect(moved(["Samsung", "Left", "Right"], "Right", office)).toEqual(["Samsung", "Right", "Left"]);
  });

  it("follows whichever display is main when that is preferred, and keeps it last", () => {
    expect(goesTo(["Samsung", "main"], home)).toBe("Samsung");
    expect(goesTo(["Samsung", "main"], office)).toBe("Left");
    expect(moved(["Samsung", "main"], "Right", office)).toEqual(["Samsung", "Right", "main"]);
    expect(moved(["Samsung", "Right", "main"], "Left", office)).toEqual(["Samsung", "Left", "Right", "main"]);
    expect(moved(["main"], "Laptop", home)).toEqual(["built-in", "main"]);
    expect(added(added(["Samsung"], "main"), "Right")).toEqual(["Samsung", "Right", "main"]);
  });

  it.each([
    [["Samsung"]], [["built-in", "Samsung"]], [["Samsung", "built-in"]], [["Samsung", "Left", "Right"]],
    [["Left", "built-in", "Samsung"]], [["built-in", "Samsung", "Right"]], [["Left", "Samsung", "built-in", "Right"]],
  ])("keeps the choice at one desk when %j changes at another", (start) => {
    for (const [here, there] of [[home, office], [office, home]]) {
      for (const { name } of here) {
        const next = moved(start, name, here);
        expect(goesTo(next, here)).toBe(name);
        const before = goesTo(start, there);
        if (before) expect(goesTo(next, there)).toBe(before);
      }
    }
  });
});
