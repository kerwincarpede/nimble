import { emit } from "@tauri-apps/api/event";
import { act, renderHook, waitFor } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { CONFIG_CHANGED_EVENT } from "../runtime/api";
import { mockCommands } from "../test/mockCommands";
import { TRIGGER_STATUS_EVENT, type LeaderRequest } from "./api";
import type { SnippetChange } from "./snippetCuts";
import type { Leader, LeaderConfig, LeaderStatus, LoadedConfig, MenuItem } from "./types";
import { useLeaderStore } from "./useLeaders";

function status(error: string | null = null): LeaderStatus {
  return { error, suggestions: ["MetaRight"], nativeInput: true, portal: { state: "notUsed" } };
}

function leader(name: string): Leader {
  return { id: "main", name, trigger: { key: "MetaRight", mode: "tap", holdMs: 300 }, helpMode: "delayed", helpDelayMs: 2000, items: [] };
}

const config = (name: string): LeaderConfig => ({ leaders: [leader(name)] });

interface Backend {
  load?: () => LoadedConfig | Promise<LoadedConfig>;
  status?: () => LeaderStatus;
  save?: () => { revision: string };
  revision?: () => string;
}

function start(backend: Backend = {}) {
  let loads = 0;
  const calls = mockCommands({
    leader_request: ({ request }) => {
      if (request.kind === "status") return (backend.status ?? (() => status()))();
      if (request.kind === "load") {
        loads += 1;
        return (backend.load ?? (() => ({ config: config("Main"), revision: "rev-1", recoveredFrom: null })))();
      }
      if (request.kind === "saveConfig") return (backend.save ?? (() => ({ revision: "rev-2" })))();
      throw new Error(`Unexpected ${request.kind}`);
    },
    runtime_request: ({ request }) => {
      if (request.kind === "revision") return (backend.revision ?? (() => "rev-1"))();
      throw new Error(`Unexpected ${request.kind}`);
    },
  });
  const hook = renderHook(() => useLeaderStore());
  const requests = () => calls.filter(({ cmd }) => cmd === "leader_request").map(({ payload }) => (payload as { request: LeaderRequest }).request);
  const runtimeKinds = () => calls.filter(({ cmd }) => cmd === "runtime_request").map(({ payload }) => (payload as { request: { kind: string } }).request.kind);
  return { ...hook, requests, runtimeKinds, loads: () => loads };
}

async function loadedStore(backend: Backend = {}) {
  const store = start(backend);
  await waitFor(() => expect(store.result.current.config).not.toBeNull());
  await waitFor(() => expect(store.result.current.status).not.toBeNull());
  return store;
}

describe("useLeaderStore", () => {
  it("loads the leaders and their status", async () => {
    const { result } = await loadedStore({ load: () => ({ config: config("Main"), revision: "rev-1", recoveredFrom: "leaders.bak" }) });
    expect(result.current.config).toEqual(config("Main"));
    expect(result.current.saved).toBe(result.current.config);
    expect(result.current.status?.suggestions).toEqual(["MetaRight"]);
    expect(result.current.recoveredFrom).toBe("leaders.bak");
    expect(result.current.dirty).toBe(false);
    expect(result.current.error).toBeNull();
  });

  it("reports a load that fails, and cannot save without a revision", async () => {
    const { result, requests } = start({
      load: () => {
        throw new Error("The file is unreadable.");
      },
    });
    await waitFor(() => expect(result.current.error).toContain("The file is unreadable."));
    expect(result.current.config).toBeNull();
    let saved = true;
    await act(async () => {
      saved = await result.current.save(config("Code"));
    });
    expect(saved).toBe(false);
    expect(requests().some(({ kind }) => kind === "saveConfig")).toBe(false);
  });

  it("keeps edits as a draft until Save, which names the revision it is based on", async () => {
    const { result, requests } = await loadedStore({ save: () => ({ revision: "rev-2" }) });
    act(() => result.current.edit(config("Code")));
    expect(result.current.dirty).toBe(true);
    expect(result.current.saved).toEqual(config("Main"));

    let saved = false;
    await act(async () => {
      saved = await result.current.save();
    });
    expect(saved).toBe(true);
    expect(result.current.dirty).toBe(false);
    expect(result.current.saved).toEqual(config("Code"));

    await act(async () => {
      await result.current.save(config("Again"));
    });
    const saves = requests().filter((request) => request.kind === "saveConfig");
    expect(saves).toEqual([
      { kind: "saveConfig", config: config("Code"), basedOn: "rev-1" },
      { kind: "saveConfig", config: config("Again"), basedOn: "rev-2" },
    ]);
    expect(result.current.config).toEqual(config("Again"));
  });

  it("discards edits", async () => {
    const { result } = await loadedStore();
    act(() => result.current.edit(config("Code")));
    act(() => result.current.discard());
    expect(result.current.dirty).toBe(false);
    expect(result.current.config).toEqual(config("Main"));
  });

  it("marks the file changed outside Nimble when a save says so", async () => {
    const { result } = await loadedStore({
      save: () => {
        throw new Error("The configuration changed outside Nimble.");
      },
    });
    act(() => result.current.edit(config("Code")));
    let saved = true;
    await act(async () => {
      saved = await result.current.save();
    });
    expect(saved).toBe(false);
    expect(result.current.changedOutside).toBe(true);
    expect(result.current.error).toContain("changed outside Nimble");
    expect(result.current.saving).toBe(false);
    act(() => result.current.edit(config("Code 2")));
    expect(result.current.error).toBeNull();
    expect(result.current.changedOutside).toBe(true);
  });

  it("follows an outside change when there are no edits, and blocks saving when there are", async () => {
    let revision = "rev-1";
    let name = "Main";
    const { result, loads } = await loadedStore({ load: () => ({ config: config(name), revision, recoveredFrom: null }) });
    expect(loads()).toBe(1);

    await act(() => emit(CONFIG_CHANGED_EVENT, { revision: "rev-1" }));
    expect(loads()).toBe(1);

    revision = "rev-2";
    name = "Outside";
    await act(() => emit(CONFIG_CHANGED_EVENT, { revision: "rev-2" }));
    await waitFor(() => expect(result.current.config).toEqual(config("Outside")));
    expect(loads()).toBe(2);

    act(() => result.current.edit(config("Mine")));
    revision = "rev-3";
    name = "Changed";
    await act(() => emit(CONFIG_CHANGED_EVENT, { revision: "rev-3" }));
    await waitFor(() => expect(result.current.changedOutside).toBe(true));
    expect(result.current.config).toEqual(config("Mine"));
    expect(loads()).toBe(3);

    revision = "rev-4";
    name = "Latest";
    act(() => result.current.reload());
    await waitFor(() => expect(result.current.config).toEqual(config("Latest")));
    expect(result.current.changedOutside).toBe(false);
    expect(result.current.dirty).toBe(false);
  });

  it("keeps edits when another part of the file was saved, and saves them on the new revision", async () => {
    let revision = "rev-1";
    const { result, requests } = await loadedStore({ load: () => ({ config: config("Main"), revision, recoveredFrom: null }) });
    act(() => result.current.edit(config("Mine")));
    revision = "rev-2";
    await act(() => emit(CONFIG_CHANGED_EVENT, { revision: "rev-2" }));
    await waitFor(() => expect(requests().filter(({ kind }) => kind === "load")).toHaveLength(2));
    expect(result.current.changedOutside).toBe(false);
    expect(result.current.config).toEqual(config("Mine"));
    await act(async () => {
      await result.current.save();
    });
    expect(requests()).toContainEqual({ kind: "saveConfig", config: config("Mine"), basedOn: "rev-2" });
  });

  it("reports a file broken outside Nimble while there are edits, and saves them once it is fixed", async () => {
    let revision = "rev-1";
    let recoveredFrom: string | null = null;
    let broken = false;
    const { result } = await loadedStore({
      load: () => ({ config: config("Main"), revision, recoveredFrom }),
      save: () => {
        if (broken) throw new Error("leaders.toml has a mistake on line 9, column 1: invalid string.");
        return { revision: "rev-4" };
      },
    });
    act(() => result.current.edit(config("Mine")));
    revision = "rev-2";
    recoveredFrom = "leaders.toml has a mistake on line 9, column 1: invalid string.";
    broken = true;
    await act(() => emit(CONFIG_CHANGED_EVENT, { revision: "rev-2" }));
    await waitFor(() => expect(result.current.recoveredFrom).toContain("line 9"));
    expect(result.current.changedOutside).toBe(false);
    await act(async () => {
      await result.current.save();
    });
    expect(result.current.error).toContain("has a mistake");
    expect(result.current.dirty).toBe(true);

    revision = "rev-3";
    recoveredFrom = null;
    broken = false;
    await act(() => emit(CONFIG_CHANGED_EVENT, { revision: "rev-3" }));
    await waitFor(() => expect(result.current.recoveredFrom).toBeNull());
    expect(result.current.error).toBeNull();
    let saved = false;
    await act(async () => {
      saved = await result.current.save();
    });
    expect(saved).toBe(true);
  });

  it.each(["rev-1", "rev-3"])("saves edits again once an outside change is undone, as %s", async (undone) => {
    let revision = "rev-1";
    let name = "Main";
    const { result, requests } = await loadedStore({
      load: () => ({ config: config(name), revision, recoveredFrom: null }),
      save: () => {
        if (revision === "rev-2") throw new Error("The configuration changed outside Nimble. Reload it before saving.");
        return { revision: "rev-4" };
      },
    });
    act(() => result.current.edit(config("Mine")));
    revision = "rev-2";
    name = "Outside";
    await act(() => emit(CONFIG_CHANGED_EVENT, { revision }));
    await waitFor(() => expect(result.current.changedOutside).toBe(true));
    await act(async () => {
      await result.current.save();
    });
    expect(result.current.error).toContain("changed outside Nimble");

    revision = undone;
    name = "Main";
    await act(() => emit(CONFIG_CHANGED_EVENT, { revision }));
    await waitFor(() => expect(result.current.changedOutside).toBe(false));
    expect(result.current.error).toBeNull();
    expect(result.current.config).toEqual(config("Mine"));
    await act(async () => {
      await result.current.save();
    });
    expect(requests()).toContainEqual({ kind: "saveConfig", config: config("Mine"), basedOn: undone });
    expect(result.current.dirty).toBe(false);
  });

  it.each(["a configuration change", "a focus"])("loads after a first load that failed, on %s", async (cause) => {
    let broken = true;
    const { result } = start({
      load: () => {
        if (broken) throw new Error("settings.toml: line 4, column 9: unknown variant `press`");
        return { config: config("Main"), revision: "rev-1", recoveredFrom: null };
      },
    });
    await waitFor(() => expect(result.current.error).toContain("press"));
    broken = false;
    await act(async () => {
      if (cause === "a focus") window.dispatchEvent(new Event("focus"));
      else await emit(CONFIG_CHANGED_EVENT, { revision: "rev-1" });
    });
    await waitFor(() => expect(result.current.config).toEqual(config("Main")));
    expect(result.current.error).toBeNull();
  });

  it("does not flag its own save's announcement as an outside change", async () => {
    let revision = "rev-1";
    let name = "Main";
    const { result } = await loadedStore({
      load: () => ({ config: config(name), revision, recoveredFrom: null }),
      save: () => ({ revision: "rev-2" }),
    });
    act(() => result.current.edit(config("Mine")));
    revision = "rev-2";
    name = "Mine";
    await act(async () => {
      const saving = result.current.save();
      await emit(CONFIG_CHANGED_EVENT, { revision: "rev-2" });
      await saving;
    });
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(result.current.changedOutside).toBe(false);
    expect(result.current.dirty).toBe(false);
  });

  describe("while a reload is loading", () => {
    async function reloading(backend: Backend = {}) {
      const held: ((value: LoadedConfig) => void)[] = [];
      let hold = false;
      const store = await loadedStore({
        ...backend,
        load: () => (hold ? new Promise((resolve) => held.push(resolve)) : { config: config("Main"), revision: "rev-1", recoveredFrom: null }),
      });
      hold = true;
      await act(() => emit(CONFIG_CHANGED_EVENT, { revision: "rev-2" }));
      await waitFor(() => expect(held).toHaveLength(1));
      const finish = (name: string, revision: string) => act(async () => held.shift()?.({ config: config(name), revision, recoveredFrom: null }));
      return { ...store, held, finish };
    }

    it("keeps an edit, warns, and lets the next Save report the conflict", async () => {
      const { result, requests, finish } = await reloading({
        save: () => {
          throw new Error("The configuration changed outside Nimble.");
        },
      });
      act(() => result.current.edit(config("Mine")));
      await finish("Outside", "rev-2");
      expect(result.current.config).toEqual(config("Mine"));
      expect(result.current.dirty).toBe(true);
      expect(result.current.changedOutside).toBe(true);
      await act(async () => {
        await result.current.save();
      });
      expect(requests()).toContainEqual({ kind: "saveConfig", config: config("Mine"), basedOn: "rev-1" });
      expect(result.current.error).toContain("changed outside Nimble");
      expect(result.current.config).toEqual(config("Mine"));
    });

    it("keeps an edit without a warning when the leaders did not change", async () => {
      const { result, requests, finish } = await reloading();
      act(() => result.current.edit(config("Mine")));
      await finish("Main", "rev-2");
      expect(result.current.config).toEqual(config("Mine"));
      expect(result.current.changedOutside).toBe(false);
      await act(async () => {
        await result.current.save();
      });
      expect(requests()).toContainEqual({ kind: "saveConfig", config: config("Mine"), basedOn: "rev-2" });
    });

    it("takes the loaded leaders when the edit was discarded", async () => {
      const { result, finish } = await reloading();
      act(() => result.current.edit(config("Mine")));
      act(() => result.current.discard());
      await finish("Outside", "rev-2");
      expect(result.current.config).toEqual(config("Outside"));
      expect(result.current.dirty).toBe(false);
      expect(result.current.changedOutside).toBe(false);
    });

    it("keeps an edit that was saved before the older leaders arrived", async () => {
      const { result, finish } = await reloading({ save: () => ({ revision: "rev-3" }) });
      act(() => result.current.edit(config("Mine")));
      await act(async () => {
        await result.current.save();
      });
      await finish("Main", "rev-1");
      expect(result.current.config).toEqual(config("Mine"));
      expect(result.current.saved).toEqual(config("Mine"));
      expect(result.current.changedOutside).toBe(false);
    });

    it("drops the draft Reload was chosen for, but keeps one made after", async () => {
      const { result, held, finish } = await reloading();
      await finish("Outside", "rev-2");
      act(() => result.current.edit(config("Old draft")));
      act(() => result.current.reload());
      await waitFor(() => expect(held).toHaveLength(1));
      await finish("Latest", "rev-3");
      expect(result.current.config).toEqual(config("Latest"));

      act(() => result.current.edit(config("Old draft")));
      act(() => result.current.reload());
      await waitFor(() => expect(held).toHaveLength(1));
      act(() => result.current.edit(config("New draft")));
      await finish("Newest", "rev-4");
      expect(result.current.config).toEqual(config("New draft"));
      expect(result.current.changedOutside).toBe(true);
    });
  });

  it("ignores an outside change before the first load", async () => {
    let finish: (value: LoadedConfig) => void = () => {};
    const { result, loads } = start({ load: () => new Promise((resolve) => (finish = resolve)) });
    await waitFor(() => expect(loads()).toBe(1));
    await act(() => emit(CONFIG_CHANGED_EVENT, { revision: "rev-9" }));
    await act(() => emit(CONFIG_CHANGED_EVENT));
    expect(loads()).toBe(1);
    await act(async () => finish({ config: config("Main"), revision: "rev-1", recoveredFrom: null }));
    expect(result.current.config).toEqual(config("Main"));
  });

  it("refreshes its status when the trigger status changes", async () => {
    let error: string | null = null;
    const { result } = await loadedStore({ status: () => status(error) });
    expect(result.current.status?.error).toBeNull();
    error = "Another app took Right ⌘.";
    await act(() => emit(TRIGGER_STATUS_EVENT, null));
    await waitFor(() => expect(result.current.status?.error).toBe("Another app took Right ⌘."));
  });

  it("checks the revision when the window gets focus", async () => {
    let revision = "rev-1";
    let name = "Main";
    let error: string | null = null;
    const { result, loads, runtimeKinds } = await loadedStore({
      load: () => ({ config: config(name), revision, recoveredFrom: null }),
      revision: () => revision,
      status: () => status(error),
    });

    error = "Blocked";
    act(() => {
      window.dispatchEvent(new Event("focus"));
    });
    await waitFor(() => expect(runtimeKinds()).toEqual(["revision"]));
    await waitFor(() => expect(result.current.status?.error).toBe("Blocked"));
    expect(loads()).toBe(1);

    revision = "rev-2";
    name = "Outside";
    act(() => {
      window.dispatchEvent(new Event("focus"));
    });
    await waitFor(() => expect(result.current.config).toEqual(config("Outside")));

    act(() => result.current.edit(config("Mine")));
    revision = "rev-3";
    name = "Changed";
    act(() => {
      window.dispatchEvent(new Event("focus"));
    });
    await waitFor(() => expect(result.current.changedOutside).toBe(true));
    expect(result.current.config).toEqual(config("Mine"));
  });

  it("skips the revision check before the first load", async () => {
    const { runtimeKinds, result } = start({
      load: () => {
        throw new Error("Unreadable");
      },
      revision: () => {
        throw new Error("Gone");
      },
    });
    await waitFor(() => expect(result.current.error).toContain("Unreadable"));
    act(() => {
      window.dispatchEvent(new Event("focus"));
    });
    expect(runtimeKinds()).toEqual([]);
  });

  it("survives a failed revision check", async () => {
    const loaded = await loadedStore({
      revision: () => {
        throw new Error("Gone");
      },
    });
    act(() => {
      window.dispatchEvent(new Event("focus"));
    });
    await waitFor(() => expect(loaded.runtimeKinds()).toContain("revision"));
    expect(loaded.result.current.error).toBeNull();
    expect(loaded.result.current.changedOutside).toBe(false);
  });

  it("stops listening when it unmounts", async () => {
    const { unmount, loads, runtimeKinds } = await loadedStore();
    unmount();
    await act(async () => {});
    await act(() => emit(CONFIG_CHANGED_EVENT, { revision: "rev-7" }));
    window.dispatchEvent(new Event("focus"));
    expect(loads()).toBe(1);
    expect(runtimeKinds()).toEqual([]);
  });

  it("keeps the newer of two loads that reply in reverse order", async () => {
    const held: Array<() => void> = [];
    let next: LoadedConfig = { config: config("Main"), revision: "rev-1", recoveredFrom: null };
    let holding = false;
    const { result } = await loadedStore({
      load: () => {
        const read = next;
        if (!holding) return read;
        holding = false;
        return new Promise((resolve) => held.push(() => resolve(read)));
      },
    });
    holding = true;
    await act(() => emit(CONFIG_CHANGED_EVENT, { revision: "rev-0" }));
    next = { config: config("Outside"), revision: "rev-3", recoveredFrom: null };
    await act(() => emit(CONFIG_CHANGED_EVENT, { revision: "rev-3" }));
    await waitFor(() => expect(result.current.config).toEqual(config("Outside")));

    await act(async () => held[0]());
    expect(result.current.config).toEqual(config("Outside"));
    expect(result.current.saved).toEqual(config("Outside"));
  });

  describe("with unsaved edits, when Nimble changes a snippet", () => {
    const cut = (key: string, snippet: string, label = snippet): MenuItem => ({ type: "snippet", key, snippet, label });
    const holding = (...items: MenuItem[]): LeaderConfig => ({ leaders: [{ ...leader("Main"), items }] });
    const other: MenuItem = { type: "snippets", key: "s", label: "Snippets" };

    async function editing(saved: LeaderConfig, draft: LeaderConfig) {
      const disk = { config: saved, revision: "rev-1" };
      const store = await loadedStore({ load: () => ({ ...disk, recoveredFrom: null }), revision: () => disk.revision });
      act(() => store.result.current.edit(draft));
      const change = async (config: LeaderConfig, revision: string, snippet?: SnippetChange) => {
        const before = store.loads();
        Object.assign(disk, { config, revision });
        await act(() => emit(CONFIG_CHANGED_EVENT, { revision, snippet }));
        await waitFor(() => expect(store.loads()).toBeGreaterThan(before));
      };
      return { ...store, change };
    }

    it("renames it in the edits and saves over the new revision", async () => {
      const menu = (...items: MenuItem[]): MenuItem => ({ type: "submenu", key: "t", label: "Text", items });
      const { result, change, requests } = await editing(holding(menu(cut("e", "Email")), other), holding(menu(cut("e", "Email"), cut("w", "Email", "Work")), { ...other, label: "Mine" }));
      await change(holding(menu(cut("e", "Address")), other), "rev-2", { kind: "renamed", from: "Email", to: "Address" });
      const edited = holding(menu(cut("e", "Address"), cut("w", "Address", "Work")), { ...other, label: "Mine" });
      await waitFor(() => expect(result.current.config).toEqual(edited));
      expect(result.current).toMatchObject({ dirty: true, changedOutside: false, error: null });
      await act(async () => { await result.current.save(); });
      expect(requests()[requests().length - 1]).toEqual({ kind: "saveConfig", config: edited, basedOn: "rev-2" });
    });

    it("removes it from the edits, and Undo brings the edits back as they were", async () => {
      const saved = holding(cut("e", "Email"), other);
      const draft = holding(cut("x", "Email", "Mine"), { ...other, label: "All" });
      const { result, change } = await editing(saved, draft);
      await change(holding(other), "rev-2", { kind: "removed", name: "Email" });
      await waitFor(() => expect(result.current.config).toEqual(holding({ ...other, label: "All" })));
      expect(result.current.changedOutside).toBe(false);
      const cuts = [{ leader: "main", menu: [], at: 0, cut: cut("e", "Email") }];
      await change(saved, "rev-3", { kind: "restored", name: "Email", cuts });
      await waitFor(() => expect(result.current.config).toEqual(draft));
      expect(result.current).toMatchObject({ saved, dirty: true, changedOutside: false });
    });

    it("puts restored cuts beside edits made after the delete", async () => {
      const saved = holding(cut("e", "Email"), other);
      const { result, change } = await editing(saved, holding(cut("e", "Email"), { ...other, label: "All" }));
      await change(holding(other), "rev-2", { kind: "removed", name: "Email" });
      await waitFor(() => expect(result.current.config?.leaders[0].items).toHaveLength(1));
      act(() => result.current.edit(holding({ ...other, label: "Every one" })));
      await change(saved, "rev-3", { kind: "restored", name: "Email", cuts: [{ leader: "main", menu: [], at: 0, cut: cut("e", "Email") }] });
      await waitFor(() => expect(result.current.config).toEqual(holding(cut("e", "Email"), { ...other, label: "Every one" })));
      expect(result.current.changedOutside).toBe(false);
    });

    it("still reports a change made outside Nimble at the same time", async () => {
      const draft = holding(cut("e", "Email"), { ...other, label: "All" });
      const { result, change } = await editing(holding(cut("e", "Email"), other), draft);
      await change(holding(cut("e", "Address"), { ...other, label: "Theirs" }), "rev-2", { kind: "renamed", from: "Email", to: "Address" });
      await waitFor(() => expect(result.current.changedOutside).toBe(true));
      expect(result.current.config).toEqual(draft);
    });

    it("accepts the change when the file watcher reports it first", async () => {
      const { result, change } = await editing(holding(cut("e", "Email"), other), holding(cut("e", "Email"), { ...other, label: "All" }));
      await change(holding(cut("e", "Address"), other), "rev-2");
      await waitFor(() => expect(result.current.changedOutside).toBe(true));
      await change(holding(cut("e", "Address"), other), "rev-2", { kind: "renamed", from: "Email", to: "Address" });
      await waitFor(() => expect(result.current.changedOutside).toBe(false));
      expect(result.current.config).toEqual(holding(cut("e", "Address"), { ...other, label: "All" }));
    });

    it("renames a snippet only the edits use", async () => {
      const { result, change } = await editing(holding(other), holding(other, cut("e", "Email")));
      await change(holding(other), "rev-2", { kind: "renamed", from: "Email", to: "Address" });
      await waitFor(() => expect(result.current.config).toEqual(holding(other, cut("e", "Address"))));
      expect(result.current.changedOutside).toBe(false);
    });
  });
});
