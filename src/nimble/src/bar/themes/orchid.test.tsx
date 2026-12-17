import { act, cleanup, render, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { applyCss } from "../../test/css";
import type { BarShape, BarState } from "../api";
import { BarFace } from "../BarFace";
import { DeviceReadings } from "../device/deviceReadings";
import { DeviceReadingsContext } from "../device/useDeviceReading";
import { DEFAULT_PRESET, storedPreset } from "../preset";
import { SampleReadings } from "../SampleReadings";

afterEach(cleanup);

const END = ["cpu", "memory", "battery", "volume"];

function orchid(side: BarShape["side"], notch = 0): BarState {
  const vertical = side === "left" || side === "right";
  const shape: BarShape = {
    side, length: "islands", align: "centre", finish: "plain",
    ...(notch ? { thickness: 30, margin: 4, radius: 15 } : vertical ? { thickness: 46, margin: 10, radius: 18 } : { thickness: 34, margin: 10, radius: 17 }),
    start: ["workspaces", "frontApp"], centre: notch ? [] : ["clock"], end: notch ? ["clock", ...END] : END,
  };
  return {
    revision: 1, platform: "macos", panel: null,
    frontApp: { pid: 7, name: "Ghostty", bundleId: "com.mitchellh.ghostty", icon: null },
    display: {
      id: "local", notchWidth: notch ? 185 : 0, notchHeight: notch, notchOffset: 0, narrow: false, shape,
      layout: vertical ? (side === "left" ? "rail-left" : "rail-right") : side === "bottom" ? "bottom" : "capsules",
      widgets: [...shape.start, ...shape.centre, ...shape.end].map((id) => ({ id, enabled: true })),
      preset: { ...storedPreset({ ...DEFAULT_PRESET, cur: "pill", curFill: "accent", effects: "spread" }), skin: "orchid" },
    },
    workspaces: {
      managing: true,
      rows: Array.from({ length: 4 }, (_, index) => ({
        name: String(index + 1), displayId: "local", focused: index === 1, showing: index === 1, windows: 1,
      })),
    },
  };
}

const draw = (state: BarState) => render(<SampleReadings><BarFace state={state} /></SampleReadings>).container.querySelector("main")!;
const islands = (bar: Element) => [...bar.querySelectorAll<HTMLElement>(".bar-preset-island")].filter((island) => island.textContent);
const zones = (bar: Element) => islands(bar).map((island) => island.dataset.zone);

describe("Orchid", () => {
  it.each(["top", "bottom", "left", "right"] as const)("draws three islands and no bar surface on the %s edge", (side) => {
    const bar = draw(orchid(side));
    expect(zones(bar)).toEqual(["start", "centre", "end"]);
    expect(bar.querySelector(".bar-preset-surface, .bar-preset-flank")).toBeNull();
    const [start, centre, end] = islands(bar);
    expect(within(start).getByRole("navigation", { name: "Workspaces" })).toBeInTheDocument();
    expect(within(centre).getByRole("button", { name: /^Clock/ })).toBeInTheDocument();
    for (const name of [/^CPU/, /^Memory/, /^Battery/, /^Volume/]) expect(within(end).getByRole("button", { name })).toBeInTheDocument();
  });

  it("keeps its islands either side of a camera, the Workspaces next to it", () => {
    const bar = draw(orchid("top", 32));
    expect(zones(bar)).toEqual(["start", "camera-left", "camera-right", "centre", "end"]);
    const [left, right] = bar.querySelectorAll<HTMLElement>(".bar-preset-flank");
    expect(within(left).getByRole("navigation", { name: "Workspaces, left of the camera" })).toBeInTheDocument();
    expect(within(right).getByRole("navigation", { name: "Workspaces, right of the camera" })).toBeInTheDocument();
    expect(within(right).getByRole("button", { name: /^Clock/ })).toBeInTheDocument();
  });

  it("fills only the current Workspace with the accent", () => {
    const removeCss = applyCss("src/bar/bar.css", "src/bar/themes/themes.css", "src/bar/themes/orchid.css");
    try {
      const nav = within(draw(orchid("top"))).getByRole("navigation", { name: "Workspaces" });
      const filled = within(nav).getAllByRole("button").filter((slot) => {
        const style = getComputedStyle(slot);
        return (style.background || style.backgroundColor).includes("var(--bar-accent)");
      });
      expect(filled).toEqual([within(nav).getByRole("button", { current: true })]);
    } finally {
      removeCss();
    }
  });

  it("gives a failure beside the camera the room of its neighbours' figures, but never a low battery's", () => {
    const removeCss = applyCss("src/bar/bar.css", "src/bar/themes/themes.css", "src/bar/themes/orchid.css");
    try {
      const { container, rerender } = render(<SampleReadings><BarFace state={orchid("top", 32)} /></SampleReadings>);
      const shown = (name: RegExp, figure: string) => getComputedStyle(within(container).getByRole("button", { name }).querySelector(figure)!).display !== "none";
      expect([shown(/^CPU/, ".bar-system-value"), shown(/^Volume/, ":scope > span")]).toEqual([true, true]);
      rerender(<SampleReadings><BarFace state={orchid("top", 32)} failure="Window management is off." /></SampleReadings>);
      expect(within(container).getByRole("alert")).toHaveTextContent("Window management is off.");
      expect([shown(/^CPU/, ".bar-system-value"), shown(/^Volume/, ":scope > span")]).toEqual([false, false]);
      const battery = within(container).getByRole("button", { name: /^Battery/ });
      battery.dataset.power = "low";
      expect(shown(/^Battery/, ":scope > span")).toBe(true);
    } finally {
      removeCss();
    }
  });

  it("draws the clock's island only once there is a time to show", async () => {
    const removeCss = applyCss("src/bar/bar.css", "src/bar/themes/orchid.css");
    const readings = new DeviceReadings();
    try {
      const { container } = render(<DeviceReadingsContext.Provider value={readings}><BarFace state={orchid("top")} /></DeviceReadingsContext.Provider>);
      const shown = () => [...container.querySelectorAll<HTMLElement>(".bar-preset-island")]
        .filter((island) => getComputedStyle(island).display !== "none").map((island) => island.dataset.zone);
      expect(shown()).toEqual(["start", "end"]);
      act(() => { readings.observe({ revision: 1, clock: { time: "10:42", minuteMs: 0, offsetSeconds: 0, firstWeekday: 1 }, battery: null, audio: null, displayAwake: null }); });
      await waitFor(() => expect(shown()).toEqual(["start", "centre", "end"]));
    } finally {
      removeCss();
    }
  });
});
