import { renderHook } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { closeIntoCapsule, movePanelFromLast, PANEL_MOVING, rememberPanel, useMarkerGlide } from "./barMotion";

const originalAnimate = Element.prototype.animate;
const animate = vi.fn();

beforeEach(() => {
  animate.mockReset().mockReturnValue({ finished: Promise.resolve() });
  Element.prototype.animate = animate;
  vi.stubGlobal("matchMedia", () => ({ matches: false }));
});

afterEach(() => {
  Element.prototype.animate = originalAnimate;
  vi.unstubAllGlobals();
});

function panelAt(left: number, width = 300, height = 200) {
  const panel = document.createElement("section");
  panel.className = "bar-panel";
  panel.getBoundingClientRect = () => new DOMRect(left, 40, width, height);
  return panel;
}

it("moves a panel that replaces another across from the old place, scaled by speed", () => {
  rememberPanel(panelAt(100));
  const next = panelAt(400);
  expect(movePanelFromLast(next, 1.5)).toBe(true);
  expect(animate).toHaveBeenCalledWith(
    [
      { transform: "translateX(-300px)", opacity: 1, clipPath: "inset(0 0px 0px 0 round var(--theme-panel-r, var(--panel-r, 16px)))" },
      { transform: "none", opacity: 1, clipPath: "inset(0 0 0 0 round var(--theme-panel-r, var(--panel-r, 16px)))" },
    ],
    { duration: 210, easing: "cubic-bezier(.3, .7, .1, 1)" },
  );
  expect(movePanelFromLast(panelAt(100), 1.5)).toBe(false);
});

it("also resizes from the old panel's size by revealing the new one", () => {
  rememberPanel(panelAt(100, 300, 200));
  expect(movePanelFromLast(panelAt(100, 400, 320), 1)).toBe(true);
  expect(animate.mock.calls[0][0][0]).toMatchObject({
    transform: "translateX(0px)",
    clipPath: "inset(0 100px 120px 0 round var(--theme-panel-r, var(--panel-r, 16px)))",
  });
});

it("keeps text at its natural size when switching to a smaller panel", () => {
  rememberPanel(panelAt(100, 400, 520));
  expect(movePanelFromLast(panelAt(100, 340, 260), 1)).toBe(true);
  const [start, end] = animate.mock.calls[0][0];
  expect(start.opacity).toBeLessThan(1);
  expect(start.transform).toBe("translateX(0px)");
  expect(start.clipPath).toBe("inset(0 0px 0px 0 round var(--theme-panel-r, var(--panel-r, 16px)))");
  expect(end.transform).toBe("none");
});

it("shrinks the panel into its capsule before closing, and closes at once under Reduce motion", async () => {
  const bar = document.createElement("main");
  bar.append(panelAt(0));
  await closeIntoCapsule(bar, 2);
  expect(animate).toHaveBeenCalledTimes(1);
  expect(animate.mock.calls[0][1]).toMatchObject({ duration: 280 });

  vi.stubGlobal("matchMedia", () => ({ matches: true }));
  animate.mockClear();
  expect(closeIntoCapsule(bar, 2)).toBeNull();
  rememberPanel(panelAt(100));
  expect(movePanelFromLast(panelAt(400), 1.5)).toBe(false);
  expect(animate).not.toHaveBeenCalled();
});

it("keeps native glass off a panel while it moves and gives it back when the move ends", async () => {
  let end = () => {};
  animate.mockReturnValue({ finished: new Promise<void>((resolve) => { end = resolve; }) });
  rememberPanel(panelAt(100));
  const next = panelAt(400);
  expect(movePanelFromLast(next, 1)).toBe(true);
  expect(next).toHaveClass(PANEL_MOVING);
  end();
  await Promise.resolve();
  await Promise.resolve();
  expect(next).not.toHaveClass(PANEL_MOVING);
  expect(animate.mock.calls[0][1].easing).toBe("cubic-bezier(.3, .7, .1, 1)");
});

function railWithMarker() {
  const bar = document.createElement("main");
  bar.innerHTML = '<nav><button aria-current="true"></button></nav>';
  const marker = bar.querySelector("button")!;
  let at = { left: 7, top: 40 };
  marker.getBoundingClientRect = () => new DOMRect(at.left, at.top, 30, 28);
  return { root: { current: bar }, moveTo: (next: { left: number; top: number }) => { at = next; } };
}

it.each([
  { axis: "y", to: { left: 7, top: 70 }, transform: "translateY(-30px)" },
  { axis: "x", to: { left: 37, top: 40 }, transform: "translateX(-30px)" },
] as const)("glides the marker along $axis from the old Workspace to the new one", ({ axis, to, transform }) => {
  const { root, moveTo } = railWithMarker();
  const { rerender } = renderHook(({ current }) => useMarkerGlide(root, current, true, 1, false, axis), { initialProps: { current: "Code" } });
  expect(animate).not.toHaveBeenCalled();
  moveTo(to);
  rerender({ current: "Design" });
  expect(animate).toHaveBeenCalledWith([{ transform }, { transform: "none" }], { duration: 140, easing: "cubic-bezier(.3, .7, .1, 1)" });

  vi.stubGlobal("matchMedia", () => ({ matches: true }));
  animate.mockClear();
  moveTo({ left: 7, top: 100 });
  rerender({ current: "Plan" });
  expect(animate).not.toHaveBeenCalled();
});

it.each([
  { side: "bottom", clip: "inset(70% 0 0 0 round var(--panel-r, 16px))" },
  { side: "left", clip: "inset(0 70% 0 0 round var(--panel-r, 16px))" },
  { side: "right", clip: "inset(0 0 0 70% round var(--panel-r, 16px))" },
  { side: null, clip: "inset(0 0 70% 0 round var(--panel-r, 16px))" },
])("shrinks a panel back towards a $side bar", async ({ side, clip }) => {
  const bar = document.createElement("main");
  if (side) bar.dataset.side = side;
  bar.append(panelAt(0));
  await closeIntoCapsule(bar, 1);
  expect(animate.mock.calls[0][0][1].clipPath).toBe(clip);
});

it.each([
  {
    effects: "quiet", axis: "x", to: { left: 37, top: 40 },
    call: [[{ opacity: 0.35 }, { opacity: 1 }], { duration: 120, easing: "linear" }],
  },
  {
    effects: "slide", axis: "y", to: { left: 7, top: 70 },
    call: [[{ transform: "translateY(-30px)" }, { transform: "none" }], { duration: 220, easing: "cubic-bezier(.2, .8, .2, 1)" }],
  },
  {
    effects: "rise", axis: "x", to: { left: 37, top: 40 },
    call: [[{ transform: "translateX(-30px)" }, { transform: "none" }], { duration: 260, easing: "cubic-bezier(.2, .8, .2, 1)" }],
  },
  {
    effects: "spread", axis: "x", to: { left: 37, top: 40 },
    call: [[{ transform: "translateX(-30px)" }, { transform: "none" }], { duration: 280, easing: "cubic-bezier(.34, 1.45, .64, 1)" }],
  },
  {
    effects: "morph", axis: "x", to: { left: 37, top: 40 },
    call: [[{ transform: "translateX(-30px)" }, { transform: "none" }], { duration: 240, easing: "cubic-bezier(.34, 1.45, .64, 1)", pseudoElement: "::after" }],
  },
  {
    effects: "snap", axis: "x", to: { left: 37, top: 40 },
    call: [[{ translate: "-30px 0" }, { translate: "0 0" }], { duration: 165, easing: "cubic-bezier(.2, .8, .2, 1)", pseudoElement: "::before" }],
  },
  {
    effects: "snap", axis: "y", to: { left: 7, top: 70 },
    call: [[{ translate: "0 -30px" }, { translate: "0 0" }], { duration: 165, easing: "cubic-bezier(.2, .8, .2, 1)", pseudoElement: "::before" }],
  },
] as const)("moves the $effects marker its own way, in under 300 ms, and not at all under Reduce motion", ({ effects, axis, to, call }) => {
  const { root, moveTo } = railWithMarker();
  const { rerender } = renderHook(({ current }) => useMarkerGlide(root, current, true, 1.5, true, axis, effects), { initialProps: { current: "Code" } });
  moveTo(to);
  rerender({ current: "Design" });
  expect(animate).toHaveBeenCalledTimes(1);
  expect(animate).toHaveBeenCalledWith(...call);
  expect(call[1].duration).toBeLessThan(300);

  vi.stubGlobal("matchMedia", () => ({ matches: true }));
  animate.mockClear();
  moveTo({ left: 70, top: 100 });
  rerender({ current: "Plan" });
  expect(animate).not.toHaveBeenCalled();
});

it("keeps Nimble's glide and sweep, scaled by the look's speed", () => {
  const { root, moveTo } = railWithMarker();
  const light = document.createElement("span");
  light.className = "bar-sweep";
  light.append(document.createElement("i"));
  root.current.append(light);
  const { rerender } = renderHook(({ current }) => useMarkerGlide(root, current, true, 1.5, true, "x", "nimble"), { initialProps: { current: "Code" } });
  moveTo({ left: 37, top: 40 });
  rerender({ current: "Design" });
  expect(animate).toHaveBeenCalledTimes(2);
  expect(animate.mock.calls[0][1]).toEqual({ duration: 210, easing: "cubic-bezier(.3, .7, .1, 1)" });
});

function haloBar(notched: boolean) {
  const bar = document.createElement("main");
  bar.innerHTML = notched
    ? '<div class="bar-preset-surface"><nav data-half="left"><button></button><button></button></nav><nav data-half="right"><button></button></nav></div>'
    : '<div class="bar-preset-surface"><nav><button></button><button></button><button></button></nav></div>';
  const slots = Array.from(bar.querySelectorAll("button"));
  slots.forEach((slot, index) => { slot.getBoundingClientRect = () => new DOMRect(100 + index * 22 + (notched && index === 2 ? 200 : 0), 6, 22, 28); });
  bar.querySelectorAll("nav").forEach((nav) => { nav.getBoundingClientRect = () => nav.dataset.half === "right" ? new DOMRect(340, 6, 30, 28) : new DOMRect(96, 6, 52, 28); });
  const surface = bar.querySelector<HTMLElement>(".bar-preset-surface")!;
  const make = (index: number) => slots.forEach((slot, at) => { if (at === index) slot.setAttribute("aria-current", "true"); else slot.removeAttribute("aria-current"); });
  return { root: { current: bar }, surface, make };
}

it("stretches Halo's pill to the next slot, its lead first, and turns the rim once", () => {
  const surfaceAnimate = vi.fn();
  const { root, surface, make } = haloBar(false);
  surface.animate = surfaceAnimate;
  make(0);
  const { rerender } = renderHook(({ current }) => useMarkerGlide(root, current, true, 1.5, false, "x", "morph", "stretch"), { initialProps: { current: "1" } });
  make(2);
  rerender({ current: "3" });
  expect(animate).toHaveBeenCalledTimes(1);
  const [frames, timing] = animate.mock.calls[0];
  expect(frames).toEqual([
    { left: "-48px", right: "40px", easing: "cubic-bezier(.23, 1, .32, 1)" },
    { left: "-48px", right: "-4px", offset: 0.42, easing: "cubic-bezier(.05, .9, .1, 1.05)" },
    { left: "-4px", right: "-4px" },
  ]);
  expect(timing).toEqual({ duration: 180, pseudoElement: "::before" });
  expect(surfaceAnimate).toHaveBeenCalledWith([{ "--rim-angle": "45deg" }, { "--rim-angle": "405deg" }], expect.objectContaining({ duration: 320, pseudoElement: "::after" }));

  vi.stubGlobal("matchMedia", () => ({ matches: true }));
  animate.mockClear();
  surfaceAnimate.mockClear();
  make(1);
  rerender({ current: "2" });
  expect(animate).not.toHaveBeenCalled();
  expect(surfaceAnimate).not.toHaveBeenCalled();
});

it("grows Halo's pill out of the camera's edge when the switch crosses the notch", () => {
  const { root, surface, make } = haloBar(true);
  surface.animate = vi.fn();
  make(1);
  const { rerender } = renderHook(({ current }) => useMarkerGlide(root, current, true, 1.5, false, "x", "morph", "stretch"), { initialProps: { current: "2" } });
  make(2);
  rerender({ current: "3" });
  const [frames, timing] = animate.mock.calls[0];
  expect(frames[0]).toEqual({ left: "-4px", right: "26px", opacity: 0 });
  expect(timing).toEqual({ duration: 120, delay: 40, easing: "cubic-bezier(.05, .9, .1, 1.05)", fill: "backwards", pseudoElement: "::before" });
});
