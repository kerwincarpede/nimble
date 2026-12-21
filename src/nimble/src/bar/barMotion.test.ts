import { renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { closeIntoCapsule, LEAVING, movePanelFromLast, PANEL_MOVING, QUICK_SWITCH_MS, rememberPanel, useWorkspaceSwitch } from "./barMotion";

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

describe("switching Workspaces", () => {
  let now = 0;
  beforeEach(() => {
    now = 10_000;
    vi.spyOn(performance, "now").mockImplementation(() => now);
    animate.mockImplementation(() => ({ finished: new Promise(() => {}) }));
  });
  afterEach(() => {
    document.body.replaceChildren();
    vi.restoreAllMocks();
  });

  function workspaceBar(names = ["1", "2", "3"]) {
    const bar = document.createElement("main");
    const surface = document.createElement("div");
    surface.className = "bar-preset-surface";
    const nav = document.createElement("nav");
    const light = document.createElement("span");
    light.className = "bar-sweep";
    light.append(document.createElement("i"));
    const slots = names.map((name, index) => {
      const slot = document.createElement("button");
      slot.innerHTML = `<span id="about-${name}" hidden>1 window</span><span>${name}</span>`;
      slot.getBoundingClientRect = () => new DOMRect(100 + index * 30, 4, 26, 22);
      return slot;
    });
    nav.append(...slots);
    surface.append(nav);
    bar.append(surface, light);
    document.body.append(bar);
    const show = (name: string) => slots.forEach((slot, index) => {
      slot.toggleAttribute("data-panel-trigger", names[index] === name);
      if (names[index] === name) slot.setAttribute("aria-current", "true");
      else slot.removeAttribute("aria-current");
    });
    const copies = () => Array.from(bar.querySelectorAll<HTMLElement>(`.${LEAVING}`));
    const animated = (element: Element) => animate.mock.calls.filter((_, index) => animate.mock.contexts[index] === element);
    return { root: { current: bar }, surface, nav, light: light.firstElementChild!, slots, show, copies, animated };
  }

  function switching(look: { sweep?: boolean; rim?: boolean } = {}) {
    const bar = workspaceBar();
    bar.show("1");
    const { rerender } = renderHook(({ current }) => useWorkspaceSwitch(bar.root, current, { enabled: true, speed: 1.5, ...look }), { initialProps: { current: "1" } });
    const to = (name: string, after = 1000) => {
      now += after;
      bar.show(name);
      rerender({ current: name });
    };
    return { ...bar, to };
  }

  it("fills the new slot at once and fades a copy of the old highlight out in 80 ms", () => {
    const { slots, nav, to, copies, animated } = switching();
    expect(animate).not.toHaveBeenCalled();
    to("3");
    expect(animated(slots[2])).toEqual([]);
    expect(copies()).toHaveLength(1);
    const [copy] = copies();
    expect(copy.parentElement).toBe(nav);
    expect(copy).toHaveTextContent("1");
    expect(copy).toHaveAttribute("aria-current", "true");
    expect(copy.style.width).toBe("26px");
    expect(animated(copy)).toEqual([[[{ opacity: 1 }, { opacity: 0 }], { duration: 80, easing: "linear", fill: "forwards" }]]);
  });

  it("keeps the fading copy away from the pointer, the keyboard and screen readers", () => {
    const { to, copies } = switching();
    to("2");
    const [copy] = copies();
    expect(copy).toHaveAttribute("aria-hidden", "true");
    expect(copy).toHaveAttribute("inert");
    expect(copy).not.toHaveAttribute("data-panel-trigger");
    expect(copy.querySelector("[id]")).toBeNull();
    expect(copy.style.pointerEvents).toBe("none");
  });

  it("removes the copy once it has faded", async () => {
    let end = () => {};
    animate.mockImplementation(() => ({ finished: new Promise<void>((resolve) => { end = resolve; }) }));
    const { to, copies } = switching();
    to("2");
    end();
    await Promise.resolve();
    await Promise.resolve();
    expect(copies()).toEqual([]);
  });

  it("jumps without any motion while switching quickly, and moves again after a rest", () => {
    const { to, copies } = switching({ sweep: true, rim: true });
    to("2");
    expect(copies()).toHaveLength(1);
    animate.mockClear();
    to("3", QUICK_SWITCH_MS - 1);
    expect(copies()).toEqual([]);
    to("1", QUICK_SWITCH_MS - 1);
    expect(copies()).toEqual([]);
    expect(animate).not.toHaveBeenCalled();
    to("2", QUICK_SWITCH_MS);
    expect(copies()).toHaveLength(1);
  });

  it("switches with no motion at all under Reduce motion", () => {
    vi.stubGlobal("matchMedia", () => ({ matches: true }));
    const { to, copies } = switching({ sweep: true, rim: true });
    to("2");
    expect(copies()).toEqual([]);
    expect(animate).not.toHaveBeenCalled();
  });

  it("runs the notch light the way the switch went, at the look's speed", () => {
    const { to, light, animated } = switching({ sweep: true });
    to("3");
    const [[frames, timing]] = animated(light);
    expect(frames[0]).toEqual({ transform: "translateX(-100%)", opacity: 0 });
    expect(timing).toEqual({ duration: 360, easing: "cubic-bezier(.3, .7, .1, 1)" });
    to("1");
    expect(animated(light)[1][0][0]).toEqual({ transform: "translateX(250%)", opacity: 0 });
  });

  it("turns Halo's rim once per switch", () => {
    const { to, surface, animated } = switching({ rim: true });
    to("2");
    expect(animated(surface)).toEqual([[[{ "--rim-angle": "45deg" }, { "--rim-angle": "405deg" }], expect.objectContaining({ duration: 320, pseudoElement: "::after" })]]);
  });

  it("finishes a slot's colour change at once but lets its press spring back", () => {
    const transition = (transitionProperty: string) => Object.assign(new (class CSSTransition {})(), { transitionProperty, finish: vi.fn() });
    const colour = transition("background-color");
    const press = transition("transform");
    const { slots, to } = switching();
    for (const slot of slots) slot.getAnimations = () => [colour, press] as unknown as Animation[];
    to("2");
    expect(colour.finish).toHaveBeenCalledTimes(2);
    expect(press.finish).not.toHaveBeenCalled();
  });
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
