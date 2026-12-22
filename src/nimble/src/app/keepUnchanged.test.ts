import { expect, test } from "vitest";
import { keepUnchanged } from "./keepUnchanged";

test("an equal value keeps the earlier object", () => {
  const previous = { rows: [{ name: "Code", windows: 2 }, { name: "Review", windows: 0 }], managing: true };
  const next = { rows: [{ name: "Code", windows: 2 }, { name: "Review", windows: 0 }], managing: true };

  expect(keepUnchanged(previous, next)).toBe(previous);
});

test("a change keeps the parts that stayed the same", () => {
  const previous = { rows: [{ name: "Code", windows: 2 }, { name: "Review", windows: 0 }], app: { name: "Editor" } };
  const next = { rows: [{ name: "Code", windows: 2 }, { name: "Review", windows: 1 }], app: { name: "Editor" } };

  const kept = keepUnchanged(previous, next);

  expect(kept).toEqual(next);
  expect(kept).not.toBe(previous);
  expect(kept.rows).not.toBe(previous.rows);
  expect(kept.rows[0]).toBe(previous.rows[0]);
  expect(kept.rows[1]).toBe(next.rows[1]);
  expect(kept.app).toBe(previous.app);
});

test("added, removed and retyped values count as changes", () => {
  const longer = keepUnchanged<number[]>([1, 2], [1, 2, 3]);
  const shorter = keepUnchanged<number[]>([1, 2, 3], [1, 2]);
  const added = keepUnchanged<Record<string, number>>({ a: 1 }, { a: 1, b: 2 });
  const removed = keepUnchanged<Record<string, number>>({ a: 1, b: 2 }, { a: 1 });
  const renamed = keepUnchanged<Record<string, number | undefined>>({ a: 1, b: undefined }, { a: 1, c: undefined });

  expect(longer).toEqual([1, 2, 3]);
  expect(shorter).toEqual([1, 2]);
  expect(added).toEqual({ a: 1, b: 2 });
  expect(removed).toEqual({ a: 1 });
  expect(Object.keys(renamed)).toEqual(["a", "c"]);
  expect(keepUnchanged<unknown>([1], { 0: 1 })).toEqual({ 0: 1 });
  expect(keepUnchanged<unknown>({ 0: 1 }, [1])).toEqual([1]);
  expect(keepUnchanged<unknown>({ a: 1 }, null)).toBeNull();
  expect(keepUnchanged<unknown>(null, { a: 1 })).toEqual({ a: 1 });
  expect(keepUnchanged<unknown>("one", 1)).toBe(1);
});
