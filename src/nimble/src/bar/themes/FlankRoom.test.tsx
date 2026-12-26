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

it("measures nothing again for a Workspace switch, and starts over when a widget goes", () => {
  sideRoom(100);
  const all = ember(1);
  const Shown = ({ state }: { state: BarState }) => <SampleReadings><BarFace state={state} /></SampleReadings>;
  const { rerender } = render(<Shown state={all} />);
  const without = () => [...document.querySelectorAll<HTMLElement>(".bar-preset-zone")].map((zone) => zone.dataset.without);
  const crowded = without();
  expect(crowded.some(Boolean)).toBe(true);

  const changes = new MutationObserver(() => {});
  changes.observe(document.querySelector(".workspace-bar")!, { subtree: true, attributeFilter: ["data-without"] });
  const rows = all.workspaces.rows.map((row) => ({ ...row, showing: row.name === "Empty" }));
  rerender(<Shown state={{ ...all, revision: 2, workspaces: { ...all.workspaces, rows } }} />);
  expect(changes.takeRecords()).toEqual([]);
  expect(without()).toEqual(crowded);

  const widgets = all.display.widgets.map((widget) => ({ ...widget, enabled: ["workspaces", "clock"].includes(widget.id) }));
  const shape = { ...all.display.shape!, start: ["workspaces" as const], end: ["clock" as const] };
  rerender(<Shown state={{ ...all, revision: 3, display: { ...all.display, widgets, shape } }} />);
  expect(without()).not.toEqual(crowded);
});

function sideBar(revision: number): BarState {
  const state = ember(revision);
  const shape: BarShape = { ...state.display.shape!, side: "left", thickness: 44, start: ["frontApp"], centre: ["workspaces"], end: ["cpu", "memory", "battery", "volume", "clock"] };
  return { ...state, display: { ...state.display, layout: "rail-left", notchWidth: 0, notchHeight: 0, shape } };
}

function barHeight(first: number) {
  const now = { height: first };
  const readings = (zone: Element) => [...zone.querySelectorAll(".bar-cap > *")].filter((widget) => {
    const gone = widget.closest<HTMLElement>("[data-without]")?.dataset.without?.split(" ") ?? [];
    return !gone.some((name) => widget.matches(`.bar-system-${name}, .bar-device-${name}`));
  }).length;
  vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(44);
  vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockImplementation(function height(this: HTMLElement) {
    if (this.matches(".workspace-bar, .bar-preset-surface")) return now.height;
    return this.matches(".bar-preset-zone") ? 30 * readings(this) : 30;
  });
  return now;
}

it("folds Workspaces and then hides widgets down a side that is too short, and brings them back with the height", () => {
  const bar = barHeight(900);
  const Side = ({ revision }: { revision: number }) => <SampleReadings><BarFace state={sideBar(revision)} /></SampleReadings>;
  const { rerender } = render(<Side revision={1} />);
  const roomy = workspaces();
  const without = () => document.querySelector<HTMLElement>(".bar-preset-end")!.dataset.without ?? "";
  expect(roomy).toHaveLength(9);
  expect(without()).toBe("");

  bar.height = 480;
  rerender(<Side revision={2} />);
  const crowded = workspaces();
  expect(crowded.length).toBeLessThan(9);
  expect(crowded).toContain("Finance");
  expect(screen.getByText(`+${NAMES.length - crowded.length}`)).toBeInTheDocument();
  expect(without()).not.toMatch(/volume/);

  bar.height = 300;
  rerender(<Side revision={3} />);
  expect(workspaces()).toEqual(["Finance"]);
  expect(without()).toMatch(/volume/);
  expect(document.querySelector(".bar-device-clock")).toBeInTheDocument();

  bar.height = 900;
  rerender(<Side revision={4} />);
  expect(workspaces()).toEqual(roomy);
  expect(without()).toBe("");
});

it("gives up the date and figures before it shortens a failure's message", () => {
  const side = sideRoom(700);
  vi.spyOn(HTMLElement.prototype, "scrollWidth", "get").mockImplementation(function width(this: HTMLElement) {
    return this.matches(".bar-error-text") ? 300 : 0;
  });
  const failure = "Nimble could not switch Workspaces: the display went away.";
  const Failed = ({ revision }: { revision: number }) => <SampleReadings><BarFace state={ember(revision)} failure={failure} /></SampleReadings>;
  const { rerender } = render(<Failed revision={1} />);
  const end = document.querySelector<HTMLElement>(".bar-preset-end")!;
  expect(end.dataset.without).toBeUndefined();
  side.room = 400;
  rerender(<Failed revision={2} />);
  expect(end.dataset.without?.split(" ")).toEqual(expect.arrayContaining(["date", "figures"]));
  expect(end.dataset.without?.split(" ")).not.toContain("cpu");
  rerender(<Bar revision={3} />);
  expect(end.dataset.without).toBeUndefined();
});
