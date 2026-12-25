import { emit } from "@tauri-apps/api/event";
import { mockWindows } from "@tauri-apps/api/mocks";
import { act, cleanup, render, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { BAR_STATE_EVENT, type BarShape, type BarState } from "../src/bar/api";
import BarWindow from "../src/bar/BarWindow";
import { hoverPanel } from "../src/bar/hover";
import { Island } from "../src/bar/island";
import { islandPath } from "../src/bar/notchPath";
import { DEFAULT_PRESET, storedPreset } from "../src/bar/preset";
import { mockCommands } from "../src/test/mockCommands";
import { barState, deviceReading, systemReading } from "./fixtures";

function mockBar() {
  mockWindows("bar-main");
  mockCommands({
    bar_state: () => barState(),
    system_reading: () => systemReading,
    device_reading: () => deviceReading,
  });
}

const mount = async () => { await act(async () => { render(<BarWindow />); }); };
const unmount = async () => { await act(async () => { cleanup(); }); };
const current = () => screen.getAllByRole("button", { current: true }).map((button) => button.getAttribute("aria-label"));

test("Workspace bar render", async ({ bench }) => {
  mockBar();
  await mount();
  expect(screen.getAllByRole("button", { description: /100 windows$/ })).toHaveLength(2);
  expect(screen.getByRole("group", { name: "Front app" })).toHaveTextContent("Editor");
  for (const name of ["CPU: 18%", "Memory: 50%", /^Battery: 82%/, "Volume: 45%", /^Clock: 10:42/]) {
    expect(screen.getByRole("button", { name })).toBeInTheDocument();
  }
  await unmount();

  await bench("bar/200", { beforeEach: mockBar, afterEach: unmount }, mount).run();
});

test("Workspace bar follows a Workspace switch", async ({ bench }) => {
  mockBar();
  await mount();
  let revision = 1;
  // Each run switches to Workspace 2 and back, as a person flicking between two.
  const switchAndBack = async () => {
    for (const focused of [1, 0]) {
      revision += 1;
      await act(() => emit(BAR_STATE_EVENT, barState(revision, focused)));
    }
  };
  revision += 1;
  await act(() => emit(BAR_STATE_EVENT, barState(revision, 1)));
  expect(current()).toContain("Workspace Workspace 2");
  expect(current()).not.toContain("Workspace Workspace 1");
  await switchAndBack();
  expect(current()).toContain("Workspace Workspace 1");

  try {
    await bench("bar/workspace-switch", switchAndBack).run();
  } finally {
    await unmount();
  }
});

/** A Rail preset down the main display's left side: capsule groups in its zones, and a marker that glides. */
function railState(revision = 1, focused = 0): BarState {
  const state = barState(revision, focused);
  const shape: BarShape = {
    side: "left", length: "full", thickness: 44, margin: 0, radius: 0, align: "centre", finish: "plain",
    start: ["workspaces"], centre: ["frontApp"], end: ["cpu", "memory", "battery", "volume", "clock"],
  };
  return {
    ...state,
    display: {
      ...state.display, layout: "rail-left", notchWidth: 0, notchHeight: 0, shape,
      widgets: [...shape.start, ...shape.centre, ...shape.end].map((id) => ({ id, enabled: true })),
      preset: storedPreset({ ...DEFAULT_PRESET, tint: 0.96, size: 12 }),
    },
  };
}

function mockRail() {
  mockWindows("bar-main");
  mockCommands({
    bar_state: () => railState(),
    system_reading: () => systemReading,
    device_reading: () => deviceReading,
  });
}

// jsdom has no Web Animations or layout, so the glide measures the marker and
// finds nothing to animate; the cost measured is the hook's, not the browser's.
const animate = () => ({ finished: Promise.resolve(), cancel() {} }) as unknown as Animation;

test("Rail preset render", async ({ bench }) => {
  mockRail();
  await mount();
  expect(document.querySelectorAll(".bar-preset .bar-cap").length).toBeGreaterThan(3);
  expect(screen.getByRole("button", { name: "CPU: 18%" }).closest(".bar-cap")).toContainElement(screen.getByRole("button", { name: "Memory: 50%" }));
  await unmount();

  await bench("bar/preset-200", { beforeEach: mockRail, afterEach: unmount }, mount).run();
});

test("Rail preset glides its marker through a Workspace switch", async ({ bench }) => {
  const original = Element.prototype.animate;
  Element.prototype.animate = animate;
  mockRail();
  await mount();
  let revision = 1;
  const switchAndBack = async () => {
    for (const focused of [1, 0]) {
      revision += 1;
      await act(() => emit(BAR_STATE_EVENT, railState(revision, focused)));
    }
  };
  await switchAndBack();
  expect(current()).toContain("Workspace Workspace 1");

  try {
    await bench("bar/preset-switch", switchAndBack).run();
  } finally {
    Element.prototype.animate = original;
    await unmount();
  }
});

/** A Pill at the top of the main display: one fitted surface that reports where it is drawn, and a dot that slides. */
function pillState(revision = 1, focused = 0): BarState {
  const state = barState(revision, focused);
  const shape: BarShape = {
    side: "top", length: "fit", thickness: 32, margin: 6, radius: 16, align: "centre", finish: "plain",
    start: [], centre: ["workspaces", "clock", "ai"], end: [],
  };
  return {
    ...state,
    display: {
      ...state.display, layout: "capsules", notchWidth: 0, notchHeight: 0, shape,
      widgets: shape.centre.map((id) => ({ id, enabled: true })),
      preset: storedPreset({ ...DEFAULT_PRESET, ink: "light", tint: 0.76, cur: "dot", weight: 600, effects: "morph" }),
    },
  };
}

function mockPill() {
  mockWindows("bar-main");
  mockCommands({
    bar_state: () => pillState(),
    bar_parts_place: () => null,
    system_reading: () => systemReading,
    device_reading: () => deviceReading,
  });
}

test("Pill preset render", async ({ bench }) => {
  mockPill();
  await mount();
  expect(document.querySelector(".bar-preset[data-length='fit'][data-effects='morph']")).not.toBeNull();
  await unmount();

  await bench("bar/pill-200", { beforeEach: mockPill, afterEach: unmount }, mount).run();
});

test("Pill preset slides its dot through a Workspace switch", async ({ bench }) => {
  const original = Element.prototype.animate;
  Element.prototype.animate = animate;
  mockPill();
  await mount();
  let revision = 1;
  const switchAndBack = async () => {
    for (const focused of [1, 0]) {
      revision += 1;
      await act(() => emit(BAR_STATE_EVENT, pillState(revision, focused)));
    }
  };
  await switchAndBack();
  expect(current()).toContain("Workspace Workspace 1");

  try {
    await bench("bar/pill-switch", switchAndBack).run();
  } finally {
    Element.prototype.animate = original;
    await unmount();
  }
});

/** A theme that fits itself to the room on each side, at the top of a display with a camera. */
function fittedState(skin: "ember" | "folio" | "tide" | "transit", revision = 1, focused = 0): BarState {
  const state = barState(revision, focused);
  const shape: BarShape = {
    side: "top", length: "full", thickness: 32, margin: 0, radius: 0, align: "centre", finish: "plain",
    start: ["frontApp"], centre: ["workspaces"], end: ["cpu", "memory", "battery", "volume", "clock"],
  };
  return {
    ...state,
    display: {
      ...state.display, layout: "capsules", notchWidth: 185, notchHeight: 32, shape,
      widgets: [...shape.start, ...shape.centre, ...shape.end].map((id) => ({ id, enabled: true })),
      preset: { ...storedPreset({ ...DEFAULT_PRESET, cur: "pill", curFill: "accent", effects: "quiet" }), skin },
    },
  };
}

function mockFitted(skin: "ember" | "folio" | "tide" | "transit") {
  mockWindows("bar-main");
  mockCommands({
    bar_state: () => fittedState(skin),
    system_reading: () => systemReading,
    device_reading: () => deviceReading,
  });
}

// jsdom has no layout, so every width is given; the cost measured is reading them and choosing what fits.
test("Folio fits its Workspace names through a Workspace switch", async ({ bench }) => {
  const sizes = Object.getOwnPropertyDescriptor(HTMLElement.prototype, "offsetWidth")!;
  Object.defineProperty(HTMLElement.prototype, "offsetWidth", { configurable: true, get() { return this.classList.contains("bar-preset-zone") ? 660 : 40; } });
  mockFitted("folio");
  await mount();
  let revision = 1;
  const switchAndBack = async () => {
    for (const focused of [1, 0]) {
      revision += 1;
      await act(() => emit(BAR_STATE_EVENT, fittedState("folio", revision, focused)));
    }
  };
  await switchAndBack();
  expect(current()).toContain("Workspace Workspace 1");
  expect(document.querySelector("[data-names]")).toHaveAttribute("data-names", "all");

  try {
    await bench("bar/folio-switch", switchAndBack).run();
  } finally {
    Object.defineProperty(HTMLElement.prototype, "offsetWidth", sizes);
    await unmount();
  }
});

test("Tide fits its readings through a Workspace switch", async ({ bench }) => {
  const sizes = Object.getOwnPropertyDescriptor(HTMLElement.prototype, "offsetWidth")!;
  Object.defineProperty(HTMLElement.prototype, "offsetWidth", { configurable: true, get() { return this.classList.contains("bar-preset-surface") ? 400 : 40; } });
  mockFitted("tide");
  await mount();
  let revision = 1;
  const switchAndBack = async () => {
    for (const focused of [1, 0]) {
      revision += 1;
      await act(() => emit(BAR_STATE_EVENT, fittedState("tide", revision, focused)));
    }
  };
  await switchAndBack();
  expect(current()).toContain("Workspace Workspace 1");
  expect(document.querySelector("[data-gone]")).toHaveAttribute("data-gone", expect.stringContaining("figures"));

  try {
    await bench("bar/tide-switch", switchAndBack).run();
  } finally {
    Object.defineProperty(HTMLElement.prototype, "offsetWidth", sizes);
    await unmount();
  }
});

test("Transit fits its readings through a Workspace switch", async ({ bench }) => {
  const sizes = Object.getOwnPropertyDescriptor(HTMLElement.prototype, "offsetWidth")!;
  Object.defineProperty(HTMLElement.prototype, "offsetWidth", { configurable: true, get() { return this.classList.contains("bar-preset-zone") ? 460 : this.classList.contains("bar-cap") ? 300 : 40; } });
  mockFitted("transit");
  await mount();
  let revision = 1;
  const switchAndBack = async () => {
    for (const focused of [1, 0]) {
      revision += 1;
      await act(() => emit(BAR_STATE_EVENT, fittedState("transit", revision, focused)));
    }
  };
  await switchAndBack();
  expect(current()).toContain("Workspace Workspace 1");
  expect(document.querySelector("[data-gave]")).not.toBeNull();

  try {
    await bench("bar/transit-switch", switchAndBack).run();
  } finally {
    Object.defineProperty(HTMLElement.prototype, "offsetWidth", sizes);
    await unmount();
  }
});

test("Ember fits a crowded bar beside the camera through a Workspace switch", async ({ bench }) => {
  const sizes = Object.getOwnPropertyDescriptor(HTMLElement.prototype, "offsetWidth")!;
  Object.defineProperty(HTMLElement.prototype, "offsetWidth", {
    configurable: true,
    get(this: HTMLElement) {
      if (this.matches(".workspace-bar")) return 445;
      if (this.matches(".bar-preset-flank, .bar-preset-zone")) return 130;
      if (this.matches(".bar-preset-workspaces")) return 30 * this.querySelectorAll(".bar-slot").length;
      return this.matches(".bar-cap") ? 30 * this.childElementCount : 30;
    },
  });
  mockFitted("ember");
  await mount();
  let revision = 1;
  const switchAndBack = async () => {
    for (const focused of [1, 0]) {
      revision += 1;
      await act(() => emit(BAR_STATE_EVENT, fittedState("ember", revision, focused)));
    }
  };
  await switchAndBack();
  expect(current()).toContain("Workspace Workspace 1");
  expect(document.querySelector("[data-without]")).toBeInTheDocument();

  try {
    await bench("bar/flank-switch", switchAndBack).run();
  } finally {
    Object.defineProperty(HTMLElement.prototype, "offsetWidth", sizes);
    await unmount();
  }
});

test("Workspace bar finds the reading nearest the pointer in a capsule", async ({ bench }) => {
  const capsule = document.createElement("div");
  capsule.className = "bar-cap";
  for (const [index, kind] of ["cpu", "memory"].entries()) {
    const button = document.createElement("button");
    button.className = `bar-system-${kind}`;
    button.dataset.panelTrigger = "";
    const bounds = new DOMRect(index * 60, 4, 56, 22);
    button.getBoundingClientRect = () => bounds;
    capsule.append(button);
  }
  expect(hoverPanel(capsule, 62, 2)?.id).toBe("memory");
  await bench("bar/capsule-hover", () => { hoverPanel(capsule, 62, 2); }).run();
});

test("Halo's island draws one frame of its morph", async ({ bench }) => {
  const row = { side: "top" as const, start: 467, end: 1045, edge: 0, thickness: 32, radius: 0, flare: 10 };
  const corners = { row: 14, open: 24, fillet: 14 };
  let depth = 0;
  expect(islandPath(row, { start: 556, end: 956, depth: 300 }, corners, true).fill).toMatch(/^M0 0 /);
  await bench("bar/island-frame", () => {
    depth = (depth + 7) % 540;
    islandPath(row, { start: 556, end: 956, depth }, corners, true);
  }).run();
});

function mockIsland() {
  document.body.innerHTML = `
    <main class="workspace-bar" data-side="top" style="--preset-radius: 17px">
      <div class="halo-reach" hidden></div>
      <div class="halo-shape"><i class="halo-shade"></i><i class="halo-shade" hidden></i><div class="halo-fill"></div>
        <svg><linearGradient></linearGradient><path></path></svg></div>
      <div class="bar-preset-surface"></div>
      <section class="bar-panel"><div class="bar-panel-body"></div></section>
      <section class="bar-panel"><div class="bar-panel-body"></div></section>
    </main>`;
  const bar = document.querySelector<HTMLElement>("main")!;
  const sized = (element: Element, box: Record<string, number>) => {
    for (const [key, value] of Object.entries(box)) Object.defineProperty(element, key, { configurable: true, get: () => value });
  };
  sized(bar.querySelector(".bar-preset-surface")!, { offsetLeft: 400, offsetTop: 8, offsetWidth: 578, offsetHeight: 34 });
  const [cpu, clock] = bar.querySelectorAll<HTMLElement>(".bar-panel");
  sized(cpu, { offsetLeft: 499, offsetTop: 42, offsetWidth: 380, offsetHeight: 540 });
  sized(clock, { offsetLeft: 533, offsetTop: 42, offsetWidth: 312, offsetHeight: 360 });
  const shades = bar.querySelectorAll<HTMLElement>(".halo-shade");
  const draw = () => new Island(bar, {
    shape: bar.querySelector(".halo-shape")!, fill: bar.querySelector(".halo-fill")!, rim: bar.querySelector("path")!,
    gradient: bar.querySelector("linearGradient")!, row: shades[0], body: shades[1], reach: bar.querySelector(".halo-reach")!,
  });
  return { bar, cpu, clock, sized, draw };
}

test("Halo's island writes one frame of its morph to the page", async ({ bench }) => {
  const { bar, cpu, clock, draw } = mockIsland();
  const original = window.matchMedia;
  window.matchMedia = (query: string) => ({ matches: query.includes("reduce"), media: query }) as MediaQueryList;
  const island = draw();
  let session = 0;
  island.present(cpu, ++session);
  expect(bar.querySelector<HTMLElement>(".halo-fill")!.style.clipPath).toMatch(/^path\(/);
  await bench("bar/island-dom-frame", () => {
    island.present(session % 2 ? clock : cpu, ++session);
  }).run();
  island.detach();
  window.matchMedia = original;
  document.body.innerHTML = "";
});

test("Halo's island draws one frame of a switch while the last details fade out", async ({ bench }) => {
  const { bar, cpu, clock, sized, draw } = mockIsland();
  const copy = cpu.cloneNode.bind(cpu);
  cpu.cloneNode = (deep?: boolean) => {
    const ghost = copy(deep) as HTMLElement;
    sized(ghost, { offsetLeft: 499, offsetTop: 42 });
    return ghost;
  };
  cpu.querySelector<HTMLElement>(".bar-panel-body")!.style.opacity = "1";
  const frames = { request: window.requestAnimationFrame, cancel: window.cancelAnimationFrame };
  let step: FrameRequestCallback = () => {};
  window.requestAnimationFrame = (callback) => { step = callback; return 1; };
  window.cancelAnimationFrame = () => {};
  Element.prototype.animate = () => ({ finished: new Promise(() => {}), cancel: () => {} }) as unknown as Animation;
  const island = draw();
  island.present(cpu, 1);
  step(performance.now() + 1000);
  island.leave(cpu);
  const started = performance.now();
  island.present(clock, 2);
  const ghost = bar.querySelector<HTMLElement>(".halo-ghost")!;
  step(started + 110);
  expect(ghost.style.clipPath).toMatch(/^path\("M-82 -34 L462 -34 /);
  expect(Number.parseFloat(bar.querySelector<HTMLElement>(".halo-shape")!.style.height)).toBeGreaterThan(34 + 360);
  let elapsed = 0;
  await bench("bar/island-ghost-frame", () => {
    elapsed = (elapsed + 7) % 200;
    step(started + elapsed);
  }).run();
  island.detach();
  delete (Element.prototype as Partial<Element>).animate;
  window.requestAnimationFrame = frames.request;
  window.cancelAnimationFrame = frames.cancel;
  document.body.innerHTML = "";
});
