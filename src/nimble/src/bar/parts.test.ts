import { renderHook } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { mockCommands } from "../test/mockCommands";
import { drawnParts, partsKey, useDrawnParts } from "./parts";

let sent: [number, number][][] = [];
beforeEach(() => {
  sent = [];
  mockCommands({ bar_parts_place: ({ parts }) => { sent.push(parts); return null; } });
});
afterEach(() => document.body.replaceChildren());

function bar(boxes: [number, number][], kind = "bar-preset-island") {
  const main = document.createElement("main");
  for (const [left, width] of boxes) {
    const part = document.createElement("div");
    part.className = kind;
    part.getBoundingClientRect = () => new DOMRect(left, 6, width, 32);
    main.append(part);
  }
  document.body.append(main);
  return main;
}

const flush = () => new Promise((resolve) => setTimeout(resolve, 40));

it("reports only bars that leave room beside them: a pill, a card or islands along the top or bottom", () => {
  expect(partsKey({ side: "top", length: "fit" })).toBe("top:fit");
  expect(partsKey({ side: "bottom", length: "islands" })).toBe("bottom:islands");
  expect(partsKey({ side: "top", length: "floating" })).toBe("top:floating");
  expect(partsKey({ side: "top", length: "full" })).toBeNull();
  expect(partsKey({ side: "left", length: "fit" })).toBeNull();
  expect(partsKey(undefined)).toBeNull();
});

it("measures each drawn part, a little wider than it looks, and skips the hidden ones", () => {
  const main = bar([[1080.4, 399.2], [0, 0], [8, 372]]);
  expect(drawnParts(main)).toEqual([[6, 382], [1078, 1482]]);
});

it("measures the failure alert drawn beside the parts, so it still takes the pointer", async () => {
  const main = bar([[1080, 400]], "bar-preset-surface");
  const root = { current: main };
  const { rerender } = renderHook(({ key }) => useDrawnParts(root, key), { initialProps: { key: "top:fit" } });
  await flush();
  const alert = document.createElement("span");
  alert.className = "bar-error";
  alert.setAttribute("role", "alert");
  alert.getBoundingClientRect = () => new DOMRect(0, 0, 120, 16);
  main.append(alert);
  rerender({ key: "top:fit:failed" });
  await flush();
  expect(sent[sent.length - 1]).toEqual([[-2, 122], [1078, 1482]]);
});

it("tells the window where its pill is, again when it changes size, and gives the row back when the bar spans it", async () => {
  const main = bar([[1080, 400]], "bar-preset-surface");
  const root = { current: main };
  const { rerender } = renderHook(({ key }) => useDrawnParts(root, key), { initialProps: { key: "top:fit" as string | null } });
  await flush();
  expect(sent).toEqual([[[1078, 1482]]]);
  rerender({ key: "top:fit" });
  await flush();
  expect(sent).toHaveLength(1);
  rerender({ key: null });
  await flush();
  expect(sent[sent.length - 1]).toEqual([]);
});

it("never sends anything for a bar that spans its edge", async () => {
  const root = { current: bar([[0, 1512]], "bar-preset-surface") };
  renderHook(() => useDrawnParts(root, null));
  await flush();
  expect(sent).toEqual([]);
  vi.restoreAllMocks();
});
