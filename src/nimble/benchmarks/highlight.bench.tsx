import { emit } from "@tauri-apps/api/event";
import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import { expect, test } from "vitest";
import { HIGHLIGHT_STATE_EVENT } from "../src/focus/api";
import { DEFAULT_HIGHLIGHT, type HighlightRect, type HighlightState } from "../src/focus/highlight";
import HighlightWindow from "../src/focus/HighlightWindow";
import { mockCommands } from "../src/test/mockCommands";

/** Twelve tiled windows on a 1512 × 945 display, three rows of four. */
const tiles: HighlightRect[] = Array.from({ length: 12 }, (_, index) => ({
  x: (index % 4) * 378, y: Math.floor(index / 4) * 315, width: 370, height: 307,
}));

function state(serial: number): HighlightState {
  return {
    visible: true,
    rect: tiles[serial % tiles.length],
    settings: { ...DEFAULT_HIGHLIGHT, enabled: true, dimOthers: 30 },
    deskColor: null,
    signal: null,
    solid: false,
    dim: true,
    serial,
  };
}

test("Focus highlight follows focus", async ({ bench }) => {
  mockCommands({
    runtime_request: () => "macos",
    highlight_request: () => state(0),
  });
  render(<HighlightWindow />);
  const mark = () => screen.queryByTestId("highlight-mark");
  await waitFor(() => expect(mark()).not.toBeNull());

  let serial = 0;
  // Each run moves focus across every tile once, as a person walking focus round a layout.
  const walk = async () => {
    for (let step = 0; step < tiles.length; step += 1) {
      serial += 1;
      await act(() => emit(HIGHLIGHT_STATE_EVENT, state(serial)));
    }
  };
  await walk();
  const last = tiles[serial % tiles.length];
  expect(mark()).toHaveStyle({ left: `${last.x - DEFAULT_HIGHLIGHT.width}px`, top: `${last.y - DEFAULT_HIGHLIGHT.width}px` });
  expect(screen.getByTestId("highlight-dim")).toBeInTheDocument();

  try {
    await bench("highlight/follow-focus", walk).run();
  } finally {
    cleanup();
  }
});
