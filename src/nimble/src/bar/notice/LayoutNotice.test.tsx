import { barShape } from "../../test/barShape";
import { emit } from "@tauri-apps/api/event";
import { mockWindows } from "@tauri-apps/api/mocks";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { mockCommands } from "../../test/mockCommands";
import BarWindow from "../BarWindow";
import { BAR_LAYOUT_EVENT, BAR_STATE_EVENT, type BarLayout, type BarState, type BenchProgress, type LayoutNotice } from "../api";

function state(layout: BarLayout = "capsules"): BarState {
  return {
    revision: 1,
    frontApp: null,
    panel: null,
    display: { id: "local", notchWidth: 180, notchHeight: 32, notchOffset: 0, layout, shape: barShape(layout), narrow: false, widgets: [] },
    workspaces: { managing: true, rows: [{ name: "Code", displayId: "local", showing: true, windows: 3 }] },
  };
}

const change = (notice: Partial<LayoutNotice> = {}) => act(() => emit(BAR_LAYOUT_EVENT, {
  previous: "tiles", layout: "accordion", zoneLayoutName: null, cycle: ["tiles", "accordion", "scrolling", "zones"], style: "drop", stayMs: 1200, ...notice,
} satisfies LayoutNotice));
const send = (next: Partial<BarState>) => act(() => emit(BAR_STATE_EVENT, { ...state(), ...next }));
const pass = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));
const notice = () => screen.queryByRole("img", { name: /^Layout:/ });

async function openBar(layout?: BarLayout) {
  const calls = mockCommands({ bar_state: () => state(layout), bar_notice_expand: () => null, bar_bench_expand: () => null });
  render(<BarWindow />);
  await pass(0);
  expect(screen.getByRole("main")).toBeInTheDocument();
  return { expansions: () => calls.filter(({ cmd }) => cmd === "bar_notice_expand").map(({ payload }) => payload) };
}

describe("layout notice", () => {
  beforeEach(() => {
    mockWindows("bar-local");
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  it("names the step an undo took back instead of the layout", async () => {
    await openBar();
    await change({ layout: "tiles", step: "Undid Move left" });
    expect(screen.getByRole("img", { name: "Undid Move left" })).toHaveTextContent("Undid Move left");
    await change({ layout: "tiles", style: "all", step: "Redid Move left" });
    expect(screen.getByRole("img", { name: "Redid Move left" })).toHaveTextContent("Redid Move left");
  });

  it("shows a step on one line in the drop card when every layout would be listed", async () => {
    await openBar();
    await change({ layout: "tiles", style: "all", stayMs: 8000, step: "Undid Move left" });
    const card = screen.getByRole("img", { name: "Undid Move left" });
    expect(card).toHaveAttribute("data-style", "drop");
    expect(card.querySelector(".bar-notice-choice")).toBeNull();
  });

  it("shows a multi-step undo whole, as its own unclipped step label", async () => {
    await openBar();
    const step = "Undid 3 steps back to Swap windows";
    await change({ layout: "tiles", style: "all", stayMs: 8000, step });
    const card = screen.getByRole("img", { name: step });
    expect(card).toHaveAttribute("data-style", "drop");
    const label = card.querySelector(".bar-notice-label[data-step]");
    expect(label).toHaveTextContent(step);
  });

  it("shows the new layout, stays for the chosen time, then folds away", async () => {
    const bar = await openBar();
    expect(notice()).toBeNull();
    await change({ layout: "zones", zoneLayoutName: "Thirds" });
    expect(notice()).toHaveAccessibleName("Layout: Zones, Thirds");
    expect(notice()).toHaveTextContent("ZonesThirds");
    expect(notice()).toHaveAttribute("data-open");
    expect(bar.expansions()).toEqual([{ expanded: true }]);
    await pass(1450);
    expect(notice()).toHaveAttribute("data-open");
    await pass(50);
    expect(notice()).not.toHaveAttribute("data-open");
    await pass(250);
    expect(notice()).toBeNull();
    expect(bar.expansions()).toEqual([{ expanded: true }, { expanded: false }]);
  });

  it("shows the new layout on a preset bar and asks for room for it", async () => {
    const calls = mockCommands({
      bar_state: () => ({ ...state("capsules"), display: { ...state("capsules").display, shape: {
        side: "top", length: "floating", thickness: 36, margin: 8, radius: 12, align: "centre", finish: "plain",
        start: ["workspaces"], centre: [], end: [],
      } } }),
      bar_notice_expand: () => null,
    });
    render(<BarWindow />);
    await pass(0);
    await change();
    expect(notice()).toHaveAccessibleName("Layout: Accordion");
    expect(notice()).toHaveAttribute("data-open");
    expect(calls.filter(({ cmd }) => cmd === "bar_notice_expand").map(({ payload }) => payload)).toEqual([{ expanded: true }]);
  });

  it("tells its window where the card is drawn, and again when the window grows", async () => {
    let bottom = 70;
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
      return this.matches(".bar-notice-skin") ? new DOMRect(600, 0, 200, bottom) : new DOMRect();
    });
    const calls = mockCommands({ bar_state: () => state(), bar_notice_expand: () => null, bar_notice_place: () => null });
    const places = () => calls.filter(({ cmd }) => cmd === "bar_notice_place").map(({ payload }) => payload);
    render(<BarWindow />);
    await pass(0);
    expect(places()).toEqual([]);
    await change();
    expect(places()).toEqual([{ card: [600, 0, 800, 70] }]);
    bottom = 90;
    act(() => { window.dispatchEvent(new Event("resize")); });
    expect(places()).toEqual([{ card: [600, 0, 800, 70] }, { card: [600, 0, 800, 90] }]);
    await pass(1500);
    await pass(300);
    act(() => { window.dispatchEvent(new Event("resize")); });
    expect(places()).toHaveLength(2);
  });

  it("announces the new layout through a live region that is already on the bar", async () => {
    await openBar();
    const live = screen.getByRole("status");
    expect(live).toBeEmptyDOMElement();
    await change({ layout: "zones", zoneLayoutName: "Thirds", style: "all" });
    expect(screen.getByRole("status")).toBe(live);
    expect(live).toHaveTextContent("Layout: Zones, Thirds");
    await pass(1500);
    await pass(300);
    expect(live).toBeEmptyDOMElement();
  });

  it("moves the flares with the body as one outline", async () => {
    await openBar("notch-tab");
    await change({ style: "all" });
    const outlines = ["--notice-closed", "--notice-opened"].map((name) => notice()?.style.getPropertyValue(name) ?? "");
    for (const outline of outlines) expect(outline).toMatch(/^path\("M.* Z"\)$/);
    expect(outlines[0].replace(/[^MLCZ]/g, "")).toBe(outlines[1].replace(/[^MLCZ]/g, ""));
    expect(notice()?.querySelectorAll(".bar-notice-flare")).toHaveLength(0);
  });

  it("updates in place and waits again when the layout changes while it is open", async () => {
    const bar = await openBar();
    await change();
    const card = notice();
    await pass(1300);
    await change({ previous: "accordion", layout: "zones" });
    expect(notice()).toBe(card);
    expect(card).toHaveAccessibleName("Layout: Zones");
    await pass(1300);
    expect(card).toHaveAttribute("data-open");
    expect(bar.expansions()).toEqual([{ expanded: true }]);
  });

  it.each(["capsules", "full", "notch-tab"] as const)("marks the new layout among the ones in the cycle on the %s bar", async (layout) => {
    await openBar(layout);
    await change({ previous: "accordion", layout: "scrolling", style: "all" });
    expect(notice()).toHaveAccessibleName("Layout: Scrolling");
    expect(notice()?.querySelector(".bar-notice-body")?.textContent).toBe("TilesAccordionScrollingZones");
    expect(notice()?.querySelector("[data-current]")).toHaveTextContent("Scrolling");
  });

  it("shows a layout left out of the cycle only while it is the one chosen", async () => {
    await openBar();
    await change({ layout: "float", style: "all", cycle: ["tiles", "zones"] });
    expect(notice()?.querySelector(".bar-notice-body")?.textContent).toBe("TilesZonesFloat");
    await change({ previous: "float", layout: "tiles", style: "all", cycle: ["tiles", "zones"] });
    expect(notice()?.querySelector(".bar-notice-body")?.textContent).toBe("TilesZones");
    expect(notice()?.querySelector("[data-current]")).toHaveTextContent("Tiles");
  });

  it("waits for an open panel to close and skips a change that was undone in it", async () => {
    await openBar();
    const panel = { id: "clock", session: 1, width: 300, height: 200, inset: 0, lastStart: 0, overview: null } as const;
    await send({ revision: 2, panel });
    await change();
    expect(notice()).toBeNull();
    await send({ revision: 3, panel: null });
    expect(notice()).toHaveAccessibleName("Layout: Accordion");

    await send({ revision: 4, panel: { ...panel, session: 2 } });
    expect(notice()).toBeNull();
    await change({ previous: "accordion", layout: "zones" });
    await change({ previous: "zones", layout: "accordion" });
    await send({ revision: 5, panel: null });
    expect(notice()).toBeNull();
  });

  it("gives way to Bench progress", async () => {
    await openBar();
    const bench: BenchProgress = {
      id: 1, sequence: 1, profileId: "dev", profileName: "Dev", mode: "activate", state: "running",
      settled: 1, total: 3, failed: 0, unplaced: 0, unavailable: 0, layoutIssue: false, durationMs: 900,
    };
    await change();
    await send({ revision: 2, bench });
    expect(notice()).toBeNull();
    await change({ layout: "zones" });
    expect(notice()).toBeNull();
  });

  it("stays off the rail, whose notch tab shows it", async () => {
    await openBar("rail-left");
    await change();
    expect(notice()).toBeNull();
  });

  it("names where a rule sent a new window, and choosing it brings the window here", async () => {
    const calls = mockCommands({ bar_state: () => state(), bar_notice_expand: () => null, bar_bring_window: () => null });
    render(<BarWindow />);
    await pass(0);
    await change({ layout: "tiles", sent: { window: 7, app: "Slack", workspace: "Chat" }, stayMs: 4000 });
    expect(screen.getByRole("status")).toHaveTextContent("Slack went to Chat");
    vi.useRealTimers();
    const user = userEvent.setup();
    await user.click(screen.getByRole("button", { name: "Slack went to Chat" }));
    expect(calls.filter(({ cmd }) => cmd === "bar_bring_window").map(({ payload }) => payload)).toEqual([{ id: 7 }]);
  });

  it("says why it could not bring a sent window here", async () => {
    mockCommands({
      bar_state: () => state(), bar_notice_expand: () => null,
      bar_bring_window: () => { throw "The window closed."; },
    });
    render(<BarWindow />);
    await pass(0);
    await change({ layout: "tiles", sent: { window: 7, app: "Slack", workspace: "Chat" }, stayMs: 4000 });
    vi.useRealTimers();
    const user = userEvent.setup();
    await user.click(screen.getByRole("button", { name: "Slack went to Chat" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("The window closed.");
  });
});
