import { mockWindows } from "@tauri-apps/api/mocks";
import { act, render, screen, waitFor } from "@testing-library/react";
import { useRef } from "react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { mockCommands } from "../test/mockCommands";
import type { BarState } from "./api";
import { MOTION_EVENT } from "./barMotion";
import BarWindow from "./BarWindow";
import { DEFAULT_PRESET, storedPreset } from "./preset";
import { animating, clipInsets, glassRects, glassSelector, sameGlassRects, useGlass, type GlassRect } from "./glass";

let frames: FrameRequestCallback[] = [];
const flush = () => act(() => {
  const due = frames;
  frames = [];
  for (const callback of due) callback(0);
});
const reported = (calls: ReturnType<typeof mockCommands>) => waitFor(async () => {
  await flush();
  const rects = calls.filter(({ cmd }) => cmd === "bar_glass_update").map(({ payload }) => (payload as { rects: GlassRect[] }).rects);
  expect(rects.length).toBeGreaterThan(0);
  return rects[rects.length - 1];
});

beforeEach(() => {
  frames = [];
  vi.stubGlobal("requestAnimationFrame", (callback: FrameRequestCallback) => frames.push(callback));
  vi.stubGlobal("cancelAnimationFrame", () => {});
});

afterEach(() => vi.unstubAllGlobals());

it("asks for glass behind capsules and panels under Glass, and the sleeve when it is glass", () => {
  expect(glassSelector("glass", "black")).toBe(".bar-cap:not(.bar-preset .bar-cap), .bar-panel, .bar-preset-surface, .bar-preset-island");
  expect(glassSelector("black", "glass")).toBe(".bar-capsules .bar-centre");
  expect(glassSelector("black", "black")).toBe(":not(*)");
});

it("gives Halo's island glass away from the camera and its panels none, so a closing panel leaves no pane behind", () => {
  const selector = glassSelector("glass", "black", "halo");
  expect(selector).toBe(".bar-cap:not(.bar-preset .bar-cap), .bar-preset:not([data-notch]) > .bar-preset-surface");
  expect(selector).not.toContain(".bar-panel");
});

it("gives each of Orchid's islands glass and its opaque panels none", () => {
  const selector = glassSelector("glass", "black", "orchid");
  expect(selector).toContain(".bar-preset-island");
  expect(selector).not.toContain(".bar-panel");
});

it("gives Tide's card glass, or each of its two cards beside a camera, and its opaque panels none", () => {
  const root = document.createElement("main");
  const bar = '<div class="bar-preset-surface"><div class="bar-preset-zone"></div><div class="bar-preset-zone"></div></div><section class="bar-panel"></section>';
  root.innerHTML = `<div class="bar-preset">${bar}</div><div class="bar-preset" data-notch>${bar}</div>`;
  const glazed = [...root.querySelectorAll(glassSelector("glass", "black", "tide"))];
  const [plain, split] = root.querySelectorAll(".bar-preset-surface");
  expect(glazed).toEqual([plain, ...split.children]);
});

function dynamicCapsule(notch: boolean, boxes: { surface: DOMRect; start?: DOMRect; end?: DOMRect }) {
  const root = document.createElement("div");
  root.innerHTML = `<main class="workspace-bar bar-preset" data-skin="capsule"${notch ? " data-notch" : ""}>`
    + '<div class="bar-preset-surface" style="border-top-left-radius: 17px; border-bottom-left-radius: 17px; border-bottom-right-radius: 17px">'
    + (boxes.start ? '<div class="bar-preset-zone bar-preset-start" style="border-bottom-left-radius: 18px; clip-path: inset(0px 0px -40px -40px)"></div>' : "")
    + (boxes.end ? '<div class="bar-preset-zone bar-preset-end" style="border-bottom-right-radius: 18px; clip-path: inset(0px -40px -40px 0px)"></div>' : "")
    + "</div></main>";
  document.body.append(root);
  const place = (selector: string, box?: DOMRect) => {
    const element = root.querySelector<HTMLElement>(selector);
    if (element && box) element.getBoundingClientRect = () => box;
  };
  place(".bar-preset-surface", boxes.surface);
  place(".bar-preset-start", boxes.start);
  place(".bar-preset-end", boxes.end);
  return root;
}

it("gives Dynamic Capsule beside a camera one pane as wide as its two ears, not as its symmetric surface", () => {
  const surface = new DOMRect(236, 0, 1020, 38);
  const both = dynamicCapsule(true, { surface, start: new DOMRect(500, 0, 246, 38), end: new DOMRect(746, 0, 510, 38) });
  expect(glassRects(both, "glass", "black", "capsule")).toEqual([{ x: 500, y: 0, width: 756, height: 38, radius: 18, topRadius: 0, alpha: 1 }]);
  expect(glassRects(both, "black", "black", "capsule")).toEqual([]);
  both.remove();
  const lone = dynamicCapsule(true, { surface, end: new DOMRect(746, 0, 510, 38) });
  expect(glassRects(lone, "glass", "black", "capsule")).toEqual([{ x: 746, y: 0, width: 510, height: 38, radius: 18, topRadius: 0, alpha: 1 }]);
  lone.remove();
});

it("keeps Dynamic Capsule's glass inside the part of the bar that has unfolded", () => {
  const root = dynamicCapsule(true, { surface: new DOMRect(236, 0, 1020, 38), start: new DOMRect(500, 0, 246, 38), end: new DOMRect(746, 0, 510, 38) });
  const surface = root.querySelector<HTMLElement>(".bar-preset-surface")!;
  Object.defineProperties(surface, { offsetWidth: { value: 1020 }, offsetHeight: { value: 38 } });
  surface.style.clipPath = "inset(0px 300px 0px 300px round 17px)";
  surface.style.opacity = "0.5";
  expect(glassRects(root, "glass", "black", "capsule")).toEqual([{ x: 536, y: 0, width: 420, height: 38, radius: 18, topRadius: 0, alpha: 0.5 }]);
  root.remove();
});

it("gives Dynamic Capsule away from a camera one pane behind the whole pill", () => {
  const root = dynamicCapsule(false, { surface: new DOMRect(400, 8, 700, 34), start: new DOMRect(404, 8, 200, 34), end: new DOMRect(700, 8, 390, 34) });
  expect(glassRects(root, "glass", "black", "capsule")).toEqual([{ x: 400, y: 8, width: 700, height: 34, radius: 17, topRadius: 17, alpha: 1 }]);
  root.remove();
});

it("reports each visible capsule's rect with its top and bottom corner radii", () => {
  const root = document.createElement("main");
  root.innerHTML = '<div class="bar-cap" style="border-bottom-left-radius: 10px; border-top-left-radius: 0px"></div><div class="bar-cap"></div>';
  document.body.append(root);
  const [shown, hidden] = root.querySelectorAll<HTMLElement>(".bar-cap");
  shown.getBoundingClientRect = () => new DOMRect(8.4, 4, 120, 32);
  hidden.getBoundingClientRect = () => new DOMRect(0, 0, 0, 0);
  expect(glassRects(root, "glass", "black")).toEqual([{ x: 8, y: 4, width: 120, height: 32, radius: 10, topRadius: 0, alpha: 1 }]);
  root.remove();
});

it("reads an inset clip in pixels or percentages, expanding shorthand as margins do", () => {
  expect(clipInsets("none", 400, 300)).toEqual([0, 0, 0, 0]);
  expect(clipInsets("inset(0px 12px 30px 0px round 16px)", 400, 300)).toEqual([0, 12, 30, 0]);
  expect(clipInsets("inset(0px 0px 70% round 16px)", 400, 300)).toEqual([0, 0, 210, 0]);
  expect(clipInsets("inset(10px)", 400, 300)).toEqual([10, 10, 10, 10]);
});

it("follows a panel's scale, clip and opacity, so the glass fades and grows with it", () => {
  const root = document.createElement("main");
  root.innerHTML = '<section class="bar-panel" style="clip-path: inset(0px 0px 50% 0px); opacity: 0.4"></section>';
  document.body.append(root);
  const panel = root.querySelector<HTMLElement>(".bar-panel")!;
  Object.defineProperty(panel, "offsetWidth", { value: 400 });
  Object.defineProperty(panel, "offsetHeight", { value: 300 });
  panel.getBoundingClientRect = () => new DOMRect(10, 50, 360, 270);
  expect(glassRects(root, "glass", "black")).toEqual([{ x: 10, y: 50, width: 360, height: 135, radius: 0, topRadius: 0, alpha: 0.4 }]);
  root.remove();
});

let left = 10;
let moving = false;
const finishedOpening = { pending: false, playState: "finished" } as Animation;
const running = { pending: false, playState: "running" } as Animation;

function Bar({ theme, enabled }: { theme: string; enabled?: boolean }) {
  const root = useRef<HTMLElement>(null);
  useGlass(root, theme, "black", "capsules", undefined, enabled);
  return (
    <main ref={(element) => {
      root.current = element;
      if (element) element.getAnimations = () => (moving ? [finishedOpening, running] : [finishedOpening]);
    }}>
      <div className="bar-cap" ref={(element) => {
        if (element) element.getBoundingClientRect = () => new DOMRect(left, 4, 100, 32);
      }} />
    </main>
  );
}

it("reports at most once a frame, only on change, follows a scripted move and clears on Black", async () => {
  const calls = mockCommands({ bar_glass_update: () => null });
  const reports = () => calls.filter(({ cmd }) => cmd === "bar_glass_update").map(({ payload }) => (payload as { rects: { x: number }[] }).rects.map((rect) => rect.x));
  const { rerender, container } = render(<Bar theme="glass" />);
  await flush();
  expect(reports()).toEqual([[10]]);
  await flush();
  expect(reports()).toEqual([[10]]);

  moving = true;
  act(() => { container.querySelector("main")?.dispatchEvent(new Event(MOTION_EVENT)); });
  left = 40;
  await flush();
  left = 70;
  await flush();
  moving = false;
  left = 90;
  await flush();
  await flush();
  expect(reports()).toEqual([[10], [40], [70], [90]]);

  expect(frames).toHaveLength(0);

  rerender(<Bar theme="black" />);
  const all = reports();
  expect(all[all.length - 1]).toEqual([]);
});

it("measures nothing and watches nothing while native glass is off, and starts when it comes on", async () => {
  const calls = mockCommands({ bar_glass_update: () => null });
  const observed = vi.spyOn(MutationObserver.prototype, "observe");
  const listened = vi.spyOn(HTMLElement.prototype, "addEventListener");
  const measured = vi.spyOn(window, "getComputedStyle");
  const { rerender, container } = render(<Bar theme="glass" enabled={false} />);
  const main = container.querySelector("main")!;
  const watched = () => observed.mock.contexts.length;
  const heard = () => listened.mock.contexts.filter((target) => target === main).length;
  act(() => { main.dispatchEvent(new Event(MOTION_EVENT)); });
  act(() => { main.querySelector(".bar-cap")!.dispatchEvent(new Event("transitionrun", { bubbles: true })); });
  await flush();
  expect(frames).toHaveLength(0);
  expect(watched()).toBe(0);
  expect(heard()).toBe(0);
  expect(measured).not.toHaveBeenCalled();
  expect(calls.filter(({ cmd }) => cmd === "bar_glass_update")).toEqual([]);

  rerender(<Bar theme="glass" enabled />);
  await flush();
  expect(watched()).toBe(1);
  expect(heard()).toBe(3);
  expect(calls.filter(({ cmd }) => cmd === "bar_glass_update")).toHaveLength(1);

  rerender(<Bar theme="glass" enabled={false} />);
  const updates = calls.filter(({ cmd }) => cmd === "bar_glass_update").map(({ payload }) => (payload as { rects: GlassRect[] }).rects);
  expect(updates[updates.length - 1]).toEqual([]);
});

it("ignores interior slot animations, skips target requery on style-only mutations, and compares all rect fields", async () => {
  const root = document.createElement("main");
  root.innerHTML = '<div class="bar-cap"><button class="bar-slot"></button></div>';
  document.body.append(root);
  const cap = root.querySelector<HTMLElement>(".bar-cap")!;
  const slot = root.querySelector<HTMLElement>(".bar-slot")!;
  const selector = glassSelector("glass", "black");
  root.getAnimations = () => [{
    pending: false,
    playState: "running",
    effect: { target: slot, getComputedTiming: () => ({ iterations: 1 }) },
  } as unknown as Animation];
  expect(animating(root, selector)).toBe(false);

  root.getAnimations = () => [{
    pending: false,
    playState: "running",
    effect: { target: cap, getComputedTiming: () => ({ iterations: 1 }) },
  } as unknown as Animation];
  expect(animating(root, selector)).toBe(true);
  root.remove();

  const base = { x: 1, y: 2, width: 3, height: 4, radius: 5, topRadius: 6, alpha: 0.7 };
  expect(sameGlassRects([base], [{ ...base }])).toBe(true);
  expect(sameGlassRects([base], [{ ...base, topRadius: 7 }])).toBe(false);
  expect(sameGlassRects([base], [{ ...base, alpha: 0.8 }])).toBe(false);
  expect(sameGlassRects([base], [])).toBe(false);

  mockCommands({ bar_glass_update: () => null });
  const { container } = render(<Bar theme="glass" />);
  const main = container.querySelector("main")!;
  const querySpy = vi.spyOn(main, "querySelectorAll");
  await flush();
  expect(querySpy).toHaveBeenCalledTimes(1);
  querySpy.mockClear();

  const inner = document.createElement("span");
  inner.className = "bar-slot";
  main.querySelector(".bar-cap")!.append(inner);
  await act(async () => {});
  await flush();
  expect(querySpy).toHaveBeenCalledTimes(1);
  querySpy.mockClear();

  inner.dispatchEvent(new Event("animationstart", { bubbles: true }));
  expect(frames).toHaveLength(0);

  main.querySelector<HTMLElement>(".bar-cap")!.style.opacity = "0.5";
  await act(async () => {});
  await flush();
  expect(querySpy).not.toHaveBeenCalled();
});

it("puts glass behind a preset bar's surface and islands, and not behind the flat capsules on them", () => {
  const root = document.createElement("main");
  root.className = "workspace-bar bar-preset";
  root.innerHTML = '<div class="bar-preset-island"><div class="bar-cap"></div></div><div class="bar-preset-island"></div>';
  document.body.append(root);
  const [first, second] = root.querySelectorAll<HTMLElement>(".bar-preset-island");
  first.getBoundingClientRect = () => new DOMRect(8, 8, 300, 34);
  second.getBoundingClientRect = () => new DOMRect(1200, 8, 200, 34);
  root.querySelector<HTMLElement>(".bar-cap")!.getBoundingClientRect = () => new DOMRect(20, 12, 80, 26);
  expect(glassRects(root, "glass", "black").map(({ x, width }) => [x, width])).toEqual([[8, 300], [1200, 200]]);
  expect(glassRects(root, "black", "black")).toEqual([]);
  root.remove();
});

it("keeps native glass off the asymmetrically rounded Workspaces tab", () => {
  expect(glassSelector("glass", "black", "monolith")).toBe(".bar-cap:not(.bar-preset .bar-cap), .bar-panel, .bar-preset-zone > .bar-cap:not(.bar-preset-workspaces)");
  const root = document.createElement("main");
  root.className = "workspace-bar bar-preset";
  root.dataset.skin = "monolith";
  root.innerHTML = '<div class="bar-preset-surface"><div class="bar-preset-zone"><div class="bar-cap"></div></div>'
    + '<div class="bar-preset-zone"><nav class="bar-cap bar-preset-workspaces"></nav></div>'
    + '<div class="bar-preset-zone"><div class="bar-cap"></div><div class="bar-cap"></div></div></div>';
  document.body.append(root);
  root.querySelector<HTMLElement>(".bar-preset-surface")!.getBoundingClientRect = () => new DOMRect(4, 4, 1504, 30);
  const boxes: [number, number][] = [[10, 160], [660, 190], [1200, 120], [1330, 170]];
  root.querySelectorAll<HTMLElement>(".bar-cap").forEach((cap, index) => {
    cap.getBoundingClientRect = () => new DOMRect(boxes[index][0], 4, boxes[index][1], 30);
  });
  expect(glassRects(root, "glass", "black", "monolith").map(({ x, width }) => [x, width])).toEqual([boxes[0], boxes[2], boxes[3]]);
  root.remove();
});

it("reports a Card bar's surface to the native glass", async () => {
  mockWindows("bar-local");
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
    return this.matches(".bar-preset-surface") ? new DOMRect(8, 8, 1496, 36) : new DOMRect(0, 0, 0, 0);
  });
  const card: BarState = {
    revision: 1,
    frontApp: null,
    panel: null,
    workspaces: { managing: true, rows: [{ name: "Code", displayId: "local", showing: true, windows: 1 }] },
    display: {
      id: "local", notchWidth: 0, notchHeight: 0, notchOffset: 0, layout: "capsules", narrow: false,
      widgets: [{ id: "workspaces", enabled: true }],
      preset: storedPreset({ ...DEFAULT_PRESET, theme: "glass", tint: 0.45, cur: "ring", capR: 12 }),
      shape: { side: "top", length: "floating", thickness: 36, margin: 8, radius: 12, align: "centre", finish: "plain", start: ["workspaces"], centre: [], end: [] },
    },
  };
  const calls = mockCommands({ bar_state: () => card, bar_glass_update: () => null });
  render(<BarWindow />);
  await screen.findByRole("button", { name: "Workspace Code" });
  expect(await reported(calls)).toEqual([{ x: 8, y: 8, width: 1496, height: 36, radius: 0, topRadius: 0, alpha: 1 }]);
});

const monolith: BarState = {
  revision: 1,
  frontApp: null,
  panel: null,
  workspaces: { managing: true, rows: [{ name: "Code", displayId: "local", showing: true, windows: 1 }] },
  display: {
    id: "local", notchWidth: 0, notchHeight: 0, notchOffset: 0, layout: "capsules", narrow: false,
    widgets: [{ id: "workspaces", enabled: true }, { id: "clock", enabled: true }],
    preset: { ...storedPreset({ ...DEFAULT_PRESET, theme: "glass" }), skin: "monolith" },
    shape: { side: "top", length: "floating", thickness: 30, margin: 4, radius: 9, align: "centre", finish: "plain", start: [], centre: ["workspaces"], end: ["clock"] },
  },
};

it.each(["linux", "windows"] as const)("reports no glass on %s, where there is none to place", async (platform) => {
  mockWindows("bar-local");
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
    return this.matches(".bar-preset-zone > .bar-cap") ? new DOMRect(1300, 4, 120, 30) : new DOMRect(0, 0, 0, 0);
  });
  const calls = mockCommands({ bar_state: () => ({ ...monolith, platform }), bar_glass_update: () => null });
  render(<BarWindow />);
  const workspace = await screen.findByRole("button", { name: "Workspace Code" });
  await flush();
  act(() => { workspace.closest(".bar-cap")!.dispatchEvent(new Event("transitionrun", { bubbles: true })); });
  await flush();
  await flush();
  expect(calls.filter(({ cmd }) => cmd === "bar_glass_update")).toEqual([]);
});

it("reports a Monolith bar's glass on macOS", async () => {
  mockWindows("bar-local");
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
    return this.matches(".bar-preset-zone > .bar-cap") ? new DOMRect(1300, 4, 120, 30) : new DOMRect(0, 0, 0, 0);
  });
  const calls = mockCommands({ bar_state: () => ({ ...monolith, platform: "macos" as const }), bar_glass_update: () => null });
  render(<BarWindow />);
  await screen.findByRole("button", { name: "Workspace Code" });
  expect((await reported(calls)).map(({ x, width }) => [x, width])).toContainEqual([1300, 120]);
});

it("gives a Monolith bar's capsules their own native glass and leaves the row between them clear", async () => {
  mockWindows("bar-local");
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
    if (this.matches(".bar-preset-surface")) return new DOMRect(4, 4, 1504, 30);
    if (this.matches(".bar-preset-workspaces")) return new DOMRect(680, 0, 150, 34);
    return this.matches(".bar-preset-zone > .bar-cap") ? new DOMRect(1300, 4, 120, 30) : new DOMRect(0, 0, 0, 0);
  });
  const calls = mockCommands({ bar_state: () => monolith, bar_glass_update: () => null });
  render(<BarWindow />);
  await screen.findByRole("button", { name: "Workspace Code" });
  const last = (await reported(calls)).map(({ x, width }) => [x, width]);
  expect(last).not.toContainEqual([680, 150]);
  expect(last).toContainEqual([1300, 120]);
  expect(last).not.toContainEqual([4, 1504]);
  expect(last).toHaveLength(document.querySelectorAll(".bar-preset-zone > .bar-cap:not(.bar-preset-workspaces)").length);
});
