import { act, renderHook } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { useNarrowerThan } from "./useNarrowerThan";

const width = window.innerWidth;
afterEach(() => {
  vi.unstubAllGlobals();
  window.innerWidth = width;
});

it("corrects a width read before the window was laid out, without a resize event", () => {
  let report: (width: number) => void = () => {};
  const disconnect = vi.fn();
  vi.stubGlobal("ResizeObserver", class {
    constructor(callback: ResizeObserverCallback) {
      report = (size) => callback([{ contentRect: { width: size } } as ResizeObserverEntry], this as unknown as ResizeObserver);
    }
    observe() {}
    disconnect = disconnect;
  });
  window.innerWidth = 0;
  const { result, unmount } = renderHook(() => useNarrowerThan(1000));
  expect(result.current).toBe(true);
  act(() => report(1480));
  expect(result.current).toBe(false);
  unmount();
  expect(disconnect).toHaveBeenCalled();
});

it("follows resize events without ResizeObserver", () => {
  vi.stubGlobal("ResizeObserver", undefined);
  window.innerWidth = 1200;
  const { result } = renderHook(() => useNarrowerThan(1000));
  expect(result.current).toBe(false);
  window.innerWidth = 600;
  act(() => { window.dispatchEvent(new Event("resize")); });
  expect(result.current).toBe(true);
});
