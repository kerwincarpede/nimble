import { cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { applyCss } from "../../test/css";
import { afterNextFrame } from "../../test/frames";
import type { BarShape, BarState, LayoutNotice } from "../api";
import { BarFace } from "../BarFace";
import { DeviceReadings } from "../device/deviceReadings";
import { DeviceReadingsContext } from "../device/useDeviceReading";
import { NetworkReadings } from "../network/NetworkWidget";
import { PanelHero } from "../panels/PanelHero";
import { DEFAULT_PRESET, storedPreset } from "../preset";
import { SampleReadings } from "../SampleReadings";
import { WIDGET_SAMPLES } from "../widgets";

let removeCss = () => {};
beforeEach(() => { removeCss = applyCss("src/bar/bar.css", "src/bar/themes/themes.css", "src/bar/themes/tide.css"); });
afterEach(() => {
  cleanup();
  removeCss();
});

const END = ["cpu", "memory", "battery", "volume", "clock"];
const NAMES = ["Code", "Design", "Notes", "Mail"];

function tide(side: BarShape["side"], { notch = 0, names = NAMES, narrow = false }: { notch?: number; names?: string[]; narrow?: boolean } = {}): BarState {
  const vertical = side === "left" || side === "right";
  const shape: BarShape = {
    side, length: "floating", align: "centre", finish: "plain",
    ...(vertical ? { thickness: 48, margin: 8, radius: 24 } : { thickness: 36, margin: 8, radius: 18 }),
    start: ["frontApp"], centre: ["workspaces"], end: END,
  };
  return {
    revision: 1, platform: "macos", panel: null,
    frontApp: { pid: 7, name: "Ghostty", bundleId: "com.mitchellh.ghostty", icon: null },
    display: {
      id: "local", notchWidth: notch ? 185 : 0, notchHeight: notch, notchOffset: 0, narrow, shape,
      layout: vertical ? (side === "left" ? "rail-left" : "rail-right") : side === "bottom" ? "bottom" : "capsules",
      widgets: [...shape.start, ...shape.centre, ...shape.end].map((id) => ({ id, enabled: true })),
      preset: { ...storedPreset({ ...DEFAULT_PRESET, cur: "pill", curFill: "accent", effects: "rise" }), skin: "tide" },
    },
    workspaces: {
      managing: true,
      rows: names.map((name, index) => ({ name, displayId: index === 3 ? "other" : "local", showing: index === 1 || index === 3, windows: index === 2 ? 0 : 1 })),
    },
  };
}

const draw = (state: BarState) => render(<SampleReadings><BarFace state={state} /></SampleReadings>).container.querySelector("main")!;

type Battery = NonNullable<typeof WIDGET_SAMPLES.device.battery>;

function battery(percent: number, power: Battery["power"]) {
  const readings = new DeviceReadings();
  readings.observe({ ...WIDGET_SAMPLES.device, battery: { ...WIDGET_SAMPLES.device.battery!, percent, power } });
  render(<DeviceReadingsContext.Provider value={readings}><BarFace state={tide("top")} /></DeviceReadingsContext.Provider>);
  const drawn = screen.getByRole("button", { name: /^Battery/ });
  const style = getComputedStyle(drawn);
  return {
    colour: style.getPropertyValue("--alert") || style.getPropertyValue("--reading"),
    ring: drawn.querySelector(".bar-reading-ring-arc")?.getAttribute("stroke-dasharray"),
  };
}

describe("Tide", () => {
  it("fills the current disc in full on the first frame of a switch", () => {
    const current = within(draw(tide("top"))).getByRole("button", { name: "Workspace Design" });
    const motions = [...document.styleSheets].flatMap((sheet) => [...sheet.cssRules])
      .filter((rule): rule is CSSStyleRule => "selectorText" in rule && !/(?<!:not\()\[data-intro\]/.test((rule as CSSStyleRule).selectorText))
      .filter(({ selectorText }) => selectorText.includes('data-skin="tide"') && selectorText.includes("::before") && current.matches(selectorText.split("::before").join("")))
      .flatMap(({ style }) => [style.animation, style.transition])
      .filter((motion) => motion && motion !== "none");
    expect(motions.filter((motion) => !/^transform [^,]*(\([^)]*\))?$/.test(motion))).toEqual([]);
  });

  it.each(["top", "bottom", "left", "right"] as const)("draws one card with everything on it on the %s edge", (side) => {
    const bar = draw(tide(side));
    expect(bar.querySelectorAll(".bar-preset-surface")).toHaveLength(1);
    expect(bar.querySelector(".bar-preset-island, .bar-preset-flank")).toBeNull();
    const card = within(bar.querySelector<HTMLElement>(".bar-preset-surface")!);
    expect(card.getByRole("navigation", { name: "Workspaces" })).toBeInTheDocument();
    for (const name of [/^CPU/, /^Memory/, /^Battery/, /^Volume/, /^Clock/]) expect(card.getByRole("button", { name })).toBeInTheDocument();
  });

  it("parts into two cards beside a camera, with half of the Workspaces on each", () => {
    const bar = draw(tide("top", { notch: 32 }));
    const left = within(bar).getByRole("navigation", { name: "Workspaces, left of the camera" });
    const right = within(bar).getByRole("navigation", { name: "Workspaces, right of the camera" });
    expect([left, right].map((half) => within(half).getAllByRole("button").length)).toEqual([2, 2]);
    const [leftCard, rightCard] = [left, right].map((half) => half.closest<HTMLElement>(".bar-preset-zone")!);
    expect(leftCard).not.toBe(rightCard);
    expect(within(leftCard).getByRole("group", { name: "Front app" })).toBeInTheDocument();
    expect(within(rightCard).getByRole("button", { name: /^Clock/ })).toBeInTheDocument();
  });

  it("shows each Workspace's picture, and its number where a name has none or shares one", () => {
    const shown = (part: Element | null) => part !== null && getComputedStyle(part).display !== "none";
    const faces = () => screen.getAllByRole("button", { name: /^Workspace / })
      .map((slot) => shown(slot.querySelector("svg")) ? "picture" : slot.textContent?.match(/\d$/)?.[0]);
    draw(tide("top"));
    expect(faces()).toEqual(["picture", "picture", "picture", "picture"]);
    cleanup();
    draw(tide("top", { names: ["Code", "Code review", "Notes", "Zebra"] }));
    expect(faces()).toEqual(["1", "2", "picture", "4"]);
  });

  it("rings the battery with its charge, and colours it apart when charging and when low", () => {
    const using = battery(84, { kind: "discharging", minutes: 402 });
    cleanup();
    const charging = battery(84, { kind: "charging", minutes: 48 });
    cleanup();
    const low = battery(9, { kind: "discharging", minutes: 22 });
    expect(new Set([using.colour, charging.colour, low.colour]).size).toBe(3);
    expect([using.ring, charging.ring, low.ring]).toEqual(["84 100", "84 100", "9 100"]);
  });

  it("puts a ring beside the figure at the head of its own panels only", () => {
    const rings = (skin: string) => render(<div data-skin={skin}><PanelHero percent={59} icon={null}>59%</PanelHero></div>)
      .container.querySelectorAll(".bar-hero-ring");
    expect(rings("tide")).toHaveLength(1);
    expect(rings("orchid")).toHaveLength(0);
    expect(screen.getAllByText("59%")).toHaveLength(2);
  });

  it("keeps the count of hidden Workspaces and a failure on its card", () => {
    const crowded = draw(tide("top", { names: Array.from({ length: 12 }, (_, index) => String(index + 1)) }));
    expect(within(crowded).getByRole("button", { name: /more Workspaces$/ })).toHaveTextContent(/^\+\d+$/);
    cleanup();
    render(<SampleReadings><BarFace state={tide("bottom")} failure="Window management is off." /></SampleReadings>);
    expect(screen.getByRole("alert").closest(".bar-preset-surface")).not.toBeNull();
  });

  it.each([
    ["a wide bar", tide("top")],
    ["a narrow bar", tide("top", { narrow: true })],
    ["a card beside a camera", tide("top", { notch: 32 })],
    ["a narrow card beside a camera", tide("top", { notch: 32, narrow: true })],
  ])("says what failed on %s", (_, state) => {
    render(<SampleReadings><BarFace state={state} failure="Window management is off." /></SampleReadings>);
    expect(within(screen.getByRole("alert")).getByText("Window management is off.")).toBeVisible();
  });

  it("keeps every reading in view while an in-bar notice takes the Workspaces' place beside a camera", () => {
    const shown: LayoutNotice = { previous: "tiles", layout: "zones", zoneLayoutName: "Wide left", cycle: ["tiles", "zones"], style: "bar", stayMs: 1500 };
    const { rerender } = render(<SampleReadings><BarFace state={tide("top", { notch: 32 })} notice={{ shown, open: true }} /></SampleReadings>);
    expect(screen.getByRole("img", { name: "Layout: Zones, Wide left" })).toBeInTheDocument();
    for (const name of [/^CPU/, /^Memory/, /^Battery/, /^Volume/, /^Clock/]) expect(screen.getByRole("button", { name })).toBeVisible();
    for (const slot of screen.getAllByRole("button", { name: /^Workspace / })) expect(slot).not.toBeVisible();
    rerender(<SampleReadings><BarFace state={tide("top", { notch: 32 })} /></SampleReadings>);
    for (const slot of screen.getAllByRole("button", { name: /^Workspace / })) expect(slot).toBeVisible();
  });

  describe("when it runs short of room", () => {
    let room = 0;
    const size = (element: HTMLElement) => {
      if (element.matches(".workspace-bar, .bar-preset-surface")) return room;
      if (element.matches(".bar-cap")) return 160;
      if (element.matches(".bar-device-date")) return 50;
      if (element.matches(".bar-system-value, .bar-reading-ring + span")) return 35;
      return 30;
    };
    beforeEach(() => {
      vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockImplementation(function width(this: HTMLElement) { return size(this); });
      vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockImplementation(function height(this: HTMLElement) { return size(this); });
    });
    afterEach(() => vi.restoreAllMocks());

    const FIGURES = { CPU: ".bar-system-value", Memory: ".bar-system-value", Battery: ".bar-reading-ring + span", Volume: ".bar-reading-ring + span" };
    const figures = () => Object.entries(FIGURES).filter(([name, figure]) => {
      const drawn = screen.getByRole("button", { name: new RegExp(`^${name}`) }).querySelector(figure);
      return drawn && getComputedStyle(drawn).visibility !== "hidden";
    }).map(([name]) => name);

    it.each([["top", 900], ["bottom", 900], ["left", 700], ["right", 700]] as const)("keeps every figure on a roomy bar on the %s, and lets them go together on a short one", (side, short) => {
      room = 2000;
      draw(tide(side));
      expect(figures()).toEqual(["CPU", "Memory", "Battery", "Volume"]);
      cleanup();
      room = short;
      draw(tide(side));
      expect(figures()).toEqual([]);
    });

    it("keeps a low battery's figure when the ordinary ones have gone", () => {
      room = 900;
      battery(9, { kind: "discharging", minutes: 22 });
      expect(figures()).toEqual(["Battery"]);
    });

    it("fits the readings again when one arrives late", async () => {
      room = 1200;
      const state = tide("top");
      state.display.shape!.end = ["network", ...END];
      state.display.widgets.push({ id: "network", enabled: true });
      const late = (value: typeof WIDGET_SAMPLES.network) => <SampleReadings><NetworkReadings value={value}><BarFace state={state} /></NetworkReadings></SampleReadings>;
      const { rerender } = render(late({ ...WIDGET_SAMPLES.network, connection: null }));
      expect(figures()).toEqual(["CPU", "Memory", "Battery", "Volume"]);
      rerender(late(WIDGET_SAMPLES.network));
      await afterNextFrame();
      expect(figures()).toEqual([]);
    });

    it("leaves nothing behind for the next theme", () => {
      room = 900;
      const state = tide("top");
      const { container, rerender } = render(<SampleReadings><BarFace state={state} /></SampleReadings>);
      expect(figures()).toEqual([]);
      const preset = { ...state.display.preset!, skin: "folio" as const };
      rerender(<SampleReadings><BarFace state={{ ...state, revision: 2, display: { ...state.display, preset } }} /></SampleReadings>);
      expect(container.querySelector("main")).not.toHaveAttribute("data-gone");
    });
  });
});
