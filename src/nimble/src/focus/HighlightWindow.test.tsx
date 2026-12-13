import { emit } from "@tauri-apps/api/event";
import { act, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { mockCommands } from "../test/mockCommands";
import { HIGHLIGHT_STATE_EVENT } from "./api";
import { DEFAULT_HIGHLIGHT, type HighlightState } from "./highlight";
import HighlightWindow from "./HighlightWindow";

const RECT = { x: 100, y: 50, width: 400, height: 300 };

function state(changes: Partial<HighlightState> = {}): HighlightState {
  return { visible: true, rect: RECT, settings: { ...DEFAULT_HIGHLIGHT, enabled: true }, deskColor: null, signal: null, solid: false, serial: 1, ...changes };
}

function start(initial: HighlightState) {
  const calls = mockCommands({
    runtime_request: () => "macos",
    highlight_request: ({ request }) => {
      if (request.kind !== "state") throw new Error(`Unexpected ${request.kind}`);
      return initial;
    },
  });
  render(<HighlightWindow />);
  return calls;
}

const mark = () => screen.queryByTestId("highlight-mark");

describe("HighlightWindow", () => {
  it("asks for the state on start and frames the focused window outside its edge", async () => {
    const calls = start(state());
    await waitFor(() => expect(mark()).not.toBeNull());
    expect(calls.some((call) => call.cmd === "highlight_request")).toBe(true);
    expect(document.documentElement).toHaveClass("highlight-window");
    expect(mark()).toHaveClass("hl-frame", "hl-jump");
    expect(mark()).toHaveStyle({ left: "98px", top: "48px", width: "404px", height: "304px" });
    expect(mark()?.style.getPropertyValue("--hl-color")).toBe("var(--accent)");
  });

  it("follows each change: amber for a leader, dashed when paused, hidden with nothing focused", async () => {
    start(state());
    await waitFor(() => expect(mark()).not.toBeNull());
    await act(() => emit(HIGHLIGHT_STATE_EVENT, state({ signal: "leader", serial: 2 })));
    await waitFor(() => expect(mark()?.style.getPropertyValue("--hl-color")).toBe("var(--signal)"));
    expect(mark()).toHaveClass("hl-leader");
    await act(() => emit(HIGHLIGHT_STATE_EVENT, state({ signal: "paused" })));
    await waitFor(() => expect(mark()).toHaveClass("hl-paused"));
    await act(() => emit(HIGHLIGHT_STATE_EVENT, state({ moving: true, rect: { x: 300, y: 50, width: 400, height: 300 } })));
    await waitFor(() => expect(mark()).toHaveClass("hl-moving"));
    expect(mark()).toHaveStyle({ left: "298px" });
    await act(() => emit(HIGHLIGHT_STATE_EVENT, state({ moving: false })));
    await waitFor(() => expect(mark()).not.toHaveClass("hl-moving"));
    await act(() => emit(HIGHLIGHT_STATE_EVENT, state({ visible: false })));
    await waitFor(() => expect(mark()).toBeNull());
    await act(() => emit(HIGHLIGHT_STATE_EVENT, state({ rect: null })));
    expect(mark()).toBeNull();
  });

  it("keeps the frame in view around a window that fills the display", async () => {
    start(state({ rect: { x: 0, y: 0, width: window.innerWidth, height: window.innerHeight } }));
    await waitFor(() => expect(mark()).not.toBeNull());
    expect(mark()).toHaveStyle({ left: "0px", top: "0px", width: `${window.innerWidth}px`, height: `${window.innerHeight}px` });
    await act(() => emit(HIGHLIGHT_STATE_EVENT, state({ rect: { x: -200, y: 0, width: 400, height: 300 } })));
    await waitFor(() => expect(mark()).toHaveStyle({ left: "-202px", top: "0px", width: "404px", height: "302px" }));
  });

  it("fills its own window on macOS and hides when the mark is disabled", async () => {
    start(state({ fill: 64, rect: null }));
    await waitFor(() => expect(mark()).not.toBeNull());
    expect(mark()).toHaveStyle({ left: "62px", top: "62px", right: "62px", bottom: "62px" });
    expect(mark()).toHaveClass("hl-moving");
    await act(() => emit(HIGHLIGHT_STATE_EVENT, state({ mark: false })));
    await waitFor(() => expect(mark()).toBeNull());
  });

  it("keeps only the states sent to its own window", async () => {
    window.history.replaceState(null, "", "/?window=highlight&label=highlight-0");
    try {
      start(state());
      await waitFor(() => expect(mark()).not.toBeNull());
      await act(() => emit(HIGHLIGHT_STATE_EVENT, state({ label: "highlight-mark", fill: 64 })));
      expect(mark()).toHaveStyle({ left: "98px" });
      await act(() => emit(HIGHLIGHT_STATE_EVENT, state({ label: "highlight-0", visible: false })));
      await waitFor(() => expect(mark()).toBeNull());
    } finally {
      window.history.replaceState(null, "", "/");
    }
  });

  it("draws aura in the desk's colour, solid without a compositor", async () => {
    start(state({ settings: { ...DEFAULT_HIGHLIGHT, enabled: true, mark: "aura", color: "desk", placement: "inside" }, deskColor: "var(--c2)", solid: true }));
    await waitFor(() => expect(mark()).not.toBeNull());
    expect(mark()).toHaveClass("hl-aura", "hl-solid");
    expect(mark()).toHaveStyle({ left: "100px", top: "50px" });
    expect(mark()?.style.getPropertyValue("--hl-color")).toBe("var(--c2)");
    expect(mark()?.style.getPropertyValue("--hl-o")).toBe("1");
  });

  it("draws nothing while the highlight is off", async () => {
    start(state({ settings: { ...DEFAULT_HIGHLIGHT, enabled: false } }));
    await waitFor(() => expect(mark()).toBeNull());
  });

  it("reuses the mark element across focus moves", async () => {
    start(state({ serial: 1 }));
    await waitFor(() => expect(mark()).not.toBeNull());
    const first = mark();
    await act(() => emit(HIGHLIGHT_STATE_EVENT, state({ rect: { x: 200, y: 120, width: 300, height: 200 }, serial: 2 })));
    await waitFor(() => expect(mark()).toHaveStyle({ left: "198px", top: "118px", width: "304px", height: "204px" }));
    expect(mark()).toBe(first);
  });
});
