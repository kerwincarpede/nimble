import { describe, expect, it } from "vitest";
import {
  bounded, displayOf, effectiveGaps, findRule, innerAxes, linked, newRule, outerSides, ownValues, ruleFor,
  clearDisplayGaps, hasOwnGaps, setDisplayGap, setDefaultGap, setDisplayLayout, setRuleValue, type DisplayInfo,
} from "./tiling";
import { setOwnPeek } from "./scrolling";

const hisense: DisplayInfo = { id: "H-1", name: "HISENSE 55", primary: true, workArea: { x: 0, y: 0, width: 3840, height: 2160 } };
const builtIn: DisplayInfo = { id: "B-1", name: "Built-in Retina Display", builtIn: true };
const displays = [hisense, builtIn];

describe("gaps", () => {
  it("reads one number or each axis and side, with the backend's defaults", () => {
    expect(innerAxes(undefined)).toEqual({ horizontal: 8, vertical: 8 });
    expect(innerAxes(6)).toEqual({ horizontal: 6, vertical: 6 });
    expect(innerAxes({ vertical: 12 })).toEqual({ horizontal: 8, vertical: 12 });
    expect(innerAxes({ horizontal: -3 }, { horizontal: 1, vertical: 2 })).toEqual({ horizontal: 0, vertical: 2 });
    expect(outerSides(undefined)).toEqual({ top: 10, bottom: 10, left: 10, right: 10 });
    expect(outerSides(4)).toEqual({ top: 4, bottom: 4, left: 4, right: 4 });
    expect(outerSides({ top: 50 })).toEqual({ top: 50, bottom: 0, left: 0, right: 0 });
    expect([linked(undefined), linked(3), linked({ top: 1 })]).toEqual([true, true, false]);
  });

  it("sets one default gap at a time and clears it back to Nimble's default", () => {
    expect(setDefaultGap({ inner: 8, layout: "tiles" }, "vertical", 12)).toEqual({ inner: { horizontal: 8, vertical: 12 }, layout: "tiles" });
    expect(setDefaultGap({ inner: { horizontal: 8, vertical: 12 } }, "vertical", 8)).toEqual({ inner: 8 });
    expect(setDefaultGap({ inner: { horizontal: 5, vertical: 12 } }, "vertical", null)).toEqual({ inner: { horizontal: 5, vertical: 8 } });
    expect(setDefaultGap({ inner: { horizontal: 8, vertical: 12 } }, "vertical", null)).toEqual({});
    expect(setDefaultGap({}, "left", 4)).toEqual({ outer: { top: 10, bottom: 10, left: 4, right: 10 } });
    expect(setDefaultGap({ outer: 6 }, "left", 4)).toEqual({ outer: { top: 6, bottom: 6, left: 4, right: 6 } });
    expect(setDefaultGap({ outer: { top: 6, bottom: 6, left: 4, right: 6 } }, "left", 6)).toEqual({ outer: 6 });
    expect(setDefaultGap({ outer: { top: 10, bottom: 10, left: 4, right: 10 } }, "left", null)).toEqual({});
  });

  it("keeps opposite edges to half the screen", () => {
    expect(bounded(10, 10, 100)).toEqual([10, 10]);
    expect(bounded(600, 200, 1000)).toEqual([375, 125]);
  });
});

describe("display rules", () => {
  it("finds a display's rule by ID, then exact name, then a unique part of its name", () => {
    expect(ruleFor([{ name: "HISENSE 55" }, { id: "H-1" }], hisense, displays)).toBe(1);
    expect(ruleFor([{ name: "Retina" }, { name: "hisense 55" }], hisense, displays)).toBe(1);
    expect(ruleFor([{ name: "Retina" }], builtIn, displays)).toBe(0);
    expect(ruleFor([{ name: "i" }], builtIn, displays)).toBe(-1);
    expect(ruleFor([{ name: "SAMSUNG" }], hisense, displays)).toBe(-1);
    expect(displayOf([{ name: "SAMSUNG" }, { name: "HISENSE" }], 1, displays)).toBe(hisense);
    expect(displayOf([{ name: "SAMSUNG" }], 0, displays)).toBeUndefined();
  });

  it("finds a rule saved under a display's former name, and edits it under the current one", () => {
    const hkm: DisplayInfo = { id: "K-1", name: "HKM 2700", formerName: "\\\\.\\DISPLAY1" };
    const saved = [{ name: "\\\\.\\display1", layout: "tiles" as const, outer: { top: 4 } }];
    expect(ruleFor(saved, hkm, [hkm, builtIn])).toBe(0);
    expect(ruleFor(saved, builtIn, [hkm, builtIn])).toBe(-1);
    expect(ruleFor([...saved, { name: "HKM 2700" }], hkm, [hkm, builtIn])).toBe(1);
    expect(setDisplayLayout({ displays: saved }, hkm, [hkm, builtIn], "accordion"))
      .toEqual({ displays: [{ name: "HKM 2700", layout: "accordion", outer: { top: 4 } }] });
    expect(setDisplayGap({ displays: saved }, hkm, [hkm, builtIn], "top", 6))
      .toEqual({ displays: [{ name: "HKM 2700", layout: "tiles", outer: { top: 6 } }] });
    expect(setOwnPeek({ displays: saved }, hkm, [hkm, builtIn], 18))
      .toEqual({ displays: [{ name: "HKM 2700", layout: "tiles", outer: { top: 4 }, scrolling: { peek: 18 } }] });
    const twin = { ...hkm, id: "K-2", formerName: "\\\\.\\DISPLAY2" };
    expect(setDisplayLayout({ displays: saved }, hkm, [hkm, twin], "accordion"))
      .toEqual({ displays: [{ id: "K-1", layout: "accordion", outer: { top: 4 } }] });
  });

  it("applies a rule's own values over the global ones", () => {
    const settings = { inner: { horizontal: 8, vertical: 10 }, outer: 10, displays: [{ name: "HISENSE", inner: { vertical: 4 }, outer: { top: 50 } }] };
    expect(effectiveGaps(settings, hisense, displays)).toEqual({ horizontal: 8, vertical: 4, top: 50, bottom: 10, left: 10, right: 10 });
    expect(effectiveGaps(settings, builtIn, displays)).toEqual({ horizontal: 8, vertical: 10, top: 10, bottom: 10, left: 10, right: 10 });
    expect(effectiveGaps({ displays: [{ id: "B-1", inner: 2 }] }, builtIn, displays)).toMatchObject({ horizontal: 2, vertical: 2 });
  });

  it("reads one outer number on a rule as all four sides", () => {
    const rule = { name: "HISENSE", outer: 4 };
    expect(effectiveGaps({ outer: 10, displays: [rule] }, hisense, displays)).toMatchObject({ top: 4, bottom: 4, left: 4, right: 4 });
    expect(ownValues(rule)).toEqual({ top: 4, bottom: 4, left: 4, right: 4 });
    expect(setRuleValue(rule, "top", 6)).toEqual({ name: "HISENSE", outer: { top: 6, bottom: 4, left: 4, right: 4 } });
    expect(setRuleValue(rule, "top", null)).toEqual({ name: "HISENSE", outer: { bottom: 4, left: 4, right: 4 } });
  });

  it("saves only the values a rule sets", () => {
    expect(ownValues({ name: "HISENSE", inner: 6, outer: { top: 50 } })).toEqual({ horizontal: 6, vertical: 6, top: 50 });
    expect(setRuleValue({ name: "A", inner: 6 }, "vertical", 6)).toEqual({ name: "A", inner: 6 });
    expect(setRuleValue({ name: "A", inner: 6 }, "vertical", 9)).toEqual({ name: "A", inner: { horizontal: 6, vertical: 9 } });
    expect(setRuleValue({ name: "A", inner: { vertical: 9 } }, "vertical", null)).toEqual({ name: "A" });
    expect(setRuleValue({ name: "A" }, "horizontal", 3)).toEqual({ name: "A", inner: { horizontal: 3 } });
    expect(setRuleValue({ name: "A", keep: true }, "top", 50)).toEqual({ name: "A", keep: true, outer: { top: 50 } });
    expect(setRuleValue({ name: "A", outer: { top: 50 } }, "top", null)).toEqual({ name: "A" });
  });

  it("finds a row again by ID or name after another save moved it", () => {
    const rules = [{ name: "DELL" }, { id: "H-1" }, { name: "HISENSE" }, {}];
    expect(findRule(rules.slice(1), { name: "HISENSE" }, 2)).toBe(1);
    expect(findRule(rules.slice(1), { id: "H-1" }, 1)).toBe(0);
    expect(findRule(rules.slice(1), { name: "DELL" }, 0)).toBe(-1);
    expect(findRule([{ id: "D", name: "DELL" }], { name: "DELL" }, 0)).toBe(-1);
    expect(findRule(rules, {}, 3)).toBe(3);
    expect(findRule(rules, {}, 0)).toBe(-1);
  });

  it("adds a display by name unless another connected display shares it", () => {
    expect(newRule(hisense, displays)).toEqual({ name: "HISENSE 55" });
    const twin = { ...hisense, id: "H-2", name: "hisense 55" };
    const both = [...displays, twin];
    expect(newRule(twin, both)).toEqual({ id: "H-2" });
    expect(newRule({ ...twin, name: " " }, [])).toEqual({ id: "H-2" });
    expect(ruleFor([{ name: hisense.name }], twin, both)).toBe(-1);
    expect(ruleFor([{ name: hisense.name }, { id: twin.id }], twin, both)).toBe(1);
    expect(ruleFor([{ name: hisense.name }], twin, [twin])).toBe(0);
  });
});

describe("setDisplayLayout", () => {
  const dell = { id: "D1", name: "DELL" };
  const lg = { id: "L1", name: "LG" };
  it("adds a rule by name, keeps gaps and removes an empty rule", () => {
    const added = setDisplayLayout({ layout: "tiles" }, dell, [dell, lg], "accordion");
    expect(added.displays).toEqual([{ name: "DELL", layout: "accordion" }]);
    expect(setDisplayLayout(added, dell, [dell, lg], null)).toEqual({ layout: "tiles" });
    const gaps = setDisplayLayout({ displays: [{ name: "LG", inner: 4, layout: "accordion" }] }, lg, [dell, lg], null);
    expect(gaps.displays).toEqual([{ name: "LG", inner: 4 }]);
    expect(setDisplayLayout({}, lg, [dell, lg], null)).toEqual({});
  });

  it("uses an ID for a new rule when another connected display has the same label", () => {
    const twin = { id: "D2", name: "dell" };
    const options = [dell, twin];
    const settings = { displays: [{ name: "DELL", inner: 4 }] };
    const updated = setDisplayLayout(settings, twin, options, "accordion");
    expect(updated.displays).toEqual([{ name: "DELL", inner: 4 }, { id: "D2", layout: "accordion" }]);
    expect(ruleFor(updated.displays!, dell, options)).toBe(-1);
  });
});

describe("a display's own gaps", () => {
  const dell = { id: "D1", name: "DELL" };
  const lg = { id: "L1", name: "LG" };
  it("adds a rule for the first gap, keeps its layout when the gaps are cleared, and removes an empty rule", () => {
    const own = setDisplayGap({ inner: 8 }, dell, [dell, lg], "top", 20);
    expect(own.displays).toEqual([{ name: "DELL", outer: { top: 20 } }]);
    expect(hasOwnGaps(own, dell, [dell, lg])).toBe(true);
    expect(hasOwnGaps(own, lg, [dell, lg])).toBe(false);
    expect(hasOwnGaps(null, lg, [dell, lg])).toBe(false);
    const both = setDisplayGap(setDisplayLayout(own, dell, [dell, lg], "accordion"), dell, [dell, lg], "horizontal", 4);
    expect(both.displays).toEqual([{ name: "DELL", outer: { top: 20 }, layout: "accordion", inner: { horizontal: 4 } }]);
    expect(clearDisplayGaps(both, dell, [dell, lg]).displays).toEqual([{ name: "DELL", layout: "accordion" }]);
    expect(clearDisplayGaps(own, dell, [dell, lg])).toEqual({ inner: 8 });
    expect(clearDisplayGaps({ inner: 8 }, dell, [dell, lg])).toEqual({ inner: 8 });
    expect(setDisplayGap({ inner: 8 }, dell, [dell, lg], "top", null)).toEqual({ inner: 8 });
  });
});
