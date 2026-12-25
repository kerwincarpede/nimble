import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import type { BarShape, BarState } from "../api";
import { BarFace } from "../BarFace";
import { DEFAULT_PRESET, storedPreset } from "../preset";
import { SampleReadings } from "../SampleReadings";

afterEach(() => { cleanup(); vi.restoreAllMocks(); });

const NAMES = ["Code", "Web", "Chat", "Mail", "Notes", "Music", "Design", "Writing", "Files", "Zebra", "Finance", "Empty"];

function ember(revision: number): BarState {
  const shape: BarShape = { side: "top", length: "full", thickness: 32, margin: 0, radius: 0, align: "centre", finish: "segments", start: ["frontApp", "workspaces"], centre: [], end: ["cpu", "memory", "battery", "volume", "clock"] };
  return {
    revision, platform: "macos", panel: null,
    frontApp: { pid: 7, name: "Ghostty", bundleId: "com.mitchellh.ghostty", icon: null },
    display: {
      id: "local", notchWidth: 220, notchHeight: 32, notchOffset: 0, layout: "capsules", narrow: false, shape,
      widgets: [...shape.start, ...shape.end].map((id) => ({ id, enabled: true })),
      preset: { ...storedPreset(DEFAULT_PRESET), skin: "ember" },
    },
    workspaces: { managing: true, rows: NAMES.map((name, index) => ({ name, displayId: "local", showing: name === "Finance", windows: index < 2 ? 1 : 0 })) },
  };
}

function sideRoom(first: number) {
  const now = { room: first };
  vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockImplementation(function width(this: HTMLElement) {
    if (this.matches(".workspace-bar")) return 2 * now.room + 220;
    if (this.matches(".bar-preset-flank, .bar-preset-zone")) return now.room;
    if (this.matches(".bar-preset-workspaces")) return 30 * this.querySelectorAll(".bar-slot").length;
    return this.matches(".bar-cap") ? 30 * this.childElementCount : 30;
  });
  return now;
}

const Bar = ({ revision }: { revision: number }) => <SampleReadings><BarFace state={ember(revision)} /></SampleReadings>;
const workspaces = () => NAMES.filter((name) => screen.queryByRole("button", { name: new RegExp(`^(Workspace )?.*\\b${name}\\b`) }));

it("folds the Workspaces that don't fit beside the camera and brings them back with the room", () => {
  const side = sideRoom(700);
  const { rerender } = render(<Bar revision={1} />);
  const roomy = workspaces();
  expect(roomy).toHaveLength(9);
  side.room = 240;
  rerender(<Bar revision={2} />);
  const crowded = workspaces();
  expect(crowded.length).toBeLessThan(9);
  expect(crowded).toContain("Finance");
  expect(screen.getByText(`+${NAMES.length - crowded.length}`)).toBeInTheDocument();
  expect(document.querySelector(".bar-device-clock")).toBeInTheDocument();
  side.room = 700;
  rerender(<Bar revision={3} />);
  expect(workspaces()).toEqual(roomy);
});
