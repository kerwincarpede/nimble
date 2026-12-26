import { emit } from "@tauri-apps/api/event";
import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { CONFIG_CHANGED_EVENT } from "../runtime/api";
import { mockCommands } from "../test/mockCommands";
import { mockWorkspaceConfig } from "../test/mockWorkspaceConfig";
import type { Profile, WorkspaceConfig, WorkspaceRequest, WorkspaceSnapshot } from "./api";
import { useWorkspaceStore } from "./useWorkspaces";

const profile = (id: string, name: string): Profile => ({ id, name, items: [] });

function snapshot(profiles: Profile[], revision: string): WorkspaceSnapshot {
  return { folder: "/config", revision, recoveredFrom: null, config: { profiles }, profileErrors: {} };
}

type SaveRequest = Extract<WorkspaceRequest, { kind: "save" }>;

interface Backend {
  load?: () => WorkspaceSnapshot | Promise<WorkspaceSnapshot>;
  save?: (request: SaveRequest) => WorkspaceSnapshot | Promise<WorkspaceSnapshot>;
}

const echo = (request: SaveRequest) => snapshot(request.config.profiles, `${request.basedOn}+`);

function start(backend: Backend = {}) {
  const calls = mockCommands({
    workspace_request: ({ request }) => {
      if (request.kind === "load") return (backend.load ?? (() => snapshot([profile("desk", "Desk")], "rev-1")))();
      if (request.kind === "save") return (backend.save ?? echo)(request);
      throw new Error(`Unexpected ${request.kind}`);
    },
  });
  const hook = renderHook(() => useWorkspaceStore());
  const requests = () => calls.filter(({ cmd }) => cmd === "workspace_request").map(({ payload }) => (payload as { request: WorkspaceRequest }).request);
  const saves = () => requests().filter((request): request is SaveRequest => request.kind === "save");
  const loads = () => requests().filter(({ kind }) => kind === "load").length;
  return { ...hook, saves, loads };
}

async function loadedStore(backend: Backend = {}) {
  const store = start(backend);
  await waitFor(() => expect(store.result.current.snapshot).not.toBeNull());
  return store;
}

const rename = (name: string) => (profiles: Profile[]) => profiles.map((p) => (p.id === "desk" ? { ...p, name } : p));
const names = (config: WorkspaceConfig) => config.profiles.map(({ name }) => name);

afterEach(() => {
  vi.useRealTimers();
});

describe("useWorkspaceStore", () => {
  it("loads the saved profiles", async () => {
    const { result } = await loadedStore();
    expect(result.current.profiles).toEqual([profile("desk", "Desk")]);
    expect(result.current.snapshot?.revision).toBe("rev-1");
    expect(result.current.save).toEqual({ state: "saved" });
    expect(result.current.error).toBeNull();
  });

  it("reports a load that fails and saves nothing until one succeeds", async () => {
    const { result, saves } = start({
      load: () => {
        throw new Error("The folder is gone.");
      },
    });
    await waitFor(() => expect(result.current.error).toContain("The folder is gone."));
    let reloaded: WorkspaceSnapshot | null = snapshot([], "x");
    await act(async () => {
      reloaded = await result.current.reload();
    });
    expect(reloaded).toBeNull();
    act(() => result.current.change(rename("Code")));
    expect(result.current.profiles).toEqual([]);
    expect(saves()).toEqual([]);
  });

  it("shows a change at once and saves it against the loaded revision", async () => {
    const { result, saves } = await loadedStore();
    act(() => result.current.change(rename("Code")));
    expect(result.current.profiles[0].name).toBe("Code");
    await waitFor(() => expect(result.current.save).toEqual({ state: "saved" }));
    expect(saves()).toEqual([{ kind: "save", config: { profiles: [profile("desk", "Code")] }, folder: "/config", basedOn: "rev-1" }]);
    expect(result.current.snapshot?.revision).toBe("rev-1+");
  });

  it("does not save a change that changes nothing", async () => {
    const { result, saves } = await loadedStore();
    act(() => result.current.change((profiles) => profiles));
    expect(result.current.save).toEqual({ state: "saved" });
    expect(saves()).toEqual([]);
  });

  it("saves quick changes to a Bench beside one that needs fixing", async () => {
    const damaged = { ...profile("bad", "Bad"), disabledItems: ["missing"] };
    const fresh = (request: SaveRequest) => structuredClone(echo(request));
    const pending: (() => void)[] = [];
    const { result, saves } = await loadedStore({
      load: () => snapshot([profile("desk", "Desk"), damaged], "rev-1"),
      save: (request) => new Promise((resolve) => pending.push(() => resolve(fresh(request)))),
    });
    act(() => result.current.change(rename("One")));
    act(() => result.current.change(rename("Two")));
    for (const count of [1, 2]) {
      await waitFor(() => expect(saves()).toHaveLength(count));
      await act(async () => pending.shift()?.());
    }
    await waitFor(() => expect(result.current.save).toEqual({ state: "saved" }));
    expect(names(saves()[1].config)).toEqual(["Two", "Bad"]);
  });

  it("saves changes one at a time, each on the revision the last produced", async () => {
    const pending: { request: SaveRequest; finish: () => void }[] = [];
    const { result, saves } = await loadedStore({
      save: (request) =>
        new Promise((resolve) => {
          pending.push({ request, finish: () => resolve(echo(request)) });
        }),
    });

    act(() => result.current.change(rename("One")));
    await waitFor(() => expect(saves()).toHaveLength(1));
    expect(result.current.save).toEqual({ state: "saving" });

    act(() => result.current.change(rename("Two")));
    act(() => result.current.change(rename("Three")));
    expect(saves()).toHaveLength(1);
    expect(result.current.profiles[0].name).toBe("Three");

    await act(async () => pending[0].finish());
    expect(result.current.profiles[0].name).toBe("Three");
    await waitFor(() => expect(saves()).toHaveLength(2));
    expect(saves()[1].basedOn).toBe("rev-1+");
    expect(names(saves()[1].config)).toEqual(["Three"]);

    await act(async () => pending[1].finish());
    await waitFor(() => expect(result.current.save).toEqual({ state: "saved" }));
    expect(result.current.snapshot?.revision).toBe("rev-1++");
    expect(saves()).toHaveLength(2);
  });

  it("waits for typing to pause before a quiet change saves", async () => {
    const { result, saves } = await loadedStore();
    vi.useFakeTimers();
    act(() => result.current.change(rename("C"), { quiet: true }));
    expect(result.current.save).toEqual({ state: "saving" });
    await act(() => vi.advanceTimersByTimeAsync(300));
    act(() => result.current.change(rename("Co"), { quiet: true }));
    await act(() => vi.advanceTimersByTimeAsync(449));
    expect(saves()).toEqual([]);
    expect(result.current.profiles[0].name).toBe("Co");

    await act(() => vi.advanceTimersByTimeAsync(1));
    expect(saves()).toHaveLength(1);
    expect(names(saves()[0].config)).toEqual(["Co"]);
    expect(result.current.save).toEqual({ state: "saved" });
  });

  it("stays pending when a save finishes ahead of a newer quiet edit", async () => {
    const pending: Array<() => void> = [];
    const { result, saves } = await loadedStore({
      save: (request) => new Promise((resolve) => {
        pending.push(() => resolve(echo(request)));
      }),
    });
    vi.useFakeTimers();

    act(() => result.current.change(rename("First")));
    await act(async () => {});
    expect(saves()).toHaveLength(1);
    act(() => result.current.change(rename("Latest"), { quiet: true }));
    await act(async () => pending[0]());

    expect(result.current.snapshot?.config.profiles[0].name).toBe("First");
    expect(result.current.profiles[0].name).toBe("Latest");
    expect(result.current.save).toEqual({ state: "saving" });
    await act(() => vi.advanceTimersByTimeAsync(449));
    expect(saves()).toHaveLength(1);

    await act(() => vi.advanceTimersByTimeAsync(1));
    expect(saves()[1]).toMatchObject({ basedOn: "rev-1+", config: { profiles: [{ name: "Latest" }] } });
    expect(result.current.save).toEqual({ state: "saving" });
    await act(async () => pending[1]());
    expect(result.current.snapshot?.config.profiles[0].name).toBe("Latest");
    expect(result.current.save).toEqual({ state: "saved" });
  });

  it("holds back an invalid profile, shown with its problem, until it is fixed", async () => {
    const { result, saves } = await loadedStore();
    act(() => result.current.change(rename("  ")));
    expect(result.current.save).toMatchObject({ state: "waiting", problem: "Give the Bench a name." });
    expect(result.current.profiles[0].name).toBe("  ");
    expect(saves()).toEqual([]);

    act(() => result.current.change(rename("Desk 2")));
    await waitFor(() => expect(result.current.save).toEqual({ state: "saved" }));
    expect(saves()).toHaveLength(1);
    expect(names(saves()[0].config)).toEqual(["Desk 2"]);
  });

  it("keeps edits after an outside change until they are discarded", async () => {
    let loads = 0;
    const { result } = await loadedStore({
      load: () => {
        loads += 1;
        return loads === 1 ? snapshot([profile("desk", "Desk")], "rev-1") : snapshot([profile("desk", "Outside")], "rev-4");
      },
      save: () => {
        throw new Error("The configuration changed outside Nimble.");
      },
    });
    act(() => result.current.change(rename("Mine")));
    await waitFor(() => expect(result.current.save.state).toBe("failed"));
    expect(result.current.save).toEqual({ state: "failed", message: expect.stringContaining("changed outside Nimble") });
    expect(result.current.profiles[0].name).toBe("Mine");
    expect(result.current.snapshot?.revision).toBe("rev-1");
    await act(async () => { await result.current.discard(); });
    expect(result.current.profiles[0].name).toBe("Outside");
    expect(result.current.snapshot?.revision).toBe("rev-4");
  });

  it("ends a save refused over a broken file once a reload finds it readable again", async () => {
    let current: WorkspaceSnapshot = { ...snapshot([profile("desk", "Desk")], "rev-1"), recoveredFrom: "workspaces.toml has a mistake." };
    const { result } = await loadedStore({
      load: () => current,
      save: (request) => {
        if (current.recoveredFrom) throw new Error("workspaces.toml has a mistake. Nimble saves nothing to it until then.");
        return echo(request);
      },
    });
    act(() => result.current.change(rename("Mine")));
    await waitFor(() => expect(result.current.save.state).toBe("failed"));
    await act(() => emit(CONFIG_CHANGED_EVENT, { revision: "rev-1b" }));
    expect(result.current.save.state).toBe("failed");
    current = snapshot([profile("desk", "Desk")], "rev-2");
    await act(() => emit(CONFIG_CHANGED_EVENT, { revision: "rev-2" }));
    await waitFor(() => expect(result.current.save).toEqual({ state: "saved" }));
    expect(result.current.snapshot?.recoveredFrom).toBeNull();
    expect(result.current.profiles[0].name).toBe("Mine");
  });

  it("keeps the edit on screen when a save fails and the file cannot be read", async () => {
    let loads = 0;
    const { result } = await loadedStore({
      load: () => {
        loads += 1;
        if (loads > 1) throw new Error("Unreadable");
        return snapshot([profile("desk", "Desk")], "rev-1");
      },
      save: () => {
        throw new Error("Disk full");
      },
    });
    act(() => result.current.change(rename("Mine")));
    await waitFor(() => expect(result.current.save).toEqual({ state: "failed", message: expect.stringContaining("Disk full") }));
    await waitFor(() => expect(loads).toBe(2));
    expect(result.current.profiles[0].name).toBe("Mine");
  });

  it("follows an outside change, but not over edits still to save", async () => {
    let current = snapshot([profile("desk", "Desk")], "rev-1");
    const { result, loads } = await loadedStore({ load: () => current });
    expect(loads()).toBe(1);

    await act(() => emit(CONFIG_CHANGED_EVENT, { revision: "rev-1" }));
    expect(loads()).toBe(1);

    current = snapshot([profile("desk", "Outside")], "rev-2");
    await act(() => emit(CONFIG_CHANGED_EVENT, { revision: "rev-2" }));
    await waitFor(() => expect(result.current.profiles[0].name).toBe("Outside"));

    vi.useFakeTimers();
    act(() => result.current.change(rename("Typing"), { quiet: true }));
    current = snapshot([profile("desk", "Elsewhere")], "rev-3");
    let reloaded: WorkspaceSnapshot | null = null;
    await act(async () => {
      reloaded = await result.current.reload();
    });
    expect(reloaded).toEqual(current);
    expect(result.current.profiles[0].name).toBe("Typing");
    expect(result.current.snapshot?.revision).toBe("rev-2");
  });

  it("carries an edit still to save onto the revision a Leader Cuts save made", async () => {
    let current = snapshot([profile("desk", "Desk")], "rev-1");
    const { result, saves } = await loadedStore({ load: () => current });
    act(() => result.current.change(rename(" ")));
    await waitFor(() => expect(result.current.save.state).toBe("waiting"));
    current = snapshot([profile("desk", "Desk")], "rev-2");
    await act(() => emit(CONFIG_CHANGED_EVENT, { revision: "rev-2" }));
    await waitFor(() => expect(result.current.snapshot?.revision).toBe("rev-2"));
    act(() => result.current.change(rename("Studio")));
    await waitFor(() => expect(saves()).toHaveLength(1));
    expect(saves()[0].basedOn).toBe("rev-2");
    expect(result.current.profiles[0].name).toBe("Studio");
  });

  it("reloads when the window gets focus, and stops when it unmounts", async () => {
    let current = snapshot([profile("desk", "Desk")], "rev-1");
    const { result, loads, saves, unmount } = await loadedStore({ load: () => current });
    current = snapshot([profile("desk", "Focused")], "rev-2");
    act(() => {
      window.dispatchEvent(new Event("focus"));
    });
    await waitFor(() => expect(result.current.profiles[0].name).toBe("Focused"));
    expect(loads()).toBe(2);

    vi.useFakeTimers();
    act(() => result.current.change(rename("Typing"), { quiet: true }));
    unmount();
    await act(async () => {});
    window.dispatchEvent(new Event("focus"));
    await act(() => emit(CONFIG_CHANGED_EVENT, { revision: "rev-9" }));
    await act(() => vi.advanceTimersByTimeAsync(1000));
    expect(loads()).toBe(2);
    expect(saves()).toEqual([]);
  });
});

describe("useWorkspaceStore with late replies", () => {
  async function open() {
    const config = mockWorkspaceConfig({ benches: { ...snapshot([profile("desk", "Desk")], "w1") } });
    const calls = mockCommands({
      workspace_request: config.benches(({ request }) => {
        throw new Error(`Unexpected ${request.kind}`);
      }),
    });
    const hook = renderHook(() => useWorkspaceStore());
    await waitFor(() => expect(hook.result.current.snapshot).not.toBeNull());
    const saves = () => calls
      .filter(({ cmd }) => cmd === "workspace_request")
      .map(({ payload }) => (payload as { request: WorkspaceRequest }).request)
      .filter((request): request is SaveRequest => request.kind === "save");
    return { ...hook, config, saves };
  }

  const focus = () => act(() => {
    window.dispatchEvent(new Event("focus"));
  });

  it("keeps a save when a load that started before it replies afterwards", async () => {
    const { result, config, saves } = await open();
    const held = config.holdBenchLoad();
    focus();
    const release = await held;

    act(() => result.current.change(rename("Mine")));
    await waitFor(() => expect(result.current.snapshot?.revision).toBe("w1:1"));
    await act(async () => release());

    expect(result.current.profiles[0].name).toBe("Mine");
    expect(result.current.snapshot?.revision).toBe("w1:1");
    act(() => result.current.change(rename("Next")));
    await waitFor(() => expect(saves()).toHaveLength(2));
    expect(saves()[1].basedOn).toBe("w1:1");
    await waitFor(() => expect(result.current.save).toEqual({ state: "saved" }));
    expect(result.current.snapshot?.revision).toBe("w1:2");
  });

  it("keeps the newer of two loads that reply in reverse order", async () => {
    const { result, config, saves } = await open();
    const held = config.holdBenchLoad();
    focus();
    const release = await held;
    config.changeBenches({ revision: "w2", config: { profiles: [profile("desk", "Outside")] } });
    await act(() => emit(CONFIG_CHANGED_EVENT, { revision: "w2" }));
    await waitFor(() => expect(result.current.profiles[0].name).toBe("Outside"));

    await act(async () => release());
    expect(result.current.profiles[0].name).toBe("Outside");
    expect(result.current.snapshot?.revision).toBe("w2");
    act(() => result.current.change(rename("Mine")));
    await waitFor(() => expect(result.current.save).toEqual({ state: "saved" }));
    expect(saves()[0].basedOn).toBe("w2");
  });

  it("stays on a new folder when a load from the old one replies late", async () => {
    const { result, config, saves } = await open();
    const held = config.holdBenchLoad();
    focus();
    const release = await held;
    config.changeBenches({ folder: "/synced", revision: "s1", config: { profiles: [profile("desk", "Synced")] } });
    await act(() => emit(CONFIG_CHANGED_EVENT, { revision: "s1" }));
    await waitFor(() => expect(result.current.snapshot?.folder).toBe("/synced"));

    await act(async () => release());
    expect(result.current.snapshot?.folder).toBe("/synced");
    expect(result.current.profiles[0].name).toBe("Synced");
    act(() => result.current.change(rename("Mine")));
    await waitFor(() => expect(result.current.save).toEqual({ state: "saved" }));
    expect(saves()[0]).toMatchObject({ folder: "/synced", basedOn: "s1" });
  });
});
