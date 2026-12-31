import { describe, expect, it, vi } from "vitest";
import { placeCut } from "./addCut";
import { newItem } from "./keymap";
import { newLeader, type Leader, type MenuItem } from "./types";

const email: MenuItem = { type: "snippet", key: "z", label: "Email address", snippet: "Email address" };
const leader = (id: string, items: MenuItem[], mode: "tap" | "hyper" = "tap"): Leader => ({ ...newLeader(id, { key: "Space", mode }), id, items });
const none = () => { throw new Error("made a leader"); };

describe("placing a cut", () => {
  it("adds it to the first ordinary leader, on a key from its name", () => {
    const placed = placeCut([leader("hyper", [], "hyper"), leader("main", [newItem("menu", "e", "macos")]), leader("two", [])], { kind: "snippet", snippet: "Email address" }, "macos", none);
    expect(placed).toMatchObject({ leaderId: "main", path: ["m"] });
    expect(placed?.leaders?.map(({ id, items }) => [id, items.length])).toEqual([["hyper", 0], ["main", 2], ["two", 0]]);
    expect(placed?.leaders?.[1].items[1]).toEqual({ type: "snippet", key: "m", autoLabel: true, label: "Email address", snippet: "Email address" });
  });

  it("points at a cut that already does it, wherever it is", () => {
    const leaders = [leader("main", []), leader("two", [{ type: "submenu", key: "x", label: "Text", items: [email] }])];
    expect(placeCut(leaders, { kind: "snippet", snippet: "Email address" }, "macos", none)).toEqual({ leaders: null, leaderId: "two", path: ["x", "z"] });
    expect(placeCut(leaders, { kind: "snippet", snippet: "Address" }, "macos", none)).toMatchObject({ leaderId: "main", path: ["a"] });
    expect(placeCut(leaders, { kind: "snippets" }, "macos", none)).toMatchObject({ leaderId: "main", path: ["s"] });
  });

  it("makes a leader when there is none, and gives up when no key is free", () => {
    const make = vi.fn(() => leader("new", []));
    expect(placeCut([leader("hyper", [], "hyper")], { kind: "snippets" }, "macos", make)?.leaders?.map(({ id, items }) => [id, items.length])).toEqual([["new", 1], ["hyper", 0]]);
    expect(make).toHaveBeenCalledOnce();
    const full = [..."abcdefghijklmnopqrstuvwxyz0123456789"].map((key) => newItem("menu", key, "macos"));
    expect(placeCut([leader("main", full)], { kind: "snippets" }, "macos", none)).toBeNull();
  });
});
