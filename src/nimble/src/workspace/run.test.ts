import { describe, expect, it } from "vitest";
import type { Activation, ItemProgress, ItemResult, LayoutOutcome } from "./api";
import { itemState, needsRunPanel, runSummary, settledCount } from "./run";

const item = (result: ItemResult, placements?: ItemProgress["placements"]): ItemProgress => ({ id: "a", label: "Figma", result, placements });

describe("itemState", () => {
  it("shows waiting and opening items", () => {
    expect(itemState(item({ state: "pending" }), false)).toEqual({ tone: "", text: "Waiting" });
    expect(itemState(item({ state: "running" }), false)).toEqual({ tone: "opening", text: "Opening…" });
    expect(itemState(item({ state: "running" }), true)).toEqual({ tone: "opening", text: "Placing…" });
  });

  it("shows opened items and where their window went", () => {
    expect(itemState(item({ state: "completed" }), false)).toEqual({ tone: "ok", text: "✓ Opened" });
    expect(
      itemState(item({ state: "completed" }, [{ state: "restored", message: "Window restored on Desk Monitor." }]), false),
    ).toEqual({ tone: "ok", text: "✓ Opened · placed on Desk Monitor" });
    expect(itemState(item({ state: "completed" }, [{ state: "restored", message: "Moved." }]), false).text).toBe("✓ Opened · Moved.");
    expect(itemState(item({ state: "completed" }, [{ state: "fallback", message: "Used another display." }]), false).text).toBe(
      "✓ Opened · on another display",
    );
    expect(itemState(item({ state: "completed" }, [{ state: "preserved", message: "Kept existing window." }]), false)).toEqual({
      tone: "ok",
      text: "✓ Opened · kept in place",
    });
    expect(itemState(item({ state: "skipped" }), false)).toEqual({ tone: "skip", text: "Skipped · stays as is" });
  });

  it("says Placed when rearranging", () => {
    expect(
      itemState(item({ state: "completed" }, [{ state: "restored", message: "Window restored on Laptop." }]), true).text,
    ).toBe("✓ Placed on Laptop");
    expect(itemState(item({ state: "completed" }), true).text).toBe("✓ Placed");
  });

  it("shows reused, already requested and handed-off items", () => {
    expect(itemState(item({ state: "reused" }), false)).toEqual({ tone: "ok", text: "✓ Already running" });
    expect(itemState(item({ state: "alreadyRequested" }), false)).toEqual({ tone: "ok", text: "✓ Already opening" });
    expect(itemState(item({ state: "handedOff" }), false)).toEqual({ tone: "hand", text: "↗ Handed to the system" });
  });

  it("explains skipped items, with the placement reason when rearranging", () => {
    expect(itemState(item({ state: "unavailable" }), false)).toEqual({ tone: "skip", text: "Skipped · not set up here" });
    const skipped = item({ state: "unavailable" }, [{ state: "skipped", message: "No window to move." }]);
    expect(itemState(skipped, true)).toEqual({ tone: "skip", text: "! No window to move." });
    expect(itemState(skipped, false).text).toBe("Skipped · not set up here");
    expect(itemState(item({ state: "unavailable" }), true).text).toBe("Skipped · not set up here");
    expect(itemState(item({ state: "cancelled" }), false)).toEqual({ tone: "skip", text: "Skipped" });
  });

  it("shows why an item failed", () => {
    expect(itemState(item({ state: "failed", reason: "Not found" }), false)).toEqual({ tone: "fail", text: "! Failed · Not found" });
  });
});

const activation = (results: ItemResult[], overrides: Partial<Activation> = {}): Activation => ({
  id: 1,
  profileId: "work",
  profileName: "Client work",
  state: "finished",
  items: results.map((result, index) => ({ id: `i${index}`, label: `Item ${index}`, result })),
  ...overrides,
});

describe("needsRunPanel", () => {
  const finished = (result: Activation["items"][number]["result"], patch: Partial<Activation> = {}): Activation => ({
    id: 1, profileId: "dev", profileName: "Dev", state: "finished", items: [{ id: "a", label: "A", result }], inBar: true, ...patch,
  });

  it("shows every run when the Workspace bar does not", () => {
    expect(needsRunPanel(finished({ state: "completed" }, { inBar: false }))).toBe(true);
  });

  it("shows only finished runs with a problem when the Workspace bar has the rest", () => {
    const skipped = [{ id: "a", label: "A", result: { state: "handedOff" as const }, placements: [{ state: "skipped" as const, message: "No window appeared." }] }];
    expect(needsRunPanel(finished({ state: "completed" }))).toBe(false);
    expect(needsRunPanel(finished({ state: "cancelled" }, { state: "cancelled" }))).toBe(false);
    expect(needsRunPanel(finished({ state: "failed", reason: "x" }, { state: "running" }))).toBe(false);
    expect(needsRunPanel(finished({ state: "failed", reason: "x" }))).toBe(true);
    expect(needsRunPanel(finished({ state: "unavailable" }))).toBe(true);
    expect(needsRunPanel(finished({ state: "handedOff" }, { items: skipped }))).toBe(true);
    expect(needsRunPanel(finished({ state: "completed" }, { layout: { state: "partial", message: "x" } }))).toBe(true);
  });
});

describe("settledCount", () => {
  it("counts items that have an answer", () => {
    expect(settledCount(activation([{ state: "pending" }, { state: "running" }, { state: "completed" }, { state: "failed", reason: "x" }]))).toBe(2);
  });
});

describe("runSummary", () => {
  it("says the workspace is ready when everything opened", () => {
    expect(runSummary(activation([{ state: "completed" }, { state: "reused" }, { state: "handedOff" }, { state: "alreadyRequested" }]))).toEqual({
      text: "Client work is ready · 4 of 4",
      bad: false,
    });
  });

  it("says what a stopped Rearrange placed without claiming it opened anything", () => {
    const results: ItemResult[] = [{ state: "reused" }, { state: "cancelled" }];
    expect(runSummary(activation(results, { mode: "restore", state: "cancelled" }))).toEqual({ text: "Cancelled · 1 placed, 1 skipped.", bad: true });
    expect(runSummary(activation(results, { mode: "activate", state: "cancelled" })).text).toBe("Cancelled · 1 opened, 1 skipped. Anything already open stays open.");
  });

  it("counts problems and skipped items", () => {
    expect(runSummary(activation([{ state: "completed" }, { state: "failed", reason: "x" }, { state: "unavailable" }]))).toEqual({
      text: "Client work is ready · 1 of 3 · 1 problem · 1 skipped",
      bad: true,
    });
    expect(runSummary(activation([{ state: "failed", reason: "x" }, { state: "failed", reason: "y" }])).text).toBe(
      "Client work is ready · 0 of 2 · 2 problems",
    );
    expect(runSummary(activation([{ state: "completed" }, { state: "cancelled" }]))).toEqual({
      text: "Client work is ready · 1 of 2 · 1 skipped",
      bad: false,
    });
  });

  it("adds a layout shortfall, but not a full restore", () => {
    const partial: LayoutOutcome = { state: "partial", message: "One window was not placed." };
    expect(runSummary(activation([{ state: "completed" }], { layout: partial }))).toEqual({
      text: "Client work is ready · 1 of 1. One window was not placed.",
      bad: true,
    });
    expect(runSummary(activation([{ state: "completed" }], { layout: { state: "restored", message: "All placed." } }))).toEqual({
      text: "Client work is ready · 1 of 1",
      bad: false,
    });
  });

  it("reports a successful display fallback without marking the Bench as incomplete", () => {
    const layout = { state: "restored" as const, message: "Placed 1 window. 1 went to another display because the first preference was unavailable." };
    const items = [item({ state: "completed" }, [{ state: "fallback", message: "Preferred display unavailable. Window restored on Laptop." }])];
    const finished = activation([], { items, layout });
    expect(runSummary(finished)).toEqual({ text: `Client work is ready · 1 of 1. ${layout.message}`, bad: false });
    expect(runSummary({ ...finished, mode: "restore" })).toEqual({ text: layout.message, bad: false });
  });

  it("describes a cancelled run", () => {
    expect(runSummary(activation([{ state: "completed" }, { state: "cancelled" }], { state: "cancelled" }))).toEqual({
      text: "Cancelled · 1 opened, 1 skipped. Anything already open stays open.",
      bad: true,
    });
  });

  it("describes a rearrange by its layout outcome", () => {
    expect(runSummary(activation([], { mode: "restore" }))).toEqual({ text: "Client work's windows are in place", bad: false });
    expect(runSummary(activation([], { mode: "restore", layout: { state: "restored", message: "All windows placed." } }))).toEqual({
      text: "All windows placed.",
      bad: false,
    });
    expect(runSummary(activation([], { mode: "restore", layout: { state: "failed", message: "Could not move windows." } }))).toEqual({
      text: "Could not move windows.",
      bad: true,
    });
  });

  it("describes a warm switch run", () => {
    expect(runSummary(activation([{ state: "reused" }, { state: "skipped" }], { mode: "switch", state: "finished" }))).toEqual({
      text: "Client work is ready · 2 of 2",
      bad: false,
    });
    expect(
      runSummary(
        activation([{ state: "reused" }, { state: "unavailable" }, { state: "skipped" }], {
          mode: "switch",
          state: "finished",
          layout: { state: "partial", message: "One window skipped." },
        }),
      ),
    ).toEqual({
      text: "Client work is ready · 2 of 3 · 1 skipped. One window skipped.",
      bad: true,
    });
  });
});

describe("unplaced windows", () => {
  it("name the item and the reason, and stay short when there are many", () => {
    const item = (label: string) => ({ id: label, label, result: { state: "reused" as const }, placements: [{ state: "skipped" as const, message: "Several windows match. Set a unique, exact window title in the bench." }] });
    const run = (labels: string[]) => runSummary({ id: 1, profileId: "d", profileName: "Dev", mode: "activate", state: "finished", items: labels.map(item), layout: { state: "partial", message: "1 of 2 windows placed." } }).text;
    expect(run(["Visual Studio Code"])).toBe("Dev is ready · 1 of 1. 1 of 2 windows placed. Visual Studio Code wasn't placed: several windows match.");
    expect(run(["A", "B", "C", "D"])).toMatch(/B wasn't placed: several windows match\. 2 more in Step results\.$/);
  });

  it("keep the capital letter of a name that starts the reason", () => {
    const reason = (message: string) => runSummary({ id: 1, profileId: "d", profileName: "Dev", mode: "activate", state: "finished", items: [{ id: "c", label: "Calculator", result: { state: "reused" }, placements: [{ state: "skipped", message }] }], layout: { state: "partial", message: "0 of 1 windows placed." } }).text;
    expect(reason("GNOME or the application did not accept the requested placement. Leave full screen.")).toMatch(/Calculator wasn't placed: GNOME or the application did not accept the requested placement\.$/);
    expect(reason("X11 window manager refused.")).toMatch(/wasn't placed: X11 window manager refused\.$/);
    expect(reason("Windows denied the window move.")).toMatch(/wasn't placed: Windows denied the window move\.$/);
  });
});

describe("launched apps", () => {
  const launched = (placements: ItemProgress["placements"]) => itemState({ id: "code", label: "Code", result: { state: "handedOff" }, placements }, false);
  const restored = { state: "restored" as const, message: "Window restored on Main." };

  it("read as opened once every window is placed, and as handed over otherwise", () => {
    expect(launched([restored])).toEqual({ tone: "ok", text: "✓ Opened · placed on Main" });
    expect(launched(undefined)).toEqual({ tone: "hand", text: "↗ Handed to the system" });
    expect(launched([restored, { state: "skipped", message: "No window is titled 'VS Code'." }]).tone).toBe("skip");
  });
});
