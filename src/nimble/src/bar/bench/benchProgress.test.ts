import { describe, expect, it } from "vitest";
import type { BenchProgress } from "../api";
import {
  benchCopy,
  benchTone,
  dwellMs,
  ERROR_DWELL_MS,
  foldOutMs,
  hasProblem,
  isFastCleanRun,
  plateColour,
  plateGlyph,
  progressPercent,
  REDUCED_ERROR_DWELL_MS,
  REDUCED_SUCCESS_DWELL_MS,
  SUCCESS_DWELL_MS,
} from "./benchProgress";

function progress(overrides: Partial<BenchProgress> = {}): BenchProgress {
  return {
    id: 1,
    sequence: 1,
    profileId: "dev",
    profileName: "Dev",
    color: 6,
    glyph: "diamond",
    mode: "activate",
    state: "running",
    settled: 14,
    total: 37,
    failed: 0,
    unplaced: 0,
    unavailable: 0,
    layoutIssue: false,
    currentLabel: "pnpm dev",
    currentKind: "command",
    currentIcon: null,
    landingDesk: "2",
    detail: null,
    durationMs: 1200,
    ...overrides,
  };
}

describe("benchProgress", () => {
  it("computes honest percentages across small and 37+ item benches", () => {
    expect(progressPercent(0, 37)).toBe(0);
    expect(progressPercent(14, 37)).toBe(38);
    expect(progressPercent(37, 37)).toBe(100);
    expect(progressPercent(0, 0)).toBe(0);
    expect(progressPercent(2, 0)).toBe(100);
    expect(progressPercent(40, 37)).toBe(100);
  });

  it("suppresses expansion only for fast clean runs that never expanded", () => {
    const fast = progress({ state: "finished", settled: 3, total: 3, durationMs: 180 });
    expect(isFastCleanRun(fast, false)).toBe(true);
    expect(isFastCleanRun(fast, true)).toBe(false);
    expect(isFastCleanRun({ ...fast, durationMs: 300 }, false)).toBe(false);
    expect(isFastCleanRun({ ...fast, failed: 1 }, false)).toBe(false);
    expect(isFastCleanRun({ ...fast, unplaced: 1 }, false)).toBe(false);
    expect(isFastCleanRun({ ...fast, unavailable: 1 }, false)).toBe(false);
    expect(isFastCleanRun({ ...fast, layoutIssue: true }, false)).toBe(false);
    expect(isFastCleanRun({ ...fast, state: "running" }, false)).toBe(false);
  });

  it("formats copy and tones for running, switch, restore, cancel, unavailable, and failures", () => {
    const running = progress();
    expect(benchTone(running)).toBe("running");
    expect(benchCopy(running)).toEqual({
      modeLabel: "Launch",
      ratio: "14 / 37",
      title: "pnpm dev",
      subtitle: "Running command…",
      dotKind: "command",
    });

    const sw = progress({
      mode: "switch",
      profileName: "Write",
      settled: 12,
      total: 15,
      currentLabel: "Obsidian",
      currentKind: "app",
    });
    expect(benchTone(sw)).toBe("switch");
    expect(benchCopy(sw)).toEqual({
      modeLabel: "Switch",
      ratio: "12 / 15",
      title: "Obsidian",
      subtitle: "Opening app…",
      dotKind: "app",
    });

    const swDone = progress({
      mode: "switch",
      profileName: "Write",
      state: "finished",
      settled: 15,
      total: 15,
      landingDesk: "4",
    });
    expect(benchTone(swDone)).toBe("ok");
    expect(benchCopy(swDone).title).toBe("Switched to Write");
    expect(benchCopy(swDone).subtitle).toBe("15 of 15 settled · Workspace 4");

    const url = progress({ currentLabel: "docs.rs", currentKind: "url" });
    expect(benchCopy(url).subtitle).toBe("Opening URL…");

    const folder = progress({ currentLabel: "Projects", currentKind: "folder" });
    expect(benchCopy(folder).subtitle).toBe("Opening folder…");

    const other = progress({ currentLabel: "Task", currentKind: "other" });
    expect(benchCopy(other).subtitle).toBe("Working…");

    const restore = progress({ mode: "restore", currentLabel: "Zed", currentKind: "app" });
    expect(benchCopy(restore).modeLabel).toBe("Rearrange");
    expect(benchCopy(restore).subtitle).toBe("Placing window…");

    const restoreDone = progress({ mode: "restore", state: "finished", settled: 3, total: 3, landingDesk: null });
    expect(benchCopy(restoreDone).title).toBe("Dev arranged");
    expect(benchCopy(restoreDone).subtitle).toBe("3 of 3 settled");

    const cancelling = progress({ state: "cancelling" });
    expect(benchCopy(cancelling).subtitle).toBe("Finishing current step…");

    const cancelled = progress({ state: "cancelled", settled: 10, total: 37 });
    expect(benchTone(cancelled)).toBe("warn");
    expect(benchCopy(cancelled).title).toBe("Cancelled");
    expect(benchCopy(cancelled).subtitle).toBe("10 of 37 settled");

    const failed = progress({ state: "finished", failed: 2, detail: "Docker: not installed" });
    expect(hasProblem(failed)).toBe(true);
    expect(benchTone(failed)).toBe("bad");
    expect(benchCopy(failed).title).toBe("2 problems");
    expect(benchCopy(failed).subtitle).toBe("Docker: not installed");

    const unavailable = progress({ state: "finished", unavailable: 1, detail: "WinOnly: unavailable on this platform" });
    expect(hasProblem(unavailable)).toBe(true);
    expect(benchTone(unavailable)).toBe("warn");
    expect(benchCopy(unavailable).title).toBe("1 unavailable");
    expect(benchCopy(unavailable).subtitle).toBe("WinOnly: unavailable on this platform");

    const unplaced = progress({ state: "finished", unplaced: 2, detail: "Figma: no window appeared" });
    expect(hasProblem(unplaced)).toBe(true);
    expect(benchTone(unplaced)).toBe("warn");
    expect(benchCopy(unplaced).title).toBe("2 windows unplaced");
    expect(benchCopy(unplaced).subtitle).toBe("Figma: no window appeared");

    const layout = progress({ state: "finished", layoutIssue: true, detail: "Workspace 2 could not be focused" });
    expect(hasProblem(layout)).toBe(true);
    expect(benchTone(layout)).toBe("warn");
    expect(benchCopy(layout).title).toBe("Layout incomplete");
    expect(benchCopy(layout).subtitle).toBe("Workspace 2 could not be focused");

    const ready = progress({ state: "finished", settled: 37, total: 37 });
    expect(hasProblem(ready)).toBe(false);
    expect(benchTone(ready)).toBe("ok");
    expect(benchCopy(ready).title).toBe("Dev is ready");
    expect(benchCopy(ready).subtitle).toBe("37 of 37 settled · Workspace 2");
  });

  it("picks plate colours, glyphs, and dwell durations deterministically", () => {
    expect(plateColour({ profileId: "dev", color: 4 })).toBe(4);
    expect(plateColour({ profileId: "dev", color: null })).toBeGreaterThanOrEqual(1);
    expect(plateColour({ profileId: "dev", color: null })).toBeLessThanOrEqual(6);
    expect(plateGlyph({ profileId: "dev", glyph: "bars" })).toBe("bars");
    expect(["ring", "square", "tri", "diamond", "bars", "cross"]).toContain(
      plateGlyph({ profileId: "dev", glyph: "unknown" }),
    );
    const clean = progress({ state: "finished" });
    const bad = progress({ state: "finished", failed: 1 });
    expect(dwellMs(clean, false)).toBe(SUCCESS_DWELL_MS);
    expect(dwellMs(clean, true)).toBe(REDUCED_SUCCESS_DWELL_MS);
    expect(dwellMs(bad, false)).toBe(ERROR_DWELL_MS);
    expect(dwellMs(bad, true)).toBe(REDUCED_ERROR_DWELL_MS);
    expect(foldOutMs("monolith", false)).toBe(308);
    expect(foldOutMs("overdrive", false)).toBe(220);
    expect(foldOutMs("overdrive", true)).toBe(90);
  });
});
