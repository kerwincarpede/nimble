import { act } from "@testing-library/react";
import { vi } from "vitest";

export function stopClock() {
  vi.useFakeTimers();
  vi.stubGlobal("jest", { advanceTimersByTime: (ms: number) => vi.advanceTimersByTime(ms) });
}

export function startClock() {
  vi.unstubAllGlobals();
  vi.useRealTimers();
}

export const passTime = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));
