import { describe, expect, it } from "vitest";
import { appItem } from "../onboarding/setup";
import type { InstalledApp } from "../workspace/api";
import { hyperKey, pathsTo, placeItem, shortestFirst } from "./appPaths";
import type { MenuItem } from "./types";

const app = (name: string): InstalledApp => ({ name, app: { kind: "desktopId", id: `${name}.desktop` } });
const TERMINAL = app("Terminal");
const FILES = app("Files");
const keysOf = (items: MenuItem[]): unknown[] => items.map((item) => (item.type === "submenu" ? { [item.key]: keysOf(item.items) } : item.key));

describe("appPaths", () => {
  const menu = (): MenuItem[] => [appItem("x", TERMINAL, "linux"), { type: "submenu", key: "a", label: "Apps", items: [appItem("t", TERMINAL, "linux"), appItem("f", FILES, "linux")] }];

  it("finds every path to an app, shortest first", () => {
    expect(shortestFirst(pathsTo(menu(), TERMINAL))).toEqual([["x"], ["a", "t"]]);
  });

  it("rekeys an item in place in its own menu", () => {
    expect(keysOf(placeItem(menu(), ["a", "t"], ["a"], appItem("y", TERMINAL, "linux"), null))).toEqual(["x", { a: ["y", "f"] }]);
  });

  it("moves an item into another menu and drops the item it replaces", () => {
    const items = menu();
    expect(keysOf(placeItem(items, ["x"], ["a"], { ...items[0], key: "f" }, "f"))).toEqual([{ a: ["t", "f"] }]);
  });

  it("lowercases Hyper letters and refuses shifted symbols", () => {
    expect(hyperKey("K")).toBe("k");
    expect(hyperKey("F5")).toBe("F5");
    expect(hyperKey("!")).toBeNull();
  });
});
