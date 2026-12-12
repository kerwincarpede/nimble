import { act, render } from "@testing-library/react";
import { useLayoutEffect } from "react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { SHIFT_HOLD_MS, useHeldShift } from "./useHeldShift";

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

it("notices Shift pressed the moment the map is ready", () => {
  const onHold = vi.fn();
  function Map({ ready }: { ready: boolean }) {
    useHeldShift({ ready, companions: [], onHold, onKeep: () => {}, onRelease: () => {} });
    useLayoutEffect(() => {
      if (ready) document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "Shift", code: "ShiftLeft", shiftKey: true, bubbles: true }));
    }, [ready]);
    return null;
  }
  const { rerender } = render(<Map ready={false} />);
  rerender(<Map ready />);
  act(() => vi.advanceTimersByTime(SHIFT_HOLD_MS));
  expect(onHold).toHaveBeenCalledOnce();
});
