import { expect, it } from "vitest";
import { mergeEdits } from "./mergeEdits";

const cut = (key: string, label: string) => ({ type: "bench", key, label });

it("puts your edits over settings that changed since", () => {
  const base = { inner: 4, direct: { a: "back", b: "next", c: "previous" } };
  const edited = { inner: 4, direct: { a: "cycle-layout", b: "next", d: "balance" } };
  const current = { inner: 20, theme: "dark", direct: { a: "back", c: "previous", e: "undo" } };
  expect(mergeEdits<object>(base, edited, current)).toEqual({ inner: 20, theme: "dark", direct: { a: "cycle-layout", d: "balance", e: "undo" } });
});

it("merges menus by key, and keeps your order", () => {
  const menu = (label: string) => ({ key: "m", label: "Menu", items: [cut("x", label)] });
  const base = { items: [cut("a", "One"), cut("b", "Two"), menu("Old")] };
  const edited = { items: [cut("b", "Two"), cut("a", "One"), cut("n", "New"), menu("Old")] };
  const current = { items: [cut("a", "One"), menu("Renamed"), cut("z", "Last")] };
  expect(mergeEdits(base, edited, current)).toEqual({ items: [cut("a", "One"), cut("n", "New"), menu("Renamed"), cut("z", "Last")] });
});

it("refuses when both changed the same thing", () => {
  expect(mergeEdits({ a: "back" }, { a: "next" }, { a: "previous" })).toBeNull();
  expect(mergeEdits({ a: "back" }, { a: "next" }, {})).toBeNull();
  expect(mergeEdits<{ a?: string }>({ a: "back" }, {}, { a: "previous" })).toBeNull();
  expect(mergeEdits({ a: "back" }, { a: "next" }, { a: "next" })).toEqual({ a: "next" });
  expect(mergeEdits({ items: [cut("a", "One")] }, { items: [cut("a", "Mine")] }, { items: [cut("a", "Theirs")] })).toBeNull();
});
