import { emit } from "@tauri-apps/api/event";
import { act, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { mockCommands } from "../test/mockCommands";
import DropZoneWindow, { DROPZONE_STATE_EVENT } from "./DropZoneWindow";

const RECT = { x: 100, y: 50, width: 400, height: 300 };
const zone = () => screen.queryByTestId("dropzone");

describe("DropZoneWindow", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    window.history.replaceState(null, "", "/");
  });

  it("draws a rounded accent zone that fades in, and clears when there is none", async () => {
    mockCommands({});
    render(<DropZoneWindow />);
    expect(document.documentElement).toHaveClass("dropzone-window");
    expect(zone()).toBeNull();
    await act(() => emit(DROPZONE_STATE_EVENT, { rect: RECT, swap: true }));
    await waitFor(() => expect(zone()).not.toBeNull());
    expect(zone()).toHaveClass("dz-zone");
    expect(zone()).not.toHaveClass("dz-still");
    expect(zone()).toHaveAttribute("data-kind", "swap");
    expect(zone()).toHaveStyle({ left: "100px", top: "50px", width: "400px", height: "300px" });
    await act(() => emit(DROPZONE_STATE_EVENT, { rect: { ...RECT, width: 200 }, swap: false }));
    await waitFor(() => expect(zone()).toHaveAttribute("data-kind", "insert"));
    expect(zone()).toHaveStyle({ width: "200px" });
    await act(() => emit(DROPZONE_STATE_EVENT, { rect: null, swap: false }));
    await waitFor(() => expect(zone()).toBeNull());
  });

  it("asks for the current zone when it loads, in case it missed the event", async () => {
    window.history.replaceState(null, "", "/?window=dropzone&label=dropzone-0");
    const calls = mockCommands({ dropzone_state: () => ({ label: "dropzone-0", rect: RECT, swap: false }) });
    render(<DropZoneWindow />);
    await waitFor(() => expect(zone()).not.toBeNull());
    expect(calls.find((call) => call.cmd === "dropzone_state")?.payload).toEqual({ label: "dropzone-0" });
    expect(zone()).toHaveAttribute("data-kind", "insert");
  });

  it("fills the window where transparency is drawn solid, so the outlines cut from it show", async () => {
    mockCommands({});
    render(<DropZoneWindow />);
    await act(() => emit(DROPZONE_STATE_EVENT, { rect: RECT, swap: true, solid: true }));
    await waitFor(() => expect(screen.getByTestId("dropzone-surface")).toHaveClass("dz-solid"));
    await act(() => emit(DROPZONE_STATE_EVENT, { rect: RECT, swap: true }));
    await waitFor(() => expect(screen.getByTestId("dropzone-surface")).not.toHaveClass("dz-solid"));
  });

  it("does not fade when reduced motion is on", async () => {
    vi.stubGlobal("matchMedia", vi.fn().mockReturnValue({ matches: true }));
    mockCommands({});
    render(<DropZoneWindow />);
    await act(() => emit(DROPZONE_STATE_EVENT, { rect: RECT, swap: true }));
    await waitFor(() => expect(zone()).toHaveClass("dz-still"));
  });

  it("shows the destination layout and highlights only the zone that will receive the drop", async () => {
    mockCommands({});
    render(<DropZoneWindow />);
    const preview = {
      layout: "Halves", workspace: "Code", switchesLayout: true,
      zones: [{ rect: RECT, number: 1, occupants: 0 }, { rect: { ...RECT, x: 508 }, number: 2, occupants: 1 }],
      selected: 1,
    };
    await act(() => emit(DROPZONE_STATE_EVENT, { rect: null, swap: false, zones: preview }));
    expect(screen.getByText("Code · Halves")).toBeVisible();
    expect(screen.getByText("Drop to switch to Zones")).toBeVisible();
    expect(screen.getByText("Stack in zone 2 · 1 window").parentElement).toHaveAttribute("data-active", "true");
    expect(screen.getByText("1").parentElement).toHaveAttribute("data-active", "false");
    await act(() => emit(DROPZONE_STATE_EVENT, { rect: null, swap: false, zones: { ...preview, selected: 0 } }));
    expect(screen.getByText("Place in zone 1")).toBeVisible();
    await act(() => emit(DROPZONE_STATE_EVENT, { rect: null, swap: false }));
    expect(screen.queryByText("Place in zone 1")).not.toBeInTheDocument();
  });

  it("rounds the preview and the zones like the window that lands there", async () => {
    mockCommands({});
    render(<DropZoneWindow />);
    await act(() => emit(DROPZONE_STATE_EVENT, { rect: RECT, swap: true, radius: 0 }));
    expect(zone()).toHaveStyle({ borderRadius: "0px" });
    await act(() => emit(DROPZONE_STATE_EVENT, { rect: RECT, swap: true, radius: 16 }));
    expect(zone()).toHaveStyle({ borderRadius: "16px" });
    const zones = { layout: "Halves", workspace: null, switchesLayout: false, zones: [{ rect: RECT, number: 1, occupants: 0 }], selected: 0 };
    await act(() => emit(DROPZONE_STATE_EVENT, { rect: null, swap: false, radius: 16, zones }));
    expect(screen.getByText("Place in zone 1").parentElement).toHaveStyle({ borderRadius: "16px" });
  });

  it("keeps only the states sent to its own window", async () => {
    window.history.replaceState(null, "", "/?window=dropzone&label=dropzone-0");
    mockCommands({});
    render(<DropZoneWindow />);
    await act(() => emit(DROPZONE_STATE_EVENT, { label: "dropzone-1", rect: RECT, swap: true }));
    expect(zone()).toBeNull();
    await act(() => emit(DROPZONE_STATE_EVENT, { label: "dropzone-0", rect: RECT, swap: true }));
    await waitFor(() => expect(zone()).not.toBeNull());
  });
});
