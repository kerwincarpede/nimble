import { act } from "@testing-library/react";

export function afterNextFrame(): Promise<void> {
  return act(() => new Promise<void>((resolve) => {
    requestAnimationFrame(() => requestAnimationFrame(() => resolve()));
  }));
}
