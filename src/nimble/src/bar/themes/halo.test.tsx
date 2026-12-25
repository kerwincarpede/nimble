import { cleanup, render, within } from "@testing-library/react";
import type { ReactNode } from "react";
import { afterEach, describe, expect, it } from "vitest";
import { applyCss } from "../../test/css";
import type { BarShape, BarState } from "../api";
import { BarFace } from "../BarFace";
import { AiUsageReadings } from "../ai-usage/AiUsageWidget";
import { limit, provider, usage } from "../ai-usage/fixtures";
import type { AiBalance } from "../ai-usage/api";
import type { DeviceReading } from "../device/api";
import { DeviceReadings } from "../device/deviceReadings";
import { DeviceReadingsContext } from "../device/useDeviceReading";
import { DEFAULT_PRESET, storedPreset } from "../preset";
import { presetStyle } from "../presetStyle";
import { SampleReadings } from "../SampleReadings";
import type { SystemReading } from "../system/api";
import { SystemReadings } from "../system/SystemWidget";
import palettes from "./palettes.json";
import { THEMES, themeTokens, themeTokensWith } from "./themes";

afterEach(cleanup);

function halo(rows = 6, notch = 0): BarState {
  const shape: BarShape = notch
    ? { side: "top", length: "fit", thickness: notch, margin: 0, radius: 17, align: "centre", finish: "plain", start: ["frontApp", "ai", "workspaces"], centre: [], end: ["cpu", "memory", "battery", "volume", "clock"] }
    : { side: "top", length: "fit", thickness: 34, margin: 8, radius: 17, align: "centre", finish: "plain", start: ["frontApp", "ai"], centre: ["workspaces"], end: ["cpu", "memory", "battery", "volume", "clock"] };
  return {
    revision: 1,
    frontApp: { pid: 7, name: "Ghostty", bundleId: "com.mitchellh.ghostty", icon: null },
    panel: null,
    platform: "macos",
    display: {
      id: "local", notchWidth: notch ? 185 : 0, notchHeight: notch, notchOffset: 0, layout: "capsules", narrow: false, shape,
      widgets: [...shape.start, ...shape.centre, ...shape.end].map((id) => ({ id, enabled: true })),
      preset: { ...storedPreset({ ...DEFAULT_PRESET, cur: "pill", curFill: "accent", effects: "morph" }), skin: "halo" },
    },
    workspaces: {
      managing: true,
      rows: Array.from({ length: rows }, (_, index) => ({
        name: String(index + 1), displayId: index === 3 ? "other" : "local", showing: index === 1 || index === 3, windows: index < 2 || index === 3 ? 2 : 0,
      })),
    },
  };
}

const DEVICE: DeviceReading = {
  revision: 1,
  clock: { time: "9:41", minuteMs: Date.UTC(2026, 5, 9, 9, 41), offsetSeconds: 0, firstWeekday: 1 },
  battery: { percent: 82, power: { kind: "discharging", minutes: 320 } },
  audio: { outputId: 1, name: "Speakers", volume: 45, volumeSettable: true, muted: false, muteSettable: true },
  displayAwake: { sinceMs: Date.UTC(2026, 5, 9, 9, 0), stopChord: null },
};

function Readings({ device = DEVICE, system, ai, children }: { device?: DeviceReading; system?: Partial<SystemReading>; ai?: Parameters<typeof usage>[0]; children: ReactNode }) {
  const readings = new DeviceReadings();
  readings.observe(device);
  return (
    <DeviceReadingsContext.Provider value={readings}>
      <SystemReadings value={{ revision: 1, cpuPercent: 18, cpuHistory: [], memory: { usedBytes: 1, totalBytes: 2, usedPercent: 54 }, detail: null, ...system }}>
        <AiUsageReadings value={usage(ai)}>{children}</AiUsageReadings>
      </SystemReadings>
    </DeviceReadingsContext.Provider>
  );
}

const draw = (state: BarState, readings: Omit<Parameters<typeof Readings>[0], "children"> = {}) =>
  render(<Readings {...readings}><BarFace state={state} /></Readings>).container.querySelector("main")!;

const visibleText = (element: Element) => {
  const copy = element.cloneNode(true) as Element;
  copy.querySelectorAll("[hidden], .visually-hidden").forEach((hidden) => hidden.remove());
  return copy.textContent ?? "";
};

const balance = (id: string, percent: number | null, extra: Partial<AiBalance> = {}): AiBalance =>
  ({ id, provider: id, name: id[0].toUpperCase() + id.slice(1), percent, tone: "ok", stale: false, ageMinutes: 1, limit: "Weekly", ...extra });

describe("Halo", () => {
  it("leaves a 12-hour time room to wrap before its PM down a side", () => {
    const state = halo();
    Object.assign(state.display, { layout: "rail-left", shape: { ...state.display.shape!, side: "left" } });
    const device = { ...DEVICE, clock: { ...DEVICE.clock!, time: "12:31\u202fPM" } };
    const clock = within(draw(state, { device })).getByRole("button", { name: /^Clock: 12:31/ });
    expect(clock.textContent).toBe("12:31 PM");
  });

  it("draws each reading as an icon, the value in its label, title and nowhere in the bar", () => {
    const bar = draw(halo(), { ai: { display: "byProvider", summary: { ...usage().summary, balances: [balance("claude", 58), balance("codex", 81)] } } });
    expect(bar).toHaveAttribute("data-skin", "halo");
    const checks: [RegExp, string][] = [
      [/^CPU: 18%, normal load$/, "cpu"],
      [/^Memory: 54%$/, "memory"],
      [/^Battery: 82%\. On battery/, "battery"],
      [/^Volume: 45%$/, "volume"],
      [/^AI usage: Claude: 58% left \(Weekly\); Codex: 81% left \(Weekly\)$/, "ring"],
    ];
    for (const [name, glyph] of checks) {
      const reading = within(bar).getByRole("button", { name });
      expect(reading).toHaveAttribute("title");
      const icon = reading.querySelector(`.bar-glyph-${glyph}`);
      expect(icon).toHaveClass("bar-state-icon");
      // Panels size their own 13 pt icons with .bar-glyph; sharing it shrank
      // the bar's icons whenever a panel's stylesheet loaded.
      expect(icon).not.toHaveClass("bar-glyph");
      expect(visibleText(reading)).not.toMatch(/\d/);
    }
    expect(within(bar).getByRole("button", { name: "Let the display sleep" }).querySelector(".bar-glyph-cup")).toBeTruthy();
    const clock = within(bar).getByRole("button", { name: /^Clock: 9:41/ });
    expect(visibleText(clock)).toBe("9:41");
    expect(clock.querySelector(".bar-device-date")).toBeNull();
    const app = within(bar).getByRole("group", { name: "Front app" });
    expect(app).toHaveAttribute("title", "Ghostty");
    expect(app.querySelector(".visually-hidden")).toHaveTextContent("Ghostty");
  });

  it("shows only the current Workspace's label, the rest as dots, rings and squares named in full", () => {
    const bar = draw(halo(6));
    const nav = within(bar).getByRole("navigation", { name: "Workspaces" });
    const slots = within(nav).getAllByRole("button");
    expect(slots.map((slot) => slot.getAttribute("aria-label"))).toEqual(["Workspace 1", "Workspace 2", "Workspace 3", "Workspace 4", "Workspace 5", "Workspace 6"]);
    expect(within(nav).getByRole("button", { current: true })).toHaveAccessibleName("Workspace 2");
    expect(within(nav).getByRole("button", { name: "Workspace 4" })).toHaveAccessibleDescription("Showing on another display. 2 windows");
    const removeCss = applyCss("src/bar/bar.css", "src/bar/themes/themes.css");
    try {
      const label = (slot: Element) => getComputedStyle(slot.querySelector("span:not([hidden])")!).display;
      expect(label(slots[1])).not.toBe("none");
      for (const index of [0, 2, 3]) expect(label(slots[index])).toBe("none");
      expect(getComputedStyle(slots[1]).color).toBe("var(--bar-on-accent)");
    } finally {
      removeCss();
    }
  });

  it("splits its Workspaces round the camera, ceil(n/2) to the left, with nothing under the camera", () => {
    for (const [rows, left] of [[5, 3], [6, 3], [1, 1]] as const) {
      const bar = draw(halo(rows, 32));
      expect(bar).toHaveAttribute("data-notch");
      const before = within(bar).getByRole("navigation", { name: "Workspaces, left of the camera" });
      expect(within(before).getAllByRole("button")).toHaveLength(left);
      expect(bar.querySelector(".bar-preset-start")!.lastElementChild).toBe(before);
      const after = within(bar).queryByRole("navigation", { name: "Workspaces, right of the camera" });
      expect(after ? within(after).queryAllByRole("button") : []).toHaveLength(rows - left);
      if (after) expect(bar.querySelector(".bar-preset-end")!.firstElementChild).toBe(after);
      expect(bar.querySelector(".bar-preset-centre")).not.toBeInTheDocument();
      cleanup();
    }
  });

  it("hangs from the camera as a black housing in both appearances, its sides equal", () => {
    const removeCss = applyCss("src/bar/bar.css", "src/bar/themes/themes.css");
    try {
      const bar = draw(halo(6, 32));
      expect(getComputedStyle(bar).getPropertyValue("--halo-material").trim()).toBe("#000");
      const housing = getComputedStyle(bar.querySelector(".bar-preset-surface")!);
      expect([housing.top, housing.height, housing.borderRadius]).toEqual(["0px", "var(--preset-thickness)", "0 0 14px 14px"]);
      expect(housing.gridTemplateColumns).toBe("1fr calc(var(--bar-camera-width) + 12px) 1fr");
      expect(housing.getPropertyValue("--bar-ink").trim()).toBe("var(--theme-dark-ink)");
      cleanup();
      const floating = draw(halo(6));
      const island = getComputedStyle(floating.querySelector(".bar-preset-surface")!);
      expect(island.gridTemplateColumns).toBe("1fr auto 1fr");
      expect(getComputedStyle(floating).getPropertyValue("--halo-material").trim()).toBe("var(--theme-surface)");
      expect(getComputedStyle(floating.querySelector(".halo-fill")!).background).toBe("var(--halo-material)");
    } finally {
      removeCss();
    }
  });

  it("marks every bad state with a red badge, and only those", () => {
    const low: DeviceReading = { ...DEVICE, battery: { percent: 14, power: { kind: "discharging", minutes: 30 } }, audio: null };
    const bar = draw(halo(), {
      device: low,
      system: { cpuPercent: 94, detail: { coreLoad: [], coreCounts: null, memory: null, pressure: "critical", busiestApps: null } },
      ai: { display: "byProvider", providers: [provider({ id: "claude", signIn: true })], summary: { ...usage().summary, balances: [balance("claude", null)] } },
    });
    const badged = (name: RegExp) => within(bar).getByRole("button", { name }).querySelector(".bar-glyph-badge");
    expect(badged(/^Battery: 14%/)).toBeTruthy();
    expect(within(bar).getByRole("button", { name: /^Battery/ }).querySelector("svg")).toHaveAttribute("data-tone", "bad");
    expect(badged(/^CPU: 94%, very high load$/)).toBeTruthy();
    expect(badged(/^Memory: 54%, critical pressure$/)).toBeTruthy();
    expect(badged(/needs sign-in/)).toBeTruthy();
    expect(badged(/^Volume: no sound output$/)).toBeNull();
    expect(within(bar).getByRole("button", { name: /^Volume/ }).querySelector(".bar-glyph-dashed")).toBeTruthy();
  });

  it("shows the lowest balance as one ring, or AI — with no reading", () => {
    const one = draw(halo(), { ai: { display: "lowest", providers: [provider({ limits: [limit({ remaining: 64, pace: 40 })] })] } });
    const reading = within(one).getByRole("button", { name: /^AI usage: 64% left.*lowest balance$/ });
    expect(reading.querySelectorAll(".bar-glyph-ring")).toHaveLength(1);
    expect(reading.querySelector(".bar-glyph-pip")).toBeTruthy();
    expect(visibleText(reading)).toBe("");
    cleanup();
    const none = draw(halo(), { ai: { display: "lowest", summary: { ...usage().summary, percent: null } } });
    expect(within(none).getByRole("button", { name: /^AI usage: no reading/ })).toHaveTextContent("AI —");
  });

  it("keeps Monolith and Ember showing their values", () => {
    for (const skin of ["monolith", "ember"]) {
      const state = halo();
      state.display.preset = { ...state.display.preset!, skin };
      const bar = render(<SampleReadings><BarFace state={state} /></SampleReadings>).container.querySelector("main")!;
      expect(within(bar).getByRole("button", { name: /^CPU/ }).querySelector(".bar-system-value")).toBeTruthy();
      expect(within(bar).getByRole("button", { name: /^Battery/ })).toHaveTextContent("82%");
      expect(bar.querySelector(".bar-state-icon")).toBeNull();
      cleanup();
    }
  });

  it("gives its gradient's second stop to Halo alone, Monolith and Ember keeping one accent", () => {
    expect(themeTokens("halo")["--theme-dark-accent-2"]).toBe("#00ff99");
    expect(themeTokens("halo")["--theme-light-accent-2"]).toBe("#007c53");
    expect(themeTokens("ember")["--theme-dark-accent-2"]).toBe(THEMES.ember.palettes.dark.accent);
    expect(themeTokensWith("monolith", { dark: { accent: "#65e3cb" } })["--theme-dark-accent-2"]).toBe("#65e3cb");
    const frost = palettes.halo.Frost;
    const style = presetStyle({ ...halo().display.preset!, dark: frost.dark, light: frost.light }).style;
    expect([style["--theme-dark-accent"], style["--theme-dark-accent-2"], style["--theme-dark-surface"]]).toEqual(["#8ab4ff", "#c6a8ff", "rgb(14 17 28 / 78%)"]);
    expect(presetStyle(halo().display.preset).data["data-skin"]).toBe("halo");
  });

  it("lists five more palettes, each with a gradient pair", () => {
    expect(Object.keys(palettes.halo)).toEqual(["Orchid", "Dusk", "Frost", "Moss", "Graphite"]);
    for (const palette of Object.values(palettes.halo)) {
      for (const mode of ["dark", "light"] as const) {
        expect(palette[mode].accent).toMatch(/^#[0-9a-f]{6}$/);
        expect(palette[mode].accent2).toMatch(/^#[0-9a-f]{6}$/);
      }
    }
  });
});
