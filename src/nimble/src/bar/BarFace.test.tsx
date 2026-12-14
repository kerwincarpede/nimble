import { mockWindows } from "@tauri-apps/api/mocks";
import { cleanup, render, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import { applyCss } from "../test/css";
import { BAR_MOTION_CSS } from "../test/barCss";
import { mockCommands } from "../test/mockCommands";
import { glassSelector } from "./glass";
import { usage } from "./ai-usage/fixtures";
import type { BarLayout, BarShape, BarState } from "./api";
import type { BenchNotchState } from "./bench/useBenchNotch";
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
    const removeCss = applyCss("src/bar/bar.css", ...BAR_MOTION_CSS);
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
  it.each([
    ["a Card at the top", "capsules", { side: "top", length: "floating" }, true],
    ["a Strip at the top", "full", { side: "top", length: "full", thickness: 28, margin: 0, radius: 0 }, true],
    ["Islands", "capsules", { side: "top", length: "islands", thickness: 34, radius: 17 }, true],
    ["a Pill at the bottom", "bottom", { side: "bottom", length: "fit" }, true],
    ["a Rail", "rail-left", { side: "left", length: "full", thickness: 44, margin: 0, radius: 0 }, false],
  ] as const)("shows a running Bench's progress on %s only where Nimble's bar would", (_, layout, shape, shows) => {
    const bench: BenchNotchState = {
      shown: {
        id: 1, sequence: 1, profileId: "dev", profileName: "Dev", mode: "activate", state: "running",
        settled: 1, total: 3, failed: 0, unplaced: 0, unavailable: 0, layoutIssue: false, durationMs: 900,
      },
      open: false, fastFlash: 0, nodeRef: { current: null },
      onPointerEnter: () => {}, onPointerLeave: () => {}, onFocus: () => {}, onBlur: () => {}, closeNow: () => {},
    };
    const { container } = render(<SampleReadings><BarFace state={presetState(layout, shape)} bench={bench} /></SampleReadings>);
    const progress = within(container).queryByRole("status", { name: /^Dev: / });
    if (shows) expect(progress).toBeInTheDocument();
    else expect(progress).not.toBeInTheDocument();
  });

  it("groups a Strip's readings into capsules that open, settle and divide as Nimble's do", () => {
    const removeCss = applyCss("src/bar/bar.css", ...BAR_MOTION_CSS);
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

  it.each([
    ["Rail", "rail-left", { side: "left", length: "full", thickness: 44, margin: 0, radius: 0 }, {}, "var(--bar-ink)"],
    ["Strip", "bottom", { side: "bottom", length: "full", thickness: 28, margin: 0, radius: 0 }, {}, "var(--bar-ink)"],
    ["Islands", "capsules", { side: "top", length: "islands", thickness: 34, radius: 17 }, { curFill: "accent" }, "var(--bar-accent)"],
    ["an ink-filled island", "capsules", { side: "top", length: "islands", thickness: 34, radius: 17 }, {}, "var(--bar-ink)"],
    ["an accent-filled Strip", "full", { side: "top", length: "full", thickness: 28, margin: 0, radius: 0 }, { curFill: "accent" }, "var(--bar-accent)"],
    ["Card", "bottom", { side: "bottom", length: "floating" }, { cur: "ring" }, "rgba(0, 0, 0, 0)"],
  ] as const)("draws the %s marker from its look, whatever layout the window has", (_, layout, shape, look, background) => {
    const removeCss = applyCss("src/bar/bar.css", ...BAR_MOTION_CSS);
    try {
      const bar = drawPreset(presetState(layout, shape, look));
      const current = within(bar).getByRole("button", { current: true });
      const style = getComputedStyle(current);
      expect(style.backgroundColor).not.toMatch(/94a6ff|rgb\(148, 166, 255\)/i);
      expect(style.background || style.backgroundColor).toContain(background);
      expect(style.animation).toContain("bar-current-in");
      if ("cur" in look) expect(style.boxShadow).toContain("var(--bar-ink)");
    } finally {
      removeCss();
    }
  });

  it("grows a preset bar's panel from its capsule and colours segments from the look", () => {
    const removeCss = applyCss("src/bar/bar.css", ...BAR_MOTION_CSS);
    try {
      const state = presetState("bottom", { side: "bottom", length: "full", finish: "segments", thickness: 28, margin: 0, radius: 0 });
      const { container } = render(
        <SampleReadings><BarFace state={state} detail={<section className="bar-panel" role="dialog" aria-label="Panel" />} /></SampleReadings>,
      );
      expect(getComputedStyle(screen.getByRole("dialog")).animationName).toBe("bar-panel-from-capsule-up");
      const segment = container.querySelector<HTMLElement>(".bar-preset-end > :first-child")!;
      expect(getComputedStyle(segment).background).not.toMatch(/#485887|#363e62/);
      expect(getComputedStyle(segment).background).toContain("var(--bar-ink)");
    } finally {
      removeCss();
    }
  });

  it.each([
    ["macos", 0.45],
    ["windows", 0.82],
    ["linux", 0.82],
  ] as const)("tints Card glass so it reads over any wallpaper on %s", (platform, tint) => {
    const card = drawPreset(presetState("capsules", { side: "top", length: "floating" }, { theme: "glass", tint: 0.45, cur: "ring" }, platform));
    expect(card).toHaveAttribute("data-platform", platform);
    expect(Number(card.style.getPropertyValue("--glass-tint"))).toBe(tint);
    const strip = drawPreset(presetState("full", { side: "top", length: "full" }, { tint: 1 }, platform));
    expect(strip.style.getPropertyValue("--glass-tint")).toBe("1");
  });

  it("puts each island at its own zone's place, whatever the bar draws before them", () => {
    const removeCss = applyCss("src/bar/bar.css");
    try {
      const bar = drawPreset(presetState("capsules", { side: "top", length: "islands", thickness: 34, radius: 17, centre: ["clock"], end: ["cpu", "memory"] }));
      const island = (name: string) => getComputedStyle(bar.querySelector(`.bar-preset-${name}`)!.parentElement!);
      expect(island("start").left).toBe("var(--preset-margin)");
      expect(island("centre").left).toBe("50%");
      expect(island("end").right).toBe("var(--preset-margin)");
    } finally {
      removeCss();
    }
  });

  it.each([
    ["Strip", "full", { side: "top", length: "full", thickness: 32, margin: 0, radius: 0 }],
    ["Card", "capsules", { side: "top", length: "floating" }],
    ["Islands", "capsules", { side: "top", length: "islands", thickness: 34, radius: 17, end: ["clock", "cpu", "memory"] }],
  ] satisfies [string, BarLayout, Partial<BarShape> & Pick<BarShape, "side" | "length">][])("draws %s's own shape round a notched display's camera, with each end kept clear of it", (_, layout, shape) => {
    const removeCss = applyCss("src/bar/bar.css");
    try {
      const state = presetState(layout, shape);
      const bar = drawPreset({ ...state, display: { ...state.display, notchWidth: 192, notchHeight: 32, notchOffset: -10 } });
      expect(bar).toHaveClass("bar-preset");
      expect(bar).toHaveAttribute("data-notch");
      expect(bar.querySelector(".bar-centre, .bar-split")).toBeNull();
      expect(bar.style.getPropertyValue("--bar-camera-width")).toBe("192px");
      expect(bar.style.getPropertyValue("--bar-camera-offset")).toBe("-10px");
      const end = bar.querySelector(".bar-preset-end")!;
      expect(capsules(end).flat()).toContain("Clock");
      const ends = shape.length === "islands"
        ? [bar.querySelector(".bar-preset-start")!.parentElement!, end.parentElement!]
        : [bar.querySelector(".bar-preset-start")!, end];
      for (const one of ends) expect(getComputedStyle(one).maxWidth).toContain("--camera-clear");
    } finally {
      removeCss();
    }
  });

  it("wraps Pill round a notched display's camera: Workspaces left of it, the rest right, the pill centred on it", () => {
    const removeCss = applyCss("src/bar/bar.css", ...BAR_MOTION_CSS);
    try {
      const state = presetState("capsules", { side: "top", length: "fit", thickness: 32, margin: 6, radius: 16, start: ["workspaces"], centre: [], end: ["clock", "ai"] }, { cur: "dot", effects: "morph" });
      const bar = drawPreset({ ...state, display: { ...state.display, notchWidth: 192, notchHeight: 32, notchOffset: -10 } });
      expect(bar).toHaveAttribute("data-effects", "morph");
      const surface = getComputedStyle(bar.querySelector(".bar-preset-surface")!);
      expect(surface.display).toBe("grid");
      expect(surface.gridTemplateColumns).toContain("var(--bar-camera-width)");
      expect(surface.left).toContain("var(--bar-camera-offset)");
      const start = getComputedStyle(bar.querySelector(".bar-preset-start")!);
      const end = getComputedStyle(bar.querySelector(".bar-preset-end")!);
      expect([start.gridColumn, start.justifySelf, start.maxWidth]).toEqual(["1", "end", "none"]);
      expect([end.gridColumn, end.justifySelf, end.maxWidth]).toEqual(["3", "start", "none"]);
      expect(within(bar.querySelector<HTMLElement>(".bar-preset-start")!).getByRole("navigation", { name: "Workspaces" })).toBeInTheDocument();
    } finally {
      removeCss();
    }
  });

  it("parts Pill's readings with small dots, and puts a dot under the current number", () => {
    const removeCss = applyCss("src/bar/bar.css", ...BAR_MOTION_CSS);
    try {
      const bar = drawPreset(presetState("capsules", { side: "top", length: "fit", thickness: 32, margin: 6, radius: 16, start: [], centre: ["workspaces", "clock", "ai"], end: [] }, { cur: "dot", effects: "morph" }));
      const caps = [...bar.querySelectorAll(".bar-preset-centre > .bar-cap")].filter((cap) => cap.childElementCount > 0);
      expect(caps.map((cap) => cap.textContent === "" ? "?" : cap.querySelector("[aria-label]")?.getAttribute("aria-label")?.split(":")[0])).toEqual(["Workspace Code", "Clock", "AI usage"]);
      expect(getComputedStyle(caps[0]).marginInlineStart).not.toBe("10px");
      expect(caps.slice(1).map((cap) => getComputedStyle(cap).marginInlineStart)).toEqual(["10px", "10px"]);
      for (const empty of bar.querySelectorAll(".bar-preset-centre > .bar-cap:empty")) expect(getComputedStyle(empty).marginInlineStart).not.toBe("10px");
      expect(getComputedStyle(within(bar).getByRole("button", { current: true })).backgroundColor).toBe("rgba(0, 0, 0, 0)");
      expect(within(bar).getByRole("button", { name: /^Clock/ })).not.toHaveTextContent(/Jun|Mon|Tue/);
    } finally {
      removeCss();
    }
  });

  it("leaves a bottom preset bar on a notched display, and every bar without a notch, as it was", () => {
    const state = presetState("bottom", { side: "bottom", length: "floating" });
    const bottom = drawPreset({ ...state, display: { ...state.display, notchWidth: 192, notchHeight: 32 } });
    expect(bottom).not.toHaveAttribute("data-notch");
    const top = drawPreset(presetState("capsules", { side: "top", length: "floating" }));
    expect(top).not.toHaveAttribute("data-notch");
  });

  it("keeps a Rail's middle zone between its ends, so a long column never draws over it", () => {
    const removeCss = applyCss("src/bar/bar.css");
    try {
      const bar = drawPreset(presetState("rail-right", { side: "right", length: "full", thickness: 44, margin: 0, radius: 0, start: ["workspaces"], centre: ["frontApp"] }));
      expect(getComputedStyle(bar.querySelector(".bar-preset-centre")!).position).toBe("static");
    } finally {
      removeCss();
    }
  });
});

describe("Capsules a display moved", () => {
  const moved = (zones: Record<string, "start" | "centre" | "end">, change: Partial<BarState["display"]> = {}): BarState => {
    const state = ownerState();
    return {
      ...state,
      display: {
        ...state.display,
        ...change,
        widgets: state.display.widgets.map((widget) => zones[widget.id] ? { ...widget, zone: zones[widget.id] } : widget),
      },
    };
  };
  const sides = (bar: Element, leading: string, trailing: string) =>
    [capsules(bar.querySelector(leading)!), capsules(bar.querySelector(trailing)!)];

  it("draws Clock in Nimble's left capsules and Front app in its right ones, still joined by kind", () => {
    const bar = drawPreset(moved({ clock: "start", frontApp: "end" }));
    const [left, right] = sides(bar, ".bar-leading", ".bar-trailing");
    expect(left).toEqual([["AI usage"], ["Clock"]]);
    expect(right, "in the display's order").toEqual([
      ["CPU"],
      ["Front app"],
      ["Memory"],
      ["Battery", "Volume"],
    ]);
    expect(screen.getByRole("navigation", { name: "Workspaces" })).toHaveClass("bar-centre", "bar-split");
  });

  it.each([
    ["a notched", {}],
    ["an un-notched", { notchWidth: 0, notchHeight: 0 }],
  ])("puts the Workspaces at the left, the notch or the right of %s top bar", (_, change) => {
    const bar = drawPreset(moved({ workspaces: "start" }, change));
    let nav = within(bar).getByRole("navigation", { name: "Workspaces" });
    expect(nav).toHaveClass("bar-cap", "bar-workspaces-capsule");
    expect(nav.parentElement).toHaveClass("bar-leading");
    expect(nav.nextElementSibling).toHaveClass("bar-cap");
    cleanup();

    const centre = drawPreset(moved({ workspaces: "centre" }, { ...change, preset: storedPreset({ ...DEFAULT_PRESET, wsPlace: "auto" }) }));
    nav = within(centre).getByRole("navigation", { name: "Workspaces" });
    expect(nav).toHaveClass("bar-centre");
    expect(nav.parentElement).toBe(centre);
    cleanup();

    const end = drawPreset(moved({ workspaces: "end", clock: "end" }, change));
    nav = within(end).getByRole("navigation", { name: "Workspaces" });
    expect(nav).toHaveClass("bar-cap", "bar-workspaces-capsule");
    expect(nav.parentElement).toHaveClass("bar-trailing");
    const trailing = capsules(end.querySelector(".bar-trailing")!);
    expect(trailing[trailing.length - 1]).toEqual(["Clock"]);
  });

  it("puts a rail's Workspaces at its top or bottom", () => {
    const rail = { layout: "rail-left", notchWidth: 0, notchHeight: 0 } as const;
    const top = drawPreset(moved({ workspaces: "start" }, rail));
    expect(within(top).getByRole("navigation", { name: "Workspaces" }).parentElement).toHaveClass("bar-rail-top");
    cleanup();
    const bottom = drawPreset(moved({ workspaces: "end" }, rail));
    expect(within(bottom).getByRole("navigation", { name: "Workspaces" }).parentElement).toHaveClass("bar-rail-bottom");
    cleanup();
    const tab = drawPreset(moved({}, rail));
    expect(within(tab).queryByRole("navigation", { name: "Workspaces" })).not.toBeInTheDocument();
  });

  it("keeps CPU in Nimble's own place when a display put it at the notch", () => {
    const bar = drawPreset(moved({ cpu: "centre" }));
    expect(capsules(bar.querySelector(".bar-trailing")!)[0]).toEqual(["CPU", "Memory"]);
  });
});
