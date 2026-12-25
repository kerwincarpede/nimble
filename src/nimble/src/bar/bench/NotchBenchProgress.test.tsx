import { emit } from "@tauri-apps/api/event";
import { mockWindows } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { mockCommands } from "../../test/mockCommands";
import { BAR_BENCH_CAUGHT_EVENT, type BenchProgress } from "../api";
import { DEFAULT_PRESET, storedPreset } from "../preset";
import type { ThemeId } from "../themes/themes";
import {
  ERROR_DWELL_MS,
  FAST_RUN_MS,
  foldOutMs,
  HOVER_LEAVE_CLOSE_MS,
  SUCCESS_DWELL_MS,
} from "./benchProgress";
import { NotchBenchProgress } from "./NotchBenchProgress";
import { useBenchNotch } from "./useBenchNotch";

const FOLD_OUT_MS = foldOutMs("monolith", false);

function sample(overrides: Partial<BenchProgress> = {}): BenchProgress {
  return {
    id: 7,
    sequence: 2,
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

function Harness({
  bench,
  enabled = true,
  panelOpen = false,
  skin = "monolith",
  onDetails = vi.fn(),
}: {
  bench: BenchProgress | null | undefined;
  enabled?: boolean;
  panelOpen?: boolean;
  skin?: ThemeId;
  onDetails?: () => void;
}) {
  const notch = useBenchNotch(bench, enabled, panelOpen, skin);
  return (
    <div data-fast={notch.fastFlash} data-open={String(notch.open)}>
      <NotchBenchProgress
        notch={notch}
        preset={{ ...storedPreset(DEFAULT_PRESET), skin }}
        side="top"
        top={30}
        camera={{ width: 200, height: 32, offset: 0 }}
        onOpenDetails={() => {
          notch.closeNow();
          onDetails();
        }}
      />
    </div>
  );
}

afterEach(() => {
  vi.useRealTimers();
});

describe("NotchBenchProgress and useBenchNotch", () => {
  beforeEach(() => mockWindows("bar"));
  it("renders circular ring progress without a close button and auto-closes after finishing", () => {
    vi.useFakeTimers();
    const calls = mockCommands({ bar_bench_expand: () => null });

    const { rerender } = render(<Harness bench={sample()} />);

    expect(screen.getByText("Dev")).toBeInTheDocument();
    expect(screen.getByText("14 / 37")).toBeInTheDocument();
    expect(screen.getByText("pnpm dev")).toBeInTheDocument();
    expect(screen.getByText("Running command…")).toBeInTheDocument();
    expect(screen.getByText("38%")).toBeInTheDocument();
    expect(screen.queryByRole("button")).not.toBeInTheDocument();
    expect(calls).toContainEqual({ cmd: "bar_bench_expand", payload: { expanded: true } });

    rerender(<Harness bench={sample({ state: "finished", settled: 37, total: 37, durationMs: 2400 })} />);
    expect(screen.getByText("Dev is ready")).toBeInTheDocument();
    expect(screen.getByText("37 / 37")).toBeInTheDocument();

    act(() => {
      vi.advanceTimersByTime(SUCCESS_DWELL_MS + FOLD_OUT_MS + 20);
    });

    expect(screen.queryByText("Dev is ready")).not.toBeInTheDocument();
    expect(calls).toContainEqual({ cmd: "bar_bench_expand", payload: { expanded: false } });
  });

  it("reads the step count as words, not a slash", () => {
    mockCommands({ bar_bench_expand: () => null });
    render(<Harness bench={sample()} />);
    const status = screen.getByRole("status");
    expect(status).toHaveAccessibleName(/, 14 of 37$/);
    expect(status).toHaveTextContent("14 of 37");
    expect(screen.getByText("14 / 37")).toHaveAttribute("aria-hidden", "true");
  });

  it("keeps the circular ring on mid-run failures and offers Details only when finished", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
    mockCommands({ bar_bench_expand: () => null });
    const onDetails = vi.fn();

    const { rerender } = render(
      <Harness bench={sample({ failed: 1, settled: 14, total: 37, durationMs: 900 })} onDetails={onDetails} />,
    );
    expect(screen.getByText("38%")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^Details/ })).not.toBeInTheDocument();

    rerender(
      <Harness
        bench={sample({
          state: "finished",
          settled: 37,
          total: 37,
          failed: 1,
          detail: "Docker: not installed",
          durationMs: 2200,
        })}
        onDetails={onDetails}
      />,
    );
    expect(screen.getByText("1 problem")).toBeInTheDocument();
    const details = screen.getByRole("button", { name: /^Details/ });
    await user.click(details);
    expect(onDetails).toHaveBeenCalledTimes(1);
    expect(details.closest(".bench-card")).toHaveAttribute("inert");
  });

  it("waits 300ms before expanding so fast clean runs never open the notch, but fast failures still show", () => {
    vi.useFakeTimers();
    const calls = mockCommands({ bar_bench_expand: () => null });

    const { rerender, container } = render(
      <Harness bench={sample({ id: 20, settled: 0, total: 3, durationMs: 0 })} />,
    );
    expect(screen.queryByRole("status")).not.toBeInTheDocument();

    act(() => {
      vi.advanceTimersByTime(160);
    });
    rerender(
      <Harness bench={sample({ id: 20, state: "finished", settled: 3, total: 3, durationMs: 160 })} />,
    );
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
    expect(container.firstElementChild).toHaveAttribute("data-fast", "20");
    expect(container.querySelector(".bench-flash")).toBeInTheDocument();

    rerender(
      <Harness bench={sample({ id: 21, settled: 0, total: 3, durationMs: 0 })} />,
    );
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
    rerender(
      <Harness
        bench={sample({
          id: 21,
          state: "finished",
          settled: 3,
          total: 3,
          unavailable: 1,
          detail: "WinApp: unavailable on this platform",
          durationMs: 120,
        })}
      />,
    );
    expect(screen.getByText("1 unavailable")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /^Details/ })).toBeInTheDocument();
    expect(calls).toContainEqual({ cmd: "bar_bench_expand", payload: { expanded: true } });

    rerender(<Harness bench={sample({ id: 22, settled: 0, total: 3, durationMs: 0 })} />);
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
    act(() => {
      vi.advanceTimersByTime(FAST_RUN_MS);
    });
    expect(screen.getByRole("status")).toBeInTheDocument();
  });

  it("keeps the Switch arrow out of what screen readers hear", () => {
    mockCommands({ bar_bench_expand: () => null });
    render(<Harness bench={sample({ id: 31, mode: "switch" })} />);
    expect(screen.getByText("Switch")).toBeInTheDocument();
    expect(screen.getByText("→")).toHaveAttribute("aria-hidden", "true");
  });

  const running = sample({ total: 5 });
  it.each(["monolith", "ember", "halo", "capsule", "overdrive", "orchid", "folio", "transit", "tide"] as const)("tells each outcome apart in %s, with the Bench's own plate", (skin) => {
    mockCommands({ bar_bench_expand: () => null });
    const tone = () => screen.getByRole("status").getAttribute("data-tone");
    const view = render(<Harness skin={skin} bench={{ ...running, id: 50, settled: 2 }} />);
    expect(view.container.querySelector(".bench-run")).toHaveClass("themed", `sk-${skin}`);
    expect(view.container.querySelector(".bench-ears .bench-plate")).toHaveClass("c6");
    expect(view.container.querySelectorAll(".bench-meter i.lit")).toHaveLength(2);
    const seen: (string | null)[] = [tone()];
    for (const change of [
      { mode: "switch" as const },
      { state: "finished" as const, settled: 5 },
      { state: "finished" as const, settled: 5, unplaced: 1 },
      { state: "finished" as const, settled: 4, failed: 1 },
      { state: "cancelled" as const, settled: 2 },
    ]) {
      view.rerender(<Harness skin={skin} bench={{ ...running, id: 50, settled: 2, ...change }} />);
      seen.push(tone());
    }
    expect(seen).toEqual(["running", "switch", "ok", "warn", "bad", "warn"]);
    expect(screen.queryByText("✓")).not.toBeInTheDocument();
  });

  it("drops the tab in first, and opens the card from it at 300 ms", () => {
    vi.useFakeTimers();
    const calls = mockCommands({ bar_bench_expand: () => null });
    const { container } = render(<Harness bench={sample({ id: 60, settled: 0, total: 3, durationMs: 0 })} />);
    const tab = () => container.querySelector(".bench-tab");
    expect(tab()).toHaveAttribute("data-phase", "caught");
    expect(tab()!.querySelector(".bench-plate")).toHaveClass("c6");
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
    act(() => { vi.advanceTimersByTime(FAST_RUN_MS); });
    expect(tab()).toHaveAttribute("data-phase", "leaving");
    expect(screen.getByRole("status")).toHaveAttribute("data-phase", "open");
    act(() => { vi.advanceTimersByTime(148); });
    expect(tab()).toBeNull();
    expect(calls).toEqual([{ cmd: "bar_bench_expand", payload: { expanded: true } }]);
  });

  it("shows a fast successful run's display fallback in the bar", () => {
    vi.useFakeTimers();
    mockCommands({ bar_bench_expand: () => null });
    const { rerender, container } = render(<Harness bench={sample({ id: 25, durationMs: 0 })} />);
    const detail = "Placed 1 window. 1 went to another display because the first preference was unavailable.";
    rerender(<Harness bench={sample({ id: 25, mode: "restore", state: "finished", settled: 1, total: 1, durationMs: 120, detail })} />);
    expect(screen.getByRole("status")).toHaveTextContent(detail);
    expect(screen.getByTitle(detail)).toHaveTextContent(detail);
    expect(screen.getByText("Dev")).toHaveAttribute("title", "Dev");
    expect(screen.getByText("Dev arranged")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^Details/ })).not.toBeInTheDocument();
    expect(container.firstElementChild).toHaveAttribute("data-fast", "0");
  });

  it("shortens a failed step's name rather than the reason it failed", () => {
    vi.useFakeTimers();
    mockCommands({ bar_bench_expand: () => null });
    const step = "Database: start the staging server and seed it with last night's backup";
    const detail = `${step}: Command exited with code 3.`;
    const { rerender } = render(<Harness bench={sample()} />);
    rerender(<Harness bench={sample({ state: "finished", failed: 1, detail, detailItem: step })} />);
    const message = screen.getByTitle(detail);
    expect(message).toHaveTextContent(detail);
    expect(screen.getByText(`${step}:`)).toHaveClass("bench-item");
    expect(screen.getByText("Command exited with code 3.")).toHaveClass("bench-reason");

    rerender(<Harness bench={sample({ state: "finished", layoutIssue: true, detail: "2 windows not placed.", detailItem: null })} />);
    expect(screen.getByText("2 windows not placed.")).toBeInTheDocument();
  });

  it("renders a real app icon when provided and pauses auto-close while hovered", async () => {
    vi.useFakeTimers();
    mockCommands({ bar_bench_expand: () => null, bar_pointer_position: () => [0, 0] });

    const { rerender, container } = render(
      <Harness
        bench={sample({
          currentLabel: "Zed",
          currentKind: "app",
          currentIcon: "data:image/png;base64,abc",
        })}
      />,
    );

    const img = container.querySelector(".bench-symbol img");
    expect(img).toHaveAttribute("src", "data:image/png;base64,abc");

    rerender(<Harness bench={sample({ state: "finished", settled: 37, total: 37, durationMs: 1800 })} />);
    const region = screen.getByRole("status");
    fireEvent.pointerEnter(region);

    await act(() => vi.advanceTimersByTimeAsync(SUCCESS_DWELL_MS + FOLD_OUT_MS + 1000));
    expect(screen.getByText("Dev is ready")).toBeInTheDocument();

    fireEvent.pointerLeave(region);
    act(() => {
      vi.advanceTimersByTime(HOVER_LEAVE_CLOSE_MS + FOLD_OUT_MS + 20);
    });
    expect(screen.queryByText("Dev is ready")).not.toBeInTheDocument();
  });

  it("auto-closes when the pointer has left without a pointerleave", async () => {
    vi.useFakeTimers();
    let pointer: [number, number] = [0, 0];
    mockCommands({ bar_bench_expand: () => null, bar_pointer_position: () => pointer });

    const { rerender } = render(<Harness bench={sample()} />);
    fireEvent.pointerEnter(screen.getByRole("status"));
    rerender(<Harness bench={sample({ state: "finished", settled: 37, total: 37, durationMs: 1800 })} />);

    await act(() => vi.advanceTimersByTimeAsync(SUCCESS_DWELL_MS + FOLD_OUT_MS + 1000));
    expect(screen.getByText("Dev is ready")).toBeInTheDocument();

    pointer = [400, 300];
    await act(() => vi.advanceTimersByTimeAsync(HOVER_LEAVE_CLOSE_MS));
    await act(() => vi.advanceTimersByTimeAsync(FOLD_OUT_MS + 20));
    expect(screen.queryByText("Dev is ready")).not.toBeInTheDocument();
  });

  it("ignores stale finished benches on mount and auto-closes error banners after dwell", () => {
    vi.useFakeTimers();
    const calls = mockCommands({ bar_bench_expand: () => null });

    const stale = sample({ id: 3, state: "finished", settled: 3, total: 3, durationMs: 1200 });
    const { rerender } = render(<Harness bench={stale} />);
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
    expect(calls).toHaveLength(0);

    rerender(
      <Harness
        bench={sample({
          id: 10,
          state: "finished",
          settled: 2,
          total: 3,
          unplaced: 1,
          detail: "Figma: no window appeared",
          durationMs: 1500,
        })}
      />,
    );
    expect(screen.getByText("1 window unplaced")).toBeInTheDocument();
    act(() => {
      vi.advanceTimersByTime(ERROR_DWELL_MS + FOLD_OUT_MS + 20);
    });
    expect(screen.queryByText("1 window unplaced")).not.toBeInTheDocument();
  });

  it("pauses auto-close while keyboard focus is inside the notch and resumes on blur", () => {
    vi.useFakeTimers();
    mockCommands({ bar_bench_expand: () => null });

    const { rerender } = render(<Harness bench={null} />);
    rerender(
      <Harness
        bench={sample({
          id: 30,
          state: "finished",
          settled: 3,
          total: 3,
          failed: 1,
          detail: "Docker: not installed",
          durationMs: 1200,
        })}
      />,
    );
    const details = screen.getByRole("button", { name: /^Details/ });
    act(() => details.focus());

    act(() => {
      vi.advanceTimersByTime(ERROR_DWELL_MS + FOLD_OUT_MS + 1000);
    });
    expect(screen.getByRole("button", { name: /^Details/ })).toBeInTheDocument();

    act(() => details.blur());
    act(() => {
      vi.advanceTimersByTime(HOVER_LEAVE_CLOSE_MS + FOLD_OUT_MS + 20);
    });
    expect(screen.queryByRole("button", { name: /^Details/ })).not.toBeInTheDocument();
  });

  it("auto-closes a subsequent run even if the prior run's focused Details button was unmounted without blur", () => {
    vi.useFakeTimers();
    const calls = mockCommands({ bar_bench_expand: () => null });

    const { rerender } = render(<Harness bench={null} />);
    rerender(
      <Harness
        bench={sample({
          id: 31,
          state: "finished",
          settled: 3,
          total: 3,
          failed: 1,
          detail: "Docker: not installed",
          durationMs: 1200,
        })}

      />,
    );
    const details = screen.getByRole("button", { name: /^Details/ });
    act(() => details.focus());

    rerender(<Harness bench={sample({ id: 32, state: "running", settled: 1, total: 2, durationMs: 600 })} />);
    expect(screen.queryByRole("button", { name: /^Details/ })).not.toBeInTheDocument();
    rerender(<Harness bench={sample({ id: 32, state: "finished", settled: 2, total: 2, durationMs: 900 })} />);

    act(() => {
      vi.advanceTimersByTime(SUCCESS_DWELL_MS + FOLD_OUT_MS - 1);
    });
    expect(screen.getByText("Dev is ready")).toBeInTheDocument();
    expect(calls).not.toContainEqual({ cmd: "bar_bench_expand", payload: { expanded: false } });

    act(() => {
      vi.advanceTimersByTime(1);
    });
    expect(screen.queryByText("Dev is ready")).not.toBeInTheDocument();
    expect(calls).toContainEqual({ cmd: "bar_bench_expand", payload: { expanded: false } });
  });

  describe("from a Leader key", () => {
    const pressed = { profileId: "dev", color: 3, glyph: "ring" };
    const start = async (at = 0, before: BenchProgress | null = null, panelOpen = false) => {
      vi.useFakeTimers();
      const calls = mockCommands({ bar_bench_expand: () => null });
      const view = render(<Harness bench={before} panelOpen={panelOpen} />);
      await act(async () => {});
      await act(() => emit(BAR_BENCH_CAUGHT_EVENT, { ...pressed, at: Date.now() - at }));
      const run = (changes: Partial<BenchProgress>) => view.rerender(<Harness bench={sample({ id: 8, settled: 0, total: 3, durationMs: 0, color: 3, ...changes })} />);
      return { ...view, calls, run, tab: () => view.container.querySelector<HTMLElement>(".bench-tab") };
    };
    const pass = (ms: number) => act(() => { vi.advanceTimersByTime(ms); });

    it("drops the plate at the press, and unfolds the run's card 300 ms after it", async () => {
      const { run, tab, calls } = await start();
      const first = tab();
      expect(first).toHaveAttribute("data-phase", "caught");
      expect(first!.querySelector(".bench-plate")).toHaveClass("c3");
      expect(calls).toEqual([{ cmd: "bar_bench_expand", payload: { expanded: true } }]);
      pass(200);
      run({});
      expect(tab()).toBe(first);
      pass(99);
      expect(screen.queryByRole("status")).not.toBeInTheDocument();
      pass(1);
      expect(screen.getByRole("status")).toHaveAttribute("data-phase", "open");
      expect(tab()).toBe(first);
      expect(first).toHaveAttribute("data-phase", "leaving");
      pass(148);
      expect(tab()).toBeNull();
      expect(calls).toHaveLength(1);
    });

    it("takes off the time the press took to arrive", async () => {
      const { run, tab } = await start(20);
      expect(tab()!.style.getPropertyValue("--since")).toBe("20ms");
      run({});
      pass(279);
      expect(screen.queryByRole("status")).not.toBeInTheDocument();
      pass(1);
      expect(screen.getByRole("status")).toBeInTheDocument();
    });

    it("holds the plate for a run that begins late, then opens its card at once", async () => {
      const { run, tab } = await start();
      pass(900);
      expect(tab()).toHaveAttribute("data-phase", "caught");
      run({});
      pass(0);
      expect(screen.getByRole("status")).toBeInTheDocument();
    });

    it("lights the notch for a run that ends clean before its card opens", async () => {
      const { run, tab, container } = await start();
      pass(180);
      run({});
      pass(60);
      run({ state: "finished", settled: 3, durationMs: 60 });
      expect(tab()).toBeNull();
      expect(container.querySelector(".bench-flash")).toBeInTheDocument();
      pass(600);
      expect(screen.queryByRole("status")).not.toBeInTheDocument();
    });

    it("takes the plate back when the run cannot start, or never does", async () => {
      const { tab, calls, unmount } = await start();
      await act(() => emit(BAR_BENCH_CAUGHT_EVENT, null));
      expect(tab()).toBeNull();
      expect(calls[calls.length - 1]).toEqual({ cmd: "bar_bench_expand", payload: { expanded: false } });
      unmount();
      const silent = await start();
      pass(3000);
      expect(silent.tab()).toBeNull();
    });

    it("leaves a run that has begun alone when a later key fails", async () => {
      const { run, tab } = await start();
      run({});
      await act(() => emit(BAR_BENCH_CAUGHT_EVENT, null));
      expect(tab()).toHaveAttribute("data-phase", "caught");
      pass(300);
      expect(screen.getByRole("status")).toBeInTheDocument();
    });

    it("takes the place of the last run's card for good", async () => {
      vi.useFakeTimers();
      mockCommands({ bar_bench_expand: () => null });
      const view = render(<Harness bench={sample()} />);
      view.rerender(<Harness bench={sample({ state: "finished", settled: 37, durationMs: 2000 })} />);
      await act(async () => {});
      expect(screen.getByText("Dev is ready")).toBeInTheDocument();
      await act(() => emit(BAR_BENCH_CAUGHT_EVENT, { ...pressed, at: Date.now() }));
      expect(screen.queryByText("Dev is ready")).not.toBeInTheDocument();
      expect(view.container.querySelector(".bench-tab")).toBeInTheDocument();
      await act(() => emit(BAR_BENCH_CAUGHT_EVENT, null));
      expect(view.container.querySelector(".bench-run")).toBeNull();
    });

    it("stays out of the way of an open panel", async () => {
      const { tab } = await start(0, null, true);
      expect(tab()).toBeNull();
    });
  });
});
