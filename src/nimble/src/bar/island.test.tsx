import { emit } from "@tauri-apps/api/event";
import { mockWindows } from "@tauri-apps/api/mocks";
import { act, configure, fireEvent, getConfig, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { applyCss } from "../test/css";
import { mockCommands } from "../test/mockCommands";
import BarWindow from "./BarWindow";
import { BAR_FOCUS_EVENT, BAR_STATE_EVENT, type BarLayout, type BarPanel, type BarPanelId, type BarShape, type BarState } from "./api";
import type { DeviceReading } from "./device/api";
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

const device: DeviceReading = {
  revision: 1,
  clock: { time: "9:41", minuteMs: Date.UTC(2026, 5, 9, 9, 41), offsetSeconds: 0, firstWeekday: 1 },
  battery: null,
  audio: { outputId: 1, name: "Speakers", volume: 45, volumeSettable: true, muted: false, muteSettable: true },
  displayAwake: null,
};

function halo(side: BarShape["side"] = "top", notch = 0, length: BarShape["length"] = "fit", end = ["cpu", "memory"]): BarState {
  const layout: BarLayout = side === "bottom" ? "bottom" : side === "left" ? "rail-left" : side === "right" ? "rail-right" : "capsules";
  const shape: BarShape = { side, length, thickness: notch || 34, margin: notch ? 0 : 8, radius: 17, align: "centre", finish: "plain", start: ["frontApp"], centre: ["workspaces"], end };
  return {
    revision: 1,
    frontApp: null,
    panel: null,
    platform: "macos",
    display: {
      id: "local", notchWidth: notch ? 185 : 0, notchHeight: notch, notchOffset: 0, layout, narrow: false, shape,
      widgets: ["frontApp", "workspaces", ...end].map((id) => ({ id, enabled: true })),
      preset: { ...storedPreset({ ...DEFAULT_PRESET, cur: "pill", curFill: "accent", effects: "morph" }), skin: "halo" },
    },
    workspaces: { managing: true, rows: [{ name: "1", displayId: "local", showing: true, windows: 2 }, { name: "2", displayId: "local", showing: false, windows: 0 }] },
  };
}

const overview = { displays: [{ id: "local", name: "This display", workspaces: [{ name: "1", showing: true, windows: 2, chord: null }, { name: "2", showing: false, windows: 0, chord: null }] }] };
const panel = (id: BarPanelId, session = 2): BarPanel => ({ id, session, width: 380, height: 540, inset: 24, lastStart: 1100, overview: id === "overview" ? overview : null });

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
    bar_island_draw: () => null,
    bar_panel_closed: () => null,
    bar_switch_workspace: () => null,
    bar_release: () => null,
    system_reading: () => systemReading,
    device_reading: () => device,
    audio_outputs: () => [],
  });
  render(<BarWindow />);
  return calls;
}

describe("Halo's expanding island", () => {
  // These run the island's real motion, a few hundred milliseconds per open
  // or close, which a busy coverage run can stretch past the usual second.
  const timeout = getConfig().asyncUtilTimeout;
  beforeEach(() => {
    mockWindows("bar-local");
    configure({ asyncUtilTimeout: 3000 });
  });
  afterEach(() => {
    vi.restoreAllMocks();
    configure({ asyncUtilTimeout: timeout });
  });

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

  it("keeps a separate panel on a custom Halo bar of three islands, which has no island to grow", async () => {
    const removeCss = applyCss("src/bar/bar.css", "src/bar/panels/panels.css", "src/bar/themes/themes.css", "src/bar/themes/theme-panels.css");
    try {
      mockHalo({ ...halo("top", 0, "islands"), panel: panel("cpu") });
      const dialog = await screen.findByRole("dialog", { name: "CPU" });
      const bar = screen.getByRole("main");
      expect(bar.querySelector(".halo-shape")).toBeNull();
      expect(bar).not.toHaveAttribute("data-island");
      const style = getComputedStyle(dialog);
      expect(style.getPropertyValue("--panel-gap")).toBe("6px");
      expect(style.background).toContain("linear-gradient(var(--p-surface), var(--p-surface)) padding-box");
      expect(style.boxShadow).not.toBe("none");
    } finally {
      removeCss();
    }
  });

  it("plays no separate panel motion on a bottom island under the shipped morph effect", async () => {
    const removeCss = applyCss("src/bar/bar.css", "src/bar/panels/panels.css", "src/bar/themes/themes.css", "src/bar/themes/theme-panels.css", "src/bar/motion.css", "src/bar/effects/nimble.css", "src/bar/effects/quiet.css", "src/bar/effects/slide.css", "src/bar/effects/rise.css", "src/bar/effects/spread.css", "src/bar/effects/morph.css");
    try {
      mockHalo({ ...halo("bottom"), panel: panel("cpu") });
      const dialog = await screen.findByRole("dialog", { name: "CPU" });
      expect(screen.getByRole("main")).toHaveAttribute("data-effects", "morph");
      expect(getComputedStyle(dialog).animationName).toBe("none");
    } finally {
      removeCss();
    }
  });

  it("keeps focus on the reading as its details open, enters them with the inward arrow and hands it back on Escape", async () => {
    const user = userEvent.setup();
    mockHalo(halo("top", 0, "fit", ["cpu", "volume"]));
    const volume = await screen.findByRole("button", { name: /^Volume/ });
    await act(() => emit(BAR_FOCUS_EVENT, "volume"));
    const sound = await screen.findByRole("dialog", { name: "Sound" });
    expect(volume).toHaveFocus();
    await user.keyboard("{ArrowLeft}");
    await screen.findByRole("dialog", { name: "CPU" });
    const cpu = screen.getByRole("button", { name: /^CPU/ });
    expect(cpu).toHaveFocus();
    expect(sound).not.toBeInTheDocument();
    await user.keyboard("{ArrowRight}");
    const back = await screen.findByRole("dialog", { name: "Sound" });
    expect(volume).toHaveFocus();
    await user.keyboard("{ArrowDown}");
    const slider = within(back).getByRole("slider");
    expect(slider).toHaveFocus();
    await user.keyboard("{ArrowLeft}");
    expect(screen.getByRole("dialog", { name: "Sound" })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(volume).toHaveFocus();
  });

  it("shrinks back and lets the window shrink once its details close on their own", async () => {
    const user = userEvent.setup();
    const calls = mockHalo(halo());
    await user.click(await screen.findByRole("button", { name: /^CPU/ }));
    await screen.findByRole("dialog", { name: "CPU" });
    await act(() => emit(BAR_STATE_EVENT, { ...halo(), revision: 50, panel: null }));
    await waitFor(() => expect(calls).toContainEqual({ cmd: "bar_panel_closed", payload: { session: 2 } }));
  });

  it("closes through the island on a Workspace choice", async () => {
    const user = userEvent.setup();
    const calls = mockHalo({ ...halo(), panel: panel("overview", 60) });
    const chooser = await screen.findByRole("dialog", { name: "Workspaces overview" });
    const close = vi.spyOn(islandOf(chooser)!, "close");
    await user.click(within(chooser).getByRole("button", { name: "2" }));
    await waitFor(() => expect(calls).toContainEqual({ cmd: "bar_switch_workspace", payload: { workspace: "2" } }));
    expect(close).toHaveBeenCalled();
    const order = calls.map(({ cmd }) => cmd).filter((cmd) => cmd === "bar_panel_close" || cmd === "bar_switch_workspace");
    expect(order.slice(-2)).toEqual(["bar_panel_close", "bar_switch_workspace"]);
  });

  it("asks the window to grow at once and to shrink only once the morph has settled, each measurement numbered", async () => {
    const tall = vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockImplementation(function (this: HTMLElement) {
      return this.classList.contains("bar-panel-body") ? 700 : 0;
    });
    vi.stubGlobal("ResizeObserver", class { observe() {} unobserve() {} disconnect() {} });
    try {
      const calls = mockHalo(halo());
      fireEvent.click(await screen.findByRole("button", { name: /^CPU/ }));
      await screen.findByRole("dialog", { name: "CPU" });
      await waitFor(() => expect(calls.some(({ cmd, payload }) => cmd === "bar_panel_fit" && (payload as { phase?: string }).phase === "settled")).toBe(true));
      const fits = calls.filter(({ cmd }) => cmd === "bar_panel_fit").map(({ payload }) => payload as { phase: string; seq: number; height: number });
      expect(fits[0]).toMatchObject({ phase: "grow", height: 701 });
      expect(fits[fits.length - 1]).toMatchObject({ phase: "settled", height: 701 });
      expect(fits.map(({ seq }) => seq)).toEqual([...fits.map(({ seq }) => seq)].sort((a, b) => a - b));
    } finally {
      tall.mockRestore();
      vi.unstubAllGlobals();
    }
  });

  it.each([
    ["CPU", "cpu", ".bar-system-cpu", 110, 100],
    ["Memory", "memory", ".bar-system-memory", 600, 410],
    ["Sound", "volume", ".bar-device-volume", 1050, 720],
  ] as const)("opens %s details under its reading, kept within the bar, not in the bar's middle", async (name, id, reading, at, start) => {
    const box = (element: HTMLElement) => element.classList.contains("bar-preset-surface") ? { left: 100, width: 1000 }
      : element.classList.contains("bar-panel") ? { left: 0, width: 380 } : { left: 0, width: 0 };
    const left = vi.spyOn(HTMLElement.prototype, "offsetLeft", "get").mockImplementation(function (this: HTMLElement) { return box(this).left; });
    const width = vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockImplementation(function (this: HTMLElement) { return box(this).width; });
    const rect = vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
      if (this.classList.contains("bar-preset-surface")) return new DOMRect(100, 0, 1000, 34);
      return this.matches(reading) ? new DOMRect(at - 10, 0, 20, 34) : new DOMRect();
    });
    try {
      const calls = mockHalo({ ...halo("top", 0, "fit", ["cpu", "memory", "volume"]), panel: { ...panel(id), lastStart: 1500 } });
      const dialog = await screen.findByRole("dialog", { name });
      expect(dialog.style.getPropertyValue("--panel-start")).toBe(`${start}px`);
      expect(calls).toContainEqual({ cmd: "bar_panel_place", payload: { session: 2, start } });
    } finally {
      left.mockRestore();
      width.mockRestore();
      rect.mockRestore();
    }
  });

  it("centres short details under their reading on a side island from their measured height, not the room they were given", async () => {
    const box = (element: HTMLElement) => element.classList.contains("bar-preset-surface") ? { top: 245, height: 360 }
      : element.classList.contains("bar-panel") ? { top: 0, height: 245 } : { top: 0, height: 0 };
    const top = vi.spyOn(HTMLElement.prototype, "offsetTop", "get").mockImplementation(function (this: HTMLElement) { return box(this).top; });
    const height = vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockImplementation(function (this: HTMLElement) { return box(this).height; });
    const rect = vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
      if (this.classList.contains("bar-preset-surface")) return new DOMRect(0, 245, 34, 360);
      return this.matches(".bar-device-volume") ? new DOMRect(0, 415, 34, 20) : new DOMRect();
    });
    try {
      const calls = mockHalo({ ...halo("left"), panel: { ...panel("volume"), height: 640, inset: 0, lastStart: 186 } });
      const dialog = await screen.findByRole("dialog", { name: "Sound" });
      expect(dialog.style.getPropertyValue("--panel-start")).toBe("302.5px");
      expect(calls).toContainEqual({ cmd: "bar_panel_place", payload: { session: 2, start: 302.5 } });
    } finally {
      top.mockRestore();
      height.mockRestore();
      rect.mockRestore();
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
    <main class="workspace-bar" data-side="${side}" style="--motion-speed: 1.5; --preset-radius: 17px">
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
  const reports: [number, number[][]][] = [];
  return { bar, parts, host, reports, island: new Island(bar, parts, (session, rects) => reports.push([session, rects])) };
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
    island.present(host, 1);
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
    island.present(host, 1);
    vi.advanceTimersByTime(400);
    island.leave(host);
    const next = host.cloneNode(true) as HTMLElement;
    host.after(next);
    sized(next, { left: 533, top: 42, width: 312, height: 360 });
    island.present(next, 2);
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
    island.present(host, 1);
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
    island.present(host, 1);
    vi.advanceTimersByTime(ISLAND_MS.open + 32);
    expect(depth(parts)).not.toBe(300);
    vi.advanceTimersByTime(ISLAND_MS.open + 32);
    expect(depth(parts)).toBe(300);
    island.detach();

    window.matchMedia = (query: string) => ({ matches: query.includes("reduce"), media: query }) as MediaQueryList;
    try {
      const still = drawn();
      still.island.present(still.host, 1);
      expect(depth(still.parts)).toBe(300);
      void still.island.close();
      expect(depth(still.parts)).toBe(0);
    } finally {
      delete (window as Partial<Window>).matchMedia;
    }
  });

  it("draws the same rounded row before the first open as after a close", () => {
    const { parts, host, island } = drawn();
    island.refresh();
    const first = parts.fill.style.clipPath;
    expect(first).toContain("C");
    expect(first).not.toMatch(/L0 34 /);
    island.present(host, 1);
    vi.advanceTimersByTime(400);
    void island.close();
    vi.advanceTimersByTime(600);
    expect(parts.fill.style.clipPath).toBe(first);
  });

  it("ignores a size change while it closes, during the fade and during the shrink", async () => {
    const { parts, host, island } = drawn();
    island.present(host, 1);
    vi.advanceTimersByTime(400);
    let closed: boolean | null = null;
    void island.close().then((done) => { closed = done; });
    sized(host, { left: 499, top: 42, width: 380, height: 330 });
    island.present(host, 1);
    vi.advanceTimersByTime(ISLAND_MS.closeDelay + ISLAND_MS.close / 2);
    expect(depth(parts)).toBeLessThan(300);
    island.present(host, 1);
    vi.advanceTimersByTime(ISLAND_MS.close);
    await vi.waitFor(() => expect(closed).toBe(true));
    expect(depth(parts)).toBe(0);
  });

  it("lets only new details interrupt a close, and says the close did not finish", async () => {
    const { parts, host, island } = drawn();
    island.present(host, 1);
    vi.advanceTimersByTime(400);
    let closed: boolean | null = null;
    void island.close().then((done) => { closed = done; });
    vi.advanceTimersByTime(ISLAND_MS.closeDelay + 60);
    const next = host.cloneNode(true) as HTMLElement;
    host.after(next);
    sized(next, { left: 533, top: 42, width: 312, height: 360 });
    island.present(next, 2);
    await vi.waitFor(() => expect(closed).toBe(false));
    vi.advanceTimersByTime(400);
    expect(depth(parts)).toBe(360);
    expect(island.open).toBe(true);
  });

  it("tells the window only what it draws: the body and its fillets, padded while it moves", () => {
    const { host, island, reports } = drawn();
    island.present(host, 7);
    const [session, moving] = reports[0];
    expect(session).toBe(7);
    expect(moving.some(([x, y, width, height]) => x < 499 && y === 42 && width > 380 && height > 300)).toBe(true);
    vi.advanceTimersByTime(400);
    const settled = reports[reports.length - 1][1];
    expect(settled).toEqual([[499, 42, 380, 300], [485, 42, 408, 14]]);
  });

  it("fades out the outgoing content only from how far it had faded in, clipped to the shape", () => {
    const animate = vi.fn(() => ({ finished: new Promise(() => {}), cancel: () => {} }) as unknown as Animation);
    Element.prototype.animate = animate;
    try {
      const { bar, host, island } = drawn();
      island.present(host, 1);
      const content = host.querySelector<HTMLElement>(".bar-panel-body")!;
      content.style.opacity = "0";
      island.leave(host);
      expect(bar.querySelector(".halo-ghost")).toBeNull();
      island.present(host, 1);
      content.style.opacity = "0.53";
      island.leave(host);
      const ghost = bar.querySelector<HTMLElement>(".halo-ghost")!;
      expect(ghost.querySelector<HTMLElement>(".bar-panel-body")!.style.opacity).toBe("0.53");
      expect(ghost.style.clipPath).toMatch(/^path\("M/);
      expect(ghost).toHaveAttribute("aria-hidden", "true");
    } finally {
      delete (Element.prototype as Partial<Element>).animate;
    }
  });

  it("keeps the fading details clipped to the shape through a switch, measured from where they sit", () => {
    Element.prototype.animate = () => ({ finished: new Promise(() => {}), cancel: () => {} }) as unknown as Animation;
    try {
      const { bar, host, island } = drawn();
      const copy = host.cloneNode.bind(host);
      const next = copy(true) as HTMLElement;
      const sits = { left: 499, top: 42, asked: 0 };
      host.cloneNode = (deep?: boolean) => {
        const ghost = copy(deep) as HTMLElement;
        Object.defineProperty(ghost, "offsetLeft", { configurable: true, get: () => { sits.asked += 1; return sits.left; } });
        Object.defineProperty(ghost, "offsetTop", { configurable: true, get: () => sits.top });
        return ghost;
      };
      island.present(host, 1);
      vi.advanceTimersByTime(400);
      host.querySelector<HTMLElement>(".bar-panel-body")!.style.opacity = "1";
      island.leave(host);
      const ghost = bar.querySelector<HTMLElement>(".halo-ghost")!;
      const clips = [ghost.style.clipPath];

      host.after(next);
      sized(next, { left: 533, top: 42, width: 312, height: 360 });
      island.present(next, 2);
      const asked = sits.asked;
      vi.advanceTimersByTime(48);
      clips.push(ghost.style.clipPath);
      vi.advanceTimersByTime(16);
      clips.push(ghost.style.clipPath);
      const askedWhileMoving = sits.asked - asked;

      sits.left = 480;
      sits.top = 50;
      sized(next, { left: 533, top: 42, width: 312, height: 380 });
      island.present(next, 2);
      vi.advanceTimersByTime(16);
      clips.push(ghost.style.clipPath);
      const row = "M-82 -34 L462 -34 C471.39 -34 479 -26.39 479 -17 L479 -17 C479 -7.61 471.39 0 462 0";
      const back = "C-91.39 0 -99 -7.61 -99 -17 L-99 -17 C-99 -26.39 -91.39 -34 -82 -34 Z";
      expect(clips).toEqual([
        `path("${row} L394 0 C386.27 0 380 6.27 380 14 L380 278 C380 290.15 370.15 300 358 300 L22 300 C9.85 300 0 290.15 0 278 L0 14 C0 6.27 -6.27 0 -14 0 L-82 0 ${back}")`,
        `path("${row} L369.54 0 C361.81 0 355.54 6.27 355.54 14 L355.54 321.16 C355.54 333.31 345.69 343.16 333.54 343.16 L46.46 343.16 C34.31 343.16 24.46 333.31 24.46 321.16 L24.46 14 C24.46 6.27 18.19 0 10.46 0 L-82 0 ${back}")`,
        `path("${row} L365.7 0 C357.97 0 351.7 6.27 351.7 14 L351.7 327.94 C351.7 340.09 341.85 349.94 329.7 349.94 L50.3 349.94 C38.15 349.94 28.3 340.09 28.3 327.94 L28.3 14 C28.3 6.27 22.03 0 14.3 0 L-82 0 ${back}")`,
        "path(\"M-63 -42 L481 -42 C490.39 -42 498 -34.39 498 -25 L498 -25 C498 -15.61 490.39 -8 481 -8 L382.43 -8 C374.7 -8 368.43 -1.73 368.43 6 L368.43 331.91 C368.43 344.06 358.58 353.91 346.43 353.91 L71.57 353.91 C59.42 353.91 49.57 344.06 49.57 331.91 L49.57 6 C49.57 -1.73 43.3 -8 35.57 -8 L-63 -8 C-72.39 -8 -80 -15.61 -80 -25 L-80 -25 C-80 -34.39 -72.39 -42 -63 -42 Z\")",
      ]);
      expect(askedWhileMoving).toBe(0);
    } finally {
      delete (Element.prototype as Partial<Element>).animate;
    }
  });

  it("reads the row's style and the bar's once each to switch details, and none while it moves", () => {
    const asked: string[] = [];
    window.matchMedia = (query: string) => {
      asked.push(query);
      return { matches: false, media: query, addEventListener: () => {}, removeEventListener: () => {} } as unknown as MediaQueryList;
    };
    try {
      const { bar, parts, host, island } = drawn();
      bar.querySelector<HTMLElement>(".bar-preset-surface")!.style.borderTopLeftRadius = "17px";
      island.present(host, 1);
      vi.advanceTimersByTime(400);
      const next = host.cloneNode(true) as HTMLElement;
      host.after(next);
      sized(next, { left: 533, top: 42, width: 312, height: 360 });
      const read = vi.spyOn(window, "getComputedStyle");
      island.present(next, 2);
      expect(read.mock.calls.map(([element]) => element)).toEqual([bar.querySelector(".bar-preset-surface"), bar]);
      vi.advanceTimersByTime(400);
      expect(depth(parts)).toBe(360);
      expect(read).toHaveBeenCalledTimes(2);
      expect(asked).toEqual(["(prefers-reduced-motion: reduce)"]);
    } finally {
      delete (window as Partial<Window>).matchMedia;
    }
  });

  it("turns the rim at the motion speed and stops every motion when reduced motion turns on", () => {
    const listeners: (() => void)[] = [];
    let reduce = false;
    window.matchMedia = (query: string) => ({
      get matches() { return query.includes("reduce") && reduce; },
      media: query,
      addEventListener: (_: string, listener: () => void) => listeners.push(listener),
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
    try {
      const { bar, parts, host, island } = drawn();
      bar.style.setProperty("--motion-speed", "3");
      island.refresh();
      island.turnRim();
      vi.advanceTimersByTime(ISLAND_MS.turn + 32);
      const turning = parts.gradient.getAttribute("x1");
      vi.advanceTimersByTime(32);
      expect(parts.gradient.getAttribute("x1")).not.toBe(turning);
      island.present(host, 1);
      vi.advanceTimersByTime(80);
      expect(depth(parts)).toBeLessThan(300);
      reduce = true;
      for (const listener of listeners) listener();
      expect(depth(parts)).toBe(300);
    } finally {
      delete (window as Partial<Window>).matchMedia;
    }
  });
});
