import { emit } from "@tauri-apps/api/event";
import { act, renderHook } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { mockCommands } from "../test/mockCommands";
import { CONFIG_CHANGED_EVENT } from "./api";
import { useConfigReload, useLatestReply, usePageEvent } from "./usePageEvent";

const EVENT = "test://heard";

function countListens() {
  const internals = (window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, ...rest: unknown[]) => Promise<unknown> } }).__TAURI_INTERNALS__;
  const { invoke } = internals;
  let count = 0;
  internals.invoke = (cmd, ...rest) => {
    if (cmd === "plugin:event|listen") count += 1;
    return invoke(cmd, ...rest);
  };
  return () => count;
}

describe("usePageEvent", () => {
  it("hands each event to the latest handler without listening again", async () => {
    mockCommands({});
    const listens = countListens();
    const heard: string[] = [];
    const { rerender } = renderHook(({ tag }) => usePageEvent<string>(EVENT, ({ payload }) => heard.push(`${tag}:${payload}`)), { initialProps: { tag: "first" } });
    await act(async () => {});
    await act(() => emit(EVENT, "a"));
    rerender({ tag: "second" });
    await act(() => emit(EVENT, "b"));
    expect(heard).toEqual(["first:a", "second:b"]);
    expect(listens()).toBe(1);
  });

  it("stops listening when the page closes", async () => {
    mockCommands({});
    const handler = vi.fn();
    const { unmount } = renderHook(() => usePageEvent(EVENT, handler));
    await act(async () => {});
    unmount();
    await act(() => emit(EVENT, "late"));
    expect(handler).not.toHaveBeenCalled();
  });

  it("stops listening when the page closes before the listener is ready", async () => {
    mockCommands({});
    const handler = vi.fn();
    const { unmount } = renderHook(() => usePageEvent(EVENT, handler));
    unmount();
    await act(async () => {});
    await act(() => emit(EVENT, "late"));
    expect(handler).not.toHaveBeenCalled();
  });

  it("listens only while enabled", async () => {
    mockCommands({});
    const handler = vi.fn();
    const { rerender } = renderHook(({ on }) => usePageEvent(EVENT, handler, on), { initialProps: { on: false } });
    await act(async () => {});
    await act(() => emit(EVENT, "off"));
    rerender({ on: true });
    await act(async () => {});
    await act(() => emit(EVENT, "on"));
    expect(handler).toHaveBeenCalledTimes(1);
    expect(handler.mock.calls[0][0]).toMatchObject({ payload: "on" });
  });
});

describe("useConfigReload", () => {
  it("passes the change on a config event, null on focus, and nothing once closed", async () => {
    mockCommands({});
    const reload = vi.fn();
    const { unmount } = renderHook(() => useConfigReload(reload, { focus: true }));
    await act(async () => {});
    await act(() => emit(CONFIG_CHANGED_EVENT, { revision: "r2", file: "settings" }));
    await act(() => emit(CONFIG_CHANGED_EVENT));
    act(() => {
      window.dispatchEvent(new Event("focus"));
    });
    expect(reload.mock.calls).toEqual([[{ revision: "r2", file: "settings" }], [{}], [null]]);

    unmount();
    window.dispatchEvent(new Event("focus"));
    await act(() => emit(CONFIG_CHANGED_EVENT, { revision: "r3" }));
    expect(reload).toHaveBeenCalledTimes(3);
  });

  it("ignores focus unless asked", async () => {
    mockCommands({});
    const reload = vi.fn();
    renderHook(() => useConfigReload(reload));
    await act(async () => {});
    act(() => {
      window.dispatchEvent(new Event("focus"));
    });
    expect(reload).not.toHaveBeenCalled();
  });
});

describe("useLatestReply", () => {
  it("keeps only the newest request, and none from before a settle", () => {
    const { result, rerender } = renderHook(() => useLatestReply());
    const first = result.current.ask();
    const second = result.current.ask();
    expect(first()).toBe(false);
    expect(second()).toBe(true);
    rerender();
    result.current.settle();
    expect(second()).toBe(false);
  });
});
