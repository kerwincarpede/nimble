import { emit } from "@tauri-apps/api/event";
import { mockWindows } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { applyCss } from "../test/css";
import { mockCommands } from "../test/mockCommands";
import BarWindow from "./BarWindow";
import { BAR_STATE_EVENT, type BarLayout, type BarPanel, type BarPanelId, type BarShape, type BarState } from "./api";
import { Island, ISLAND_MS, islandOf, type IslandParts } from "./island";
import { DEFAULT_PRESET, storedPreset } from "./preset";
import type { SystemReading } from "./system/api";

const systemReading = {
  revision: 1,
  cpuPercent: 18,
  cpuHistory: [15, 18],
  detail: null,
  memory: { usedBytes: 20_940_000_000, totalBytes: 32 * 1024 ** 3, usedPercent: 61 },
} satisfies SystemReading;

function halo(side: BarShape["side"] = "top", notch = 0): BarState {
  const layout: BarLayout = side === "bottom" ? "bottom" : side === "left" ? "rail-left" : side === "right" ? "rail-right" : "capsules";
  const shape: BarShape = { side, length: "fit", thickness: notch || 34, margin: notch ? 0 : 8, radius: 17, align: "centre", finish: "plain", start: ["frontApp"], centre: ["workspaces"], end: ["cpu", "memory"] };
  return {
    revision: 1,
    frontApp: null,
    panel: null,
    platform: "macos",
    display: {
      id: "local", notchWidth: notch ? 185 : 0, notchHeight: notch, notchOffset: 0, layout, narrow: false, shape,
      widgets: ["frontApp", "workspaces", "cpu", "memory"].map((id) => ({ id, enabled: true })),
      preset: { ...storedPreset({ ...DEFAULT_PRESET, cur: "pill", curFill: "accent", effects: "morph" }), skin: "halo" },
    },
    workspaces: { managing: true, rows: [{ name: "1", displayId: "local", focused: true, showing: true, windows: 2 }] },
  };
}

const panel = (id: BarPanelId, session = 2): BarPanel => ({ id, session, width: 380, height: 540, inset: 24, lastStart: 1100, overview: null });

function mockHalo(state: BarState) {
  let revision = state.revision;
  let session = 1;
  const push = (next: BarPanel | null) => emit(BAR_STATE_EVENT, { ...state, revision: ++revision, panel: next });
  const calls = mockCommands({
    bar_state: () => state,
    bar_panel_open: async ({ id }: { id: BarPanelId }) => { await push(panel(id, ++session)); return null; },
    bar_panel_close: async () => { await push(null); return null; },
    bar_panel_pin: () => null,
    bar_panel_fit: () => null,
    bar_panel_place: () => null,
    bar_parts_place: () => null,
    bar_glass_update: () => null,
    system_reading: () => systemReading,
  });
  render(<BarWindow />);
  return calls;
}

describe("Halo's expanding island", () => {
  beforeEach(() => mockWindows("bar-local"));
  afterEach(() => vi.restoreAllMocks());

  it("draws the island behind a clear row, black at the camera and glass elsewhere", async () => {
    const removeCss = applyCss("src/bar/bar.css", "src/bar/themes/themes.css");
    try {
      mockHalo(halo("top", 32));
      const bar = await screen.findByRole("main");
      const shape = bar.querySelector(".halo-shape")!;
      expect(shape).toHaveAttribute("aria-hidden", "true");
      expect(shape.nextElementSibling).toHaveClass("bar-preset-surface");
      const surface = getComputedStyle(bar.querySelector(".bar-preset-surface")!);
      expect([surface.backgroundColor, surface.boxShadow]).toEqual(["rgba(0, 0, 0, 0)", "none"]);
      const housing = getComputedStyle(bar);
      expect(["--halo-material", "--halo-tint", "--halo-base", "--halo-rim-open"].map((name) => housing.getPropertyValue(name).trim())).toEqual(["#000", "#000", "#000", "0"]);
      expect(islandOf(bar)).toBeInstanceOf(Island);
    } finally {
      removeCss();
    }
  });

  it.each(["top", "bottom", "left", "right"] as const)("opens %s details inside the island, with no border, gap, shadow or panel motion, over an opaque base", async (side) => {
    const removeCss = applyCss("src/bar/bar.css", "src/bar/panels/panels.css", "src/bar/themes/themes.css", "src/bar/themes/theme-panels.css");
    try {
      mockHalo({ ...halo(side), panel: panel("cpu") });
      const dialog = getComputedStyle(await screen.findByRole("dialog", { name: "CPU" }));
      expect(dialog.getPropertyValue("--panel-gap")).toBe("0px");
      expect([dialog.borderTopWidth || dialog.borderWidth, dialog.boxShadow, dialog.animationName]).toEqual(["0px", "none", "none"]);
      expect(dialog.backgroundColor === "" || dialog.backgroundColor === "rgba(0, 0, 0, 0)" || dialog.background === "none").toBe(true);
      const bar = screen.getByRole("main");
      const solid = getComputedStyle(bar.querySelector(".halo-solid")!);
      expect(solid.background).toBe("linear-gradient(var(--halo-tint), var(--halo-tint)), var(--halo-base)");
      expect(getComputedStyle(bar).getPropertyValue("--halo-base").trim()).toBe("#0b0d13");
    } finally {
      removeCss();
    }
  });

  it("keeps the dark tokens for the housing's details in light", async () => {
    const removeCss = applyCss("src/bar/panels/panels.css", "src/bar/themes/theme-panels.css");
    try {
      mockHalo({ ...halo("top", 32), panel: panel("cpu") });
      const dialog = getComputedStyle(await screen.findByRole("dialog", { name: "CPU" }));
      expect(dialog.getPropertyValue("--p-ink").trim()).toBe("var(--theme-dark-ink)");
      expect(dialog.getPropertyValue("--p-surface").trim()).toBe("#000");
    } finally {
      removeCss();
    }
  });

  it("opens on hover, stays open over the island's details, closes on leaving, and pins on a click", async () => {
    const user = userEvent.setup();
    const calls = mockHalo(halo());
    const cpu = await screen.findByRole("button", { name: /^CPU/ });
    fireEvent.pointerMove(cpu);
    const dialog = await screen.findByRole("dialog", { name: "CPU" });
    expect(calls).toContainEqual({ cmd: "bar_panel_open", payload: { id: "cpu", hover: true } });
    fireEvent.pointerMove(screen.getByRole("main").querySelector(".halo-fill")!);
    fireEvent.pointerMove(dialog);
    await new Promise((resolve) => setTimeout(resolve, 400));
    expect(screen.getByRole("dialog", { name: "CPU" })).toBeInTheDocument();
    fireEvent.pointerMove(screen.getByRole("main"));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());

    fireEvent.pointerMove(cpu);
    await screen.findByRole("dialog", { name: "CPU" });
    await user.click(cpu);
    expect(calls.filter(({ cmd }) => cmd === "bar_panel_pin")).toHaveLength(1);
    fireEvent.pointerMove(screen.getByRole("main"));
    await new Promise((resolve) => setTimeout(resolve, 400));
    expect(screen.getByRole("dialog", { name: "CPU" })).toBeInTheDocument();
  });

  it("closes on Escape, hands focus back to its reading and switches with the arrows", async () => {
    const user = userEvent.setup();
    const calls = mockHalo(halo());
    const cpu = await screen.findByRole("button", { name: /^CPU/ });
    await user.click(cpu);
    await screen.findByRole("dialog", { name: "CPU" });
    act(() => cpu.focus());
    await user.keyboard("{ArrowRight}");
    await screen.findByRole("dialog", { name: "Memory" });
    expect(calls).toContainEqual({ cmd: "bar_panel_open", payload: { id: "memory" } });
    const memory = screen.getByRole("button", { name: /^Memory/ });
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(memory).toHaveFocus();
  });

  it("closes through the island, not the capsule motion, and lets the window shrink only after the shape has closed", async () => {
    const animate = vi.fn(() => ({ finished: Promise.resolve(), cancel: () => {}, onfinish: null }) as unknown as Animation);
    Element.prototype.animate = animate;
    try {
      const calls = mockHalo(halo());
      const cpu = await screen.findByRole("button", { name: /^CPU/ });
      fireEvent.click(cpu);
      const dialog = await screen.findByRole("dialog", { name: "CPU" });
      const close = vi.spyOn(islandOf(dialog)!, "close");
      fireEvent.click(cpu);
      expect(close).toHaveBeenCalled();
      expect(calls.some(({ cmd }) => cmd === "bar_panel_close")).toBe(false);
      await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
      const moved = animate.mock.calls.filter((call) => (call as unknown[])[0] && JSON.stringify((call as unknown[])[0]).includes("clipPath"));
      expect(moved).toEqual([]);
    } finally {
      delete (Element.prototype as Partial<Element>).animate;
    }
  });
});

function sized(element: HTMLElement, box: { left: number; top: number; width: number; height: number }) {
  for (const [key, value] of Object.entries({ offsetLeft: box.left, offsetTop: box.top, offsetWidth: box.width, offsetHeight: box.height })) {
    Object.defineProperty(element, key, { configurable: true, get: () => value });
  }
}

function drawn(side: "top" | "bottom" = "top") {
  document.body.innerHTML = `
    <main class="workspace-bar" data-side="${side}" style="--motion-speed: 1.5">
      <div class="halo-reach" hidden></div>
      <div class="halo-shape"><i class="halo-shade"></i><i class="halo-shade" hidden></i><div class="halo-fill"></div>
        <svg><linearGradient></linearGradient><path></path></svg></div>
      <div class="bar-preset-surface" style="border-radius: 17px"></div>
      <section class="bar-panel"><div class="bar-panel-body"></div></section>
    </main>`;
  const bar = document.querySelector<HTMLElement>("main")!;
  const shades = bar.querySelectorAll<HTMLElement>(".halo-shade");
  const parts: IslandParts = {
    shape: bar.querySelector(".halo-shape")!, fill: bar.querySelector(".halo-fill")!,
    rim: bar.querySelector("path")!, gradient: bar.querySelector("linearGradient")!,
    row: shades[0], body: shades[1], reach: bar.querySelector(".halo-reach")!,
  };
  sized(bar.querySelector(".bar-preset-surface")!, { left: 400, top: 8, width: 578, height: 34 });
  const host = bar.querySelector<HTMLElement>(".bar-panel")!;
  sized(host, { left: 499, top: 42, width: 380, height: 300 });
  return { bar, parts, host, island: new Island(bar, parts) };
}

describe("The island's morph", () => {
  beforeEach(() => vi.useFakeTimers({ toFake: ["setTimeout", "requestAnimationFrame", "cancelAnimationFrame", "performance"] }));
  afterEach(() => {
    vi.useRealTimers();
    document.body.innerHTML = "";
  });

  const depth = (parts: IslandParts) => Number.parseFloat(parts.shape.style.height) - 34;

  it("grows round the details over 240 ms with a slight overshoot, turning solid before the content shows", () => {
    const { parts, host, island } = drawn();
    island.present(host);
    expect(depth(parts)).toBe(0);
    vi.advanceTimersByTime(ISLAND_MS.open * 0.3 + 16);
    expect(Number(parts.shape.style.getPropertyValue("--island-open"))).toBe(1);
    const sizes: number[] = [];
    for (let at = 0; at < ISLAND_MS.open; at += 16) {
      vi.advanceTimersByTime(16);
      sizes.push(depth(parts));
    }
    expect(Math.max(...sizes)).toBeGreaterThan(300);
    expect(Math.max(...sizes)).toBeLessThan(310);
    expect(depth(parts)).toBe(300);
    expect(parts.fill.style.clipPath).toMatch(/^path\("M/);
  });

  it("switches without closing in between, and settles once the morph ends", async () => {
    const { parts, host, island } = drawn();
    island.present(host);
    vi.advanceTimersByTime(400);
    island.leave(host);
    const next = host.cloneNode(true) as HTMLElement;
    host.after(next);
    sized(next, { left: 533, top: 42, width: 312, height: 360 });
    island.present(next);
    let settled = false;
    void island.settled().then(() => { settled = true; });
    for (let at = 0; at < ISLAND_MS.switch; at += 16) {
      vi.advanceTimersByTime(16);
      expect(depth(parts)).toBeGreaterThanOrEqual(300);
    }
    vi.advanceTimersByTime(32);
    await Promise.resolve();
    expect(settled).toBe(true);
    expect(depth(parts)).toBe(360);
  });

  it("closes after the content's fade and resolves only once the shape is shut", async () => {
    const { parts, host, island } = drawn();
    island.present(host);
    vi.advanceTimersByTime(400);
    let closed = false;
    void island.close().then(() => { closed = true; });
    vi.advanceTimersByTime(ISLAND_MS.closeDelay);
    expect(depth(parts)).toBe(300);
    vi.advanceTimersByTime(ISLAND_MS.close / 2);
    expect(closed).toBe(false);
    vi.advanceTimersByTime(ISLAND_MS.close);
    await vi.waitFor(() => expect(closed).toBe(true));
    expect(depth(parts)).toBe(0);
    expect(island.open).toBe(false);
  });

  it("follows the motion speed, and reduced motion sets every pose at once", () => {
    const { bar, parts, host, island } = drawn("bottom");
    bar.style.setProperty("--motion-speed", "3");
    island.present(host);
    vi.advanceTimersByTime(ISLAND_MS.open + 32);
    expect(depth(parts)).not.toBe(300);
    vi.advanceTimersByTime(ISLAND_MS.open + 32);
    expect(depth(parts)).toBe(300);
    island.detach();

    window.matchMedia = (query: string) => ({ matches: query.includes("reduce"), media: query }) as MediaQueryList;
    try {
      const still = drawn();
      still.island.present(still.host);
      expect(depth(still.parts)).toBe(300);
      void still.island.close();
      expect(depth(still.parts)).toBe(0);
    } finally {
      delete (window as Partial<Window>).matchMedia;
    }
  });
});
