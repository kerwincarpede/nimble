import { mockWindows } from "@tauri-apps/api/mocks";
import { render, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import { mockCommands } from "../test/mockCommands";
import { usage } from "./ai-usage/fixtures";
import type { BarState } from "./api";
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
