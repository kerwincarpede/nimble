import { act, renderHook } from "@testing-library/react";
import { useEffect } from "react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { mockCommands } from "../test/mockCommands";
import type { ManagementStatus, WorkspaceSnapshot } from "./api";
import { useWorkspaceSnapshot } from "./useWorkspaceSnapshot";

let status: ManagementStatus;
let visibility: DocumentVisibilityState;

function open() {
  const calls = mockCommands({
    live_workspace_request: ({ request }) => structuredClone(request.kind === "status"
      ? status
      : { folder: "/test", revision: "r1", workspaces: [], status } as unknown as WorkspaceSnapshot),
  });
  const checks = () => calls.filter(({ payload }) => (payload as { request?: { kind: string } } | undefined)?.request?.kind === "status").length;
  let drawings = 0;
  const page = renderHook(() => {
    const shown = useWorkspaceSnapshot();
    useEffect(() => {
      drawings += 1;
    });
    return shown;
  });
  return { ...page, checks, drawings: () => drawings };
}

function turn(next: DocumentVisibilityState) {
  visibility = next;
  document.dispatchEvent(new Event("visibilitychange"));
}

const pass = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));

beforeEach(() => {
  vi.useFakeTimers();
  status = { ownership: "manager", enabled: true, displays: [], tiledWindows: 3 } as unknown as ManagementStatus;
  visibility = "visible";
  vi.spyOn(document, "visibilityState", "get").mockImplementation(() => visibility);
});

afterEach(() => {
  vi.useRealTimers();
});

it("shows a changed status at the next check and draws nothing for an equal one", async () => {
  const page = open();
  await pass(0);
  const drawn = page.drawings();
  const shown = page.result.current.snapshot;

  await pass(6000);
  expect(page.checks()).toBe(4);
  expect(page.drawings()).toBe(drawn);
  expect(page.result.current.snapshot).toBe(shown);

  status = { ...status, enabled: false };
  await pass(1500);
  expect(page.result.current.snapshot?.status.enabled).toBe(false);
});

it("asks nothing while the window is hidden and catches up as soon as it is back", async () => {
  const page = open();
  await pass(0);
  turn("hidden");
  status = { ...status, enabled: false };
  await pass(60_000);
  expect(page.checks()).toBe(0);

  await act(async () => turn("visible"));
  await pass(0);
  expect(page.checks()).toBe(1);
  expect(page.result.current.snapshot?.status.enabled).toBe(false);

  await pass(3000);
  expect(page.checks()).toBe(3);
});

it("starts checking when a window that opened hidden is first shown", async () => {
  visibility = "hidden";
  const page = open();
  await pass(10_000);
  expect(page.checks()).toBe(0);

  await act(async () => turn("visible"));
  await pass(1500);
  expect(page.checks()).toBe(2);
});
