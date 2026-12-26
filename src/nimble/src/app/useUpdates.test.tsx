import { emit } from "@tauri-apps/api/event";
import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { CONFIG_CHANGED_EVENT } from "../runtime/api";
import { mockCommands, type CommandHandlers } from "../test/mockCommands";
import { CHECK_DUE_EVENT, type InstallProgress, type UpdateInfo } from "./updates";
import { CHANNEL_LOCKED, channelName, useUpdates } from "./useUpdates";

const offer = (version: string): UpdateInfo => ({ current: "0.4.0", version, date: null, changes: [] });

function backend(found: () => string | null, more: CommandHandlers = {}) {
  return mockCommands({
    app_info: () => ({ name: "Nimble", version: "0.4.0" }),
    update_channel: () => "stable",
    set_update_channel: () => null,
    fake_update: () => null,
    check_update: () => {
      const version = found();
      return version ? offer(version) : null;
    },
    ...more,
  });
}

const checks = (calls: { cmd: string }[]) => calls.filter((call) => call.cmd === "check_update").length;

afterEach(() => {
  vi.useRealTimers();
});

describe("useUpdates", () => {
  it("knows the version and channel, and keeps what the startup check finds without opening anything", async () => {
    backend(() => "0.5.0");
    const { result } = renderHook(() => useUpdates());
    expect(result.current.state).toBe("checking");
    await waitFor(() => expect(result.current.state).toBe("done"));
    expect(result.current.version).toBe("0.4.0");
    expect(result.current.channel).toBe("stable");
    expect(result.current.available?.info.version).toBe("0.5.0");
    expect(result.current.dialog).toBe(false);
  });

  it("checks again when Nimble says a check is due, not on a page timer macOS suspends, and never opens the dialog", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    let found = "0.5.0";
    const calls = backend(() => found);
    const { result } = renderHook(() => useUpdates());
    await waitFor(() => expect(result.current.available?.info.version).toBe("0.5.0"));
    found = "0.6.0";
    await act(async () => {
      await vi.advanceTimersByTimeAsync(24 * 60 * 60 * 1000);
    });
    expect(checks(calls)).toBe(1);
    await act(() => emit(CHECK_DUE_EVENT));
    expect(checks(calls)).toBe(2);
    await waitFor(() => expect(result.current.available?.info.version).toBe("0.6.0"));
    expect(result.current.dialog).toBe(false);
  });

  it("follows a channel changed in the configuration and offers what that channel has", async () => {
    let channel: "stable" | "edge" = "stable";
    const calls = backend(() => (channel === "edge" ? "0.6.0" : "0.5.0"), { update_channel: () => channel });
    const { result } = renderHook(() => useUpdates());
    await waitFor(() => expect(result.current.available?.info.version).toBe("0.5.0"));
    await act(() => emit(CONFIG_CHANGED_EVENT, { file: "settings.toml" }));
    expect(checks(calls)).toBe(1);
    channel = "edge";
    await act(() => emit(CONFIG_CHANGED_EVENT, { file: "settings.toml" }));
    await waitFor(() => expect(result.current.channel).toBe("edge"));
    await waitFor(() => expect(result.current.available?.info.version).toBe("0.6.0"));
    expect(checks(calls)).toBe(2);
    expect(result.current.dialog).toBe(false);
  });

  it("opens the dialog when the user checks, and Later only closes it", async () => {
    backend(() => "0.5.0");
    const { result } = renderHook(() => useUpdates());
    await waitFor(() => expect(result.current.state).toBe("done"));
    await act(() => result.current.check());
    expect(result.current.dialog).toBe(true);
    act(() => result.current.closeDialog());
    expect(result.current.dialog).toBe(false);
    expect(result.current.available?.info.version).toBe("0.5.0");
    act(() => result.current.openDialog());
    expect(result.current.dialog).toBe(true);
  });

  it("reports an install's progress and restarts", async () => {
    const download: { report?: (progress: InstallProgress) => void; finish?: () => void } = {};
    const calls = backend(() => "0.5.0", {
      install_update: ({ onProgress }) => {
        download.report = (progress) => onProgress.onmessage(progress);
        return new Promise<null>((resolve) => {
          download.finish = () => resolve(null);
        });
      },
      "plugin:process|restart": () => null,
    });
    const { result } = renderHook(() => useUpdates());
    await waitFor(() => expect(result.current.available).not.toBeNull());
    let installing: Promise<void> = Promise.resolve();
    act(() => {
      installing = result.current.install();
    });
    expect(result.current.dialog).toBe(true);
    expect(result.current.installing).toEqual({ downloaded: 0, total: null });
    await waitFor(() => expect(download.report).toBeDefined());
    act(() => download.report?.({ downloaded: 40, total: 100 }));
    expect(result.current.installing).toEqual({ downloaded: 40, total: 100 });
    await act(async () => {
      download.finish?.();
      await installing;
    });
    expect(calls.map((call) => call.cmd)).toContain("plugin:process|restart");
  });

  it("keeps the update and says why an install failed", async () => {
    backend(() => "0.5.0", {
      install_update: () => {
        throw "The update could not be installed: bad signature";
      },
    });
    const { result } = renderHook(() => useUpdates());
    await waitFor(() => expect(result.current.available).not.toBeNull());
    await act(() => result.current.install());
    expect(result.current.installing).toBeNull();
    expect(result.current.installError).toBe("The update could not be installed: bad signature");
    expect(result.current.available?.info.version).toBe("0.5.0");
  });

  it("opens the Updates window again when an install fails after it was closed", async () => {
    let fail: (reason: string) => void = () => {};
    backend(() => "0.5.0", { install_update: () => new Promise<null>((_, reject) => (fail = reject)) });
    const { result } = renderHook(() => useUpdates());
    await waitFor(() => expect(result.current.available).not.toBeNull());
    let installing: Promise<void> | undefined;
    act(() => { installing = result.current.install(); });
    act(() => result.current.closeDialog());
    expect(result.current.dialog).toBe(false);
    await act(async () => {
      fail("The update could not be downloaded: offline");
      await installing;
    });
    expect(result.current.dialog).toBe(true);
    expect(result.current.installError).toBe("The update could not be downloaded: offline");
  });

  it("finishes a fake install without restarting, and offers nothing more", async () => {
    const calls = mockCommands({
      app_info: () => ({ name: "Nimble", version: "0.4.0" }),
      update_channel: () => "stable",
      fake_update: () => offer("99.0.0"),
      install_update: () => null,
    });
    const { result } = renderHook(() => useUpdates());
    await waitFor(() => expect(result.current.available?.fake).toBe(true));
    await act(() => result.current.install());
    expect(result.current.available).toBeNull();
    expect(result.current.dialog).toBe(false);
    expect(calls.map((call) => call.cmd)).not.toContain("plugin:process|restart");
  });

  it("does nothing when there is no update to install", async () => {
    const calls = backend(() => null);
    const { result } = renderHook(() => useUpdates());
    await waitFor(() => expect(result.current.state).toBe("done"));
    await act(() => result.current.install());
    expect(calls.map((call) => call.cmd)).not.toContain("install_update");
  });

  it("saves a new channel, forgets the old offer and checks the new one", async () => {
    let found: string | null = null;
    const calls = backend(() => found);
    const { result } = renderHook(() => useUpdates());
    await waitFor(() => expect(result.current.state).toBe("done"));
    found = "0.5.0";
    await act(() => result.current.setChannel("edge"));
    expect(result.current.channel).toBe("edge");
    expect(result.current.available?.info.version).toBe("0.5.0");
    expect(calls).toContainEqual({ cmd: "set_update_channel", payload: { channel: "edge" } });
    expect(checks(calls)).toBe(2);
  });

  it("refuses a channel change during an install, and still says why that install failed", async () => {
    let fail: (reason: string) => void = () => {};
    const calls = backend(() => "0.5.0", {
      install_update: () => new Promise<null>((_, reject) => (fail = reject)),
    });
    const { result } = renderHook(() => useUpdates());
    await waitFor(() => expect(result.current.available).not.toBeNull());
    let installing: Promise<void> = Promise.resolve();
    act(() => {
      installing = result.current.install();
    });
    await act(() => expect(result.current.setChannel("edge")).rejects.toBe(CHANNEL_LOCKED));
    expect(result.current.channel).toBe("stable");
    expect(calls.map((call) => call.cmd)).not.toContain("set_update_channel");
    await act(async () => {
      fail("bad signature");
      await installing;
    });
    expect(result.current.installError).toBe("bad signature");
    expect(result.current.available?.info.version).toBe("0.5.0");
    await act(() => result.current.setChannel("edge"));
    expect(result.current.channel).toBe("edge");
  });

  it("starts no install while a channel change is being saved", async () => {
    let finish: () => void = () => {};
    const calls = backend(() => "0.5.0", {
      set_update_channel: () => new Promise<null>((resolve) => (finish = () => resolve(null))),
    });
    const { result } = renderHook(() => useUpdates());
    await waitFor(() => expect(result.current.available).not.toBeNull());
    let switching: Promise<void> = Promise.resolve();
    act(() => {
      switching = result.current.setChannel("edge");
    });
    await act(() => result.current.install());
    expect(calls.map((call) => call.cmd)).not.toContain("install_update");
    await act(async () => {
      finish();
      await switching;
    });
    expect(result.current.channel).toBe("edge");
    expect(checks(calls)).toBe(2);
  });

  it("keeps a failed install's error when a check from before the install ends after it", async () => {
    let answer: (found: UpdateInfo | null) => void = () => {};
    let held = false;
    backend(() => null, {
      check_update: () => (held ? new Promise<UpdateInfo | null>((resolve) => (answer = resolve)) : offer("0.5.0")),
      install_update: () => {
        throw "bad signature";
      },
    });
    const { result } = renderHook(() => useUpdates());
    await waitFor(() => expect(result.current.available).not.toBeNull());
    held = true;
    let checking: Promise<void> = Promise.resolve();
    await act(async () => {
      checking = result.current.check();
    });
    expect(result.current.state).toBe("checking");
    await act(() => result.current.install());
    await act(async () => {
      answer(null);
      await checking;
    });
    expect(result.current.installError).toBe("bad signature");
    expect(result.current.available?.info.version).toBe("0.5.0");
    expect(result.current.state).toBe("done");
  });

  it("keeps the channel when it cannot be saved", async () => {
    backend(() => null, {
      set_update_channel: () => {
        throw "Could not save the update channel: read-only";
      },
    });
    const { result } = renderHook(() => useUpdates());
    await waitFor(() => expect(result.current.state).toBe("done"));
    await act(() => expect(result.current.setChannel("edge")).rejects.toBe("Could not save the update channel: read-only"));
    expect(result.current.channel).toBe("stable");
  });

  it("says why a check failed, and offers nothing", async () => {
    backend(() => {
      throw "Could not check for updates: offline";
    });
    const { result } = renderHook(() => useUpdates());
    await waitFor(() => expect(result.current.state).toBe("failed"));
    expect(result.current.error).toBe("Could not check for updates: offline");
    expect(result.current.available).toBeNull();
    expect(result.current.dialog).toBe(false);
  });

  it("falls back to Stable when the channel cannot be read", async () => {
    backend(() => null, {
      update_channel: () => {
        throw new Error("no channel");
      },
    });
    const { result } = renderHook(() => useUpdates());
    await waitFor(() => expect(result.current.channel).toBe("stable"));
  });

  it("names the channels", () => {
    expect(channelName("stable")).toBe("Stable");
    expect(channelName("edge")).toBe("Edge");
  });
});
