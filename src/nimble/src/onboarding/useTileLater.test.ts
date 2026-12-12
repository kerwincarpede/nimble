import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ManagementStatus } from "../live-workspaces/api";
import { mockCommands } from "../test/mockCommands";
import { tileLater, tilesLater } from "./dismissed";
import { useTileLater } from "./useTileLater";

function backend() {
  const state = { permission: false, enabled: 0 };
  mockCommands({
    live_workspace_request: ({ request }) => {
      if (request.kind === "status") return { ownership: state.permission ? "disabled" : "permissionRequired", enabled: false, permission: state.permission, workspaceMode: "focus", displays: [] } as ManagementStatus;
      if (request.kind === "manage") {
        state.enabled += 1;
        return null as never;
      }
      throw new Error(`Unexpected ${request.kind}`);
    },
  });
  return state;
}

describe("useTileLater", () => {
  beforeEach(() => {
    localStorage.clear();
    vi.useFakeTimers();
  });
  afterEach(() => vi.useRealTimers());

  it("turns tiling on once the permission arrives, and only once", async () => {
    const state = backend();
    tileLater(true);
    renderHook(() => useTileLater());
    await act(() => vi.advanceTimersByTimeAsync(5000));
    expect(state.enabled).toBe(0);
    state.permission = true;
    await act(() => vi.advanceTimersByTimeAsync(6000));
    expect(state.enabled).toBe(1);
    expect(tilesLater()).toBe(false);
  });

  it("leaves management alone for someone who never asked setup for it", async () => {
    const state = backend();
    state.permission = true;
    renderHook(() => useTileLater());
    await act(() => vi.advanceTimersByTimeAsync(6000));
    expect(state.enabled).toBe(0);
  });
});
