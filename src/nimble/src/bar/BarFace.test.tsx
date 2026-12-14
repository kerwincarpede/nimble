import { mockWindows } from "@tauri-apps/api/mocks";
import { render, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import { applyCss } from "../test/css";
import { mockCommands } from "../test/mockCommands";
import { glassSelector } from "./glass";
import { usage } from "./ai-usage/fixtures";
import type { BarLayout, BarShape, BarState } from "./api";
import { DEFAULT_PRESET, storedPreset, type PresetValues } from "./preset";
import type { Platform } from "../runtime/types";
import { BarFace } from "./BarFace";
import BarWindow from "./BarWindow";
import { SampleReadings } from "./SampleReadings";

const OWNER_WIDGETS = ["cpu", "workspaces", "frontApp", "memory", "ai", "battery", "volume", "clock"];

function ownerState(): BarState {
  return {
    revision: 1,
    frontApp: { pid: 7, name: "Ghostty", bundleId: "com.mitchellh.ghostty", icon: null },
    panel: null,
    display: {
      id: "local",
      notchWidth: 180,
      notchHeight: 32,
      notchOffset: 0,
      layout: "capsules",
      narrow: false,
      widgets: OWNER_WIDGETS.map((id) => ({ id, enabled: true })),
    },
    workspaces: {
      managing: true,
      rows: ["Code", "Design", "Plan", "Chat"].map((name, index) => ({
        name, displayId: "local", focused: index === 0, showing: index === 0, windows: 2,
      })),
    },
  };
}

/** Every element's tag, classes, data attributes, glass and computed motion, one per line. */
function drawing(element: Element, glass: Set<Element>, depth = 0): string {
  const data = Array.from(element.attributes)
    .filter(({ name }) => name.startsWith("data-") || name === "aria-current" || (depth === 0 && name === "style"))
    .map(({ name, value }) => `${name}=${value}`)
    .sort();
  const style = getComputedStyle(element);
  const motion = [style.animation && `animation: ${style.animation}`, style.transition && `transition: ${style.transition}`]
    .filter(Boolean);
  const line = [
    `${"  ".repeat(depth)}${element.tagName.toLowerCase()}${Array.from(element.classList, (name) => `.${name}`).join("")}`,
    ...data.map((attribute) => `[${attribute}]`),
    glass.has(element) ? "{glass}" : "",
    ...motion.map((rule) => `{${rule}}`),
  ].filter(Boolean).join(" ");
  return [line, ...Array.from(element.children, (child) => drawing(child, glass, depth + 1))].join("\n");
}

const capsules = (side: Element) => Array.from(side.querySelectorAll(".bar-cap"), (capsule) =>
  Array.from(capsule.children, (child) => child.getAttribute("aria-label")?.split(":")[0]));

describe("Bar face", () => {
  beforeEach(() => mockWindows("bar-local"));

  it("draws the owner's notched capsules bar in the order the real bar shows it", async () => {
    mockCommands({
      bar_state: ownerState,
      system_reading: () => ({ revision: 1, cpuPercent: 18, cpuHistory: [], detail: null, memory: { usedBytes: 1, totalBytes: 2, usedPercent: 61 } }),
      ai_usage: () => usage(),
      device_reading: () => ({
        revision: 1,
        clock: { time: "9:41", minuteMs: 0, offsetSeconds: 0, firstWeekday: 1 },
        battery: { percent: 82, power: { kind: "discharging", minutes: 300 } },
        audio: { outputId: 1, name: "Speakers", volume: 40, volumeSettable: true, muted: false, muteSettable: true },
        displayAwake: { sinceMs: 0, stopChord: null },
      }),
    });
    render(<BarWindow />);
    const bar = await screen.findByRole("main");
    await screen.findByRole("button", { name: /^CPU: 18%/ });
    await screen.findByRole("button", { name: /^AI usage: 64%/ });
    await screen.findByRole("button", { name: "Let the display sleep" });

    const [leading, nav, trailing] = [
      bar.querySelector(".bar-leading")!,
      screen.getByRole("navigation", { name: "Workspaces" }),
      bar.querySelector(".bar-trailing")!,
    ];
    expect(leading.compareDocumentPosition(nav) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(nav.compareDocumentPosition(trailing) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(capsules(leading)).toEqual([["Front app"], ["AI usage"]]);
    expect(nav).toHaveClass("bar-centre", "bar-split");
    const rows = nav.querySelectorAll(".bar-workspace-row");
    expect(rows).toHaveLength(2);
    expect(within(rows[0] as HTMLElement).getAllByRole("button").length).toBeGreaterThan(0);
    expect(within(rows[1] as HTMLElement).getAllByRole("button").length).toBeGreaterThan(0);
    expect(capsules(trailing)).toEqual([
      ["CPU", "Memory"],
      ["Let the display sleep", "Battery", "Volume"],
      ["Clock"],
    ]);
  });

  it.each([
    ["notched capsules", { layout: "capsules" }],
    ["capsules without a notch", { layout: "capsules", notchWidth: 0, notchHeight: 0 }],
    ["notch tab", { layout: "notch-tab", notchWidth: 0, notchHeight: 0 }],
    ["left rail", { layout: "rail-left", notchWidth: 0, notchHeight: 0 }],
    ["right rail", { layout: "rail-right", notchWidth: 0, notchHeight: 0 }],
    ["full", { layout: "full" }],
    ["bottom", { layout: "bottom", notchWidth: 0, notchHeight: 0 }],
  ] as const)("keeps Nimble's %s markup, motion and glass exactly as it was", (_, change) => {
    const removeCss = applyCss("src/bar/bar.css", "src/bar/motion.css");
    try {
      const state = ownerState();
      const { container } = render(
        <SampleReadings>
          <BarFace state={{ ...state, display: { ...state.display, ...change } }}
            detail={<section className="bar-panel" role="dialog" aria-label="Panel" />} />
        </SampleReadings>,
      );
      const bar = container.querySelector("main")!;
      const glass = new Set(bar.querySelectorAll(glassSelector("glass", "black")));
      expect(drawing(bar, glass)).toMatchSnapshot();
    } finally {
      removeCss();
    }
  });

  it("draws sample readings without asking the backend for anything", () => {
    const calls = mockCommands({});
    render(<SampleReadings><BarFace state={ownerState()} /></SampleReadings>);
    expect(screen.getByRole("button", { name: /^CPU: \d+%$/ })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /^Clock: 9:41/ })).toHaveTextContent("9:41");
    expect(screen.getByRole("button", { name: /^Battery: \d+%/ })).toHaveTextContent(/\d+%/);
    expect(screen.getByRole("button", { name: /^AI usage: / })).toBeInTheDocument();
    expect(calls).toEqual([]);
  });
});

function presetState(
  layout: BarLayout,
  shape: Partial<BarShape> & Pick<BarShape, "side" | "length">,
  look: Partial<PresetValues> = {},
  platform: Platform = "macos",
): BarState {
  const state = ownerState();
  const full: BarShape = {
    thickness: 36, margin: 8, radius: 12, align: "centre", finish: "plain",
    start: ["workspaces", "frontApp"], centre: [], end: ["cpu", "memory", "battery", "volume", "clock"], ...shape,
  };
  const shown = [...full.start, ...full.centre, ...full.end];
  return {
    ...state,
    platform,
    display: {
      ...state.display, layout, notchWidth: 0, notchHeight: 0, shape: full,
      widgets: shown.map((id) => ({ id, enabled: true })),
      preset: storedPreset({ ...DEFAULT_PRESET, ...look }),
    },
  };
}

const drawPreset = (state: BarState) => {
  const { container } = render(<SampleReadings><BarFace state={state} /></SampleReadings>);
  return container.querySelector("main")!;
};

describe("Preset bars", () => {
  it("groups a Strip's readings into capsules that open, settle and divide as Nimble's do", () => {
    const removeCss = applyCss("src/bar/bar.css", "src/bar/motion.css");
    try {
      const bar = drawPreset(presetState("full", { side: "top", length: "full", thickness: 28, margin: 0, radius: 0 }));
      const end = bar.querySelector(".bar-preset-end")!;
      expect(capsules(end)).toEqual([["CPU", "Memory"], ["Battery", "Volume"], ["Clock"]]);
      const start = bar.querySelector(".bar-preset-start")!;
      expect(within(start as HTMLElement).getByRole("navigation", { name: "Workspaces" })).toHaveClass("bar-cap");
      for (const capsule of bar.querySelectorAll(".bar-cap")) {
        expect(getComputedStyle(capsule).animation).toContain("bar-cap-in");
        expect(getComputedStyle(capsule).transition).toContain("transform");
      }
      expect(Array.from(bar.querySelectorAll<HTMLElement>(".bar-cap"), (capsule) => capsule.style.getPropertyValue("--cap-index")))
        .toEqual(["0", "1", "2", "3", "4"]);
    } finally {
      removeCss();
    }
  });
});
