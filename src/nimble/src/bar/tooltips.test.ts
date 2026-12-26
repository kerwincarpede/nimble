import { renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, it } from "vitest";
import { mockCommands } from "../test/mockCommands";
import type { BarTooltip, BarTooltipSide } from "./api";
import { TOOLTIP_SETTLE_MS, useNativeTooltips } from "./tooltips";

let sent: BarTooltip[][] = [];
let sides: BarTooltipSide[] = [];
beforeEach(() => {
  sent = [];
  sides = [];
  mockCommands({ bar_tooltips: ({ tooltips, side }) => { sent.push(tooltips); sides.push(side); return null; } });
});
afterEach(() => document.body.replaceChildren());

function bar() {
  const main = document.createElement("main");
  main.innerHTML = '<button class="bar-workspace" title="Workspace 1 · 2 windows"></button>'
    + '<button class="bar-workspace"></button>'
    + '<div inert><button class="bar-workspace" title="Folded away"></button></div>'
    + '<div class="bar-front-app" title="Safari"></div>';
  main.querySelectorAll<HTMLElement>(".bar-workspace, .bar-front-app").forEach((element, index) => {
    element.getBoundingClientRect = () => new DOMRect(index * 30, 4, 24, 24);
  });
  document.body.append(main);
  return main;
}

const settled = { timeout: TOOLTIP_SETTLE_MS * 2 };

it("gives macOS the name and place of each Workspace number and the front app, and again when a name changes", async () => {
  const main = bar();
  const { rerender } = renderHook(({ enabled }) => useNativeTooltips({ current: main }, enabled), { initialProps: { enabled: true } });
  const safari = { x: 90, y: 4, width: 24, height: 24, text: "Safari" };
  await waitFor(() => expect(sent).toEqual([[{ x: 0, y: 4, width: 24, height: 24, text: "Workspace 1 · 2 windows" }, safari]]), settled);

  main.querySelector<HTMLElement>(".bar-workspace")!.title = "Workspace 1 · 3 windows";
  rerender({ enabled: true });
  await waitFor(() => expect(sent).toHaveLength(2), settled);
  expect(sent[1][0].text).toBe("Workspace 1 · 3 windows");

  rerender({ enabled: false });
  await waitFor(() => expect(sent[2]).toEqual([]));
});

it("says which edge the bar sits on, so the names stay with it when its window grows", async () => {
  const main = bar();
  main.dataset.side = "bottom";
  renderHook(() => useNativeTooltips({ current: main }, true));
  await waitFor(() => expect(sides).toEqual(["bottom"]), settled);
});

it("leaves the tooltips to the page on other systems", async () => {
  const main = bar();
  renderHook(() => useNativeTooltips({ current: main }, false));
  await new Promise((resolve) => setTimeout(resolve, 40));
  expect(sent).toEqual([]);
});
