import { emit } from "@tauri-apps/api/event";
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, onTestFinished, vi } from "vitest";
import { characterOf, rememberCharacters } from "../app/keys";
import { NO_LAYOUT } from "../live-workspaces/keyStyles";
import type { Platform } from "../runtime/types";
import { mockCommands, type CommandHandlers } from "../test/mockCommands";
import { ACTIVATE_EVENT, ERROR_EVENT, MENU_LOOK_EVENT, MENU_SETTINGS_EVENT, NATIVE_INPUT_EVENT } from "./api";
import type { MenuSettings } from "./menuSettings";
import OverlayWindow from "./OverlayWindow";
import type { Leader, LoadedConfig } from "./types";

function leader(id: string, name: string, changes: Partial<Leader> = {}): Leader {
  return {
    id,
    name,
    trigger: { key: "MetaRight", mode: "tap", holdMs: 300 },
    helpMode: "always",
    helpDelayMs: 2000,
    items: [{ type: "submenu", key: "m", label: "Tools", items: [{ type: "workspace", key: "t", label: "Desk", profileId: "desk", mode: "activate" }] }],
    ...changes,
  };
}

const loaded = (leaders: Leader[], revision = "rev-1"): LoadedConfig => ({ config: { leaders }, revision, recoveredFrom: null });

function start(load: () => LoadedConfig, platform: () => Platform = () => "macos", handlers: CommandHandlers = {}) {
  const calls = mockCommands({
    runtime_request: ({ request }) => {
      if (request.kind !== "platform") throw new Error(`Unexpected ${request.kind}`);
      return platform();
    },
    leader_request: ({ request }) => {
      if (request.kind === "load") return load();
      return null;
    },
    ...handlers,
  });
  render(<OverlayWindow />);
  const allRequests = () => calls.filter(({ cmd }) => cmd === "leader_request").map(({ payload }) => (payload as { request: { kind: string } }).request);
  const leaderRequests = () => allRequests().filter((request) => !["menuSettings", "menuLook", "reveal", "handOff"].includes(request.kind));
  return { leaderRequests, allRequests };
}

describe("OverlayWindow", () => {
  it("opens on the first saved leader, on this platform", async () => {
    const { leaderRequests } = start(() => loaded([leader("main", "Main"), leader("code", "Code")]), () => "windows");
    expect(await screen.findByRole("dialog", { name: "Main leader menu" })).toBeInTheDocument();
    expect(leaderRequests()).toEqual([{ kind: "load" }]);
  });

  it("keeps its placeholder when nothing is saved or the backend fails", async () => {
    start(() => loaded([]), () => {
      throw new Error("no platform");
    });
    await waitFor(() => expect(screen.getByRole("dialog", { name: "Leader leader menu" })).toBeInTheDocument());
    await act(async () => {});
    expect(screen.getByRole("dialog", { name: "Leader leader menu" })).toBeInTheDocument();
  });

  it("ignores a failed load", async () => {
    start(() => {
      throw new Error("unreadable");
    });
    await act(async () => {});
    expect(screen.getByRole("dialog", { name: "Leader leader menu" })).toBeInTheDocument();
  });

  it("follows the leader and path each activation names, and runs with its revision", async () => {
    const user = userEvent.setup();
    const { leaderRequests } = start(() => loaded([leader("main", "Main")]));
    await screen.findByRole("dialog", { name: "Main leader menu" });
    await act(() => emit(ACTIVATE_EVENT, { leader: leader("code", "Code"), revision: "rev-9", path: ["m"] }));
    expect(screen.getByRole("dialog", { name: "Code leader menu" })).toHaveFocus();
    expect(screen.getByRole("navigation", { name: "Menu path" })).toHaveTextContent("Code›Tools");

    await act(async () => {
      window.dispatchEvent(new Event("focus"));
    });
    expect(screen.getByRole("dialog", { name: "Code leader menu" })).toBeInTheDocument();
    expect(leaderRequests()).toEqual([{ kind: "load" }]);

    await user.click(screen.getByRole("button", { name: /Desk/ }));
    await waitFor(() => expect(leaderRequests()).toContainEqual({ kind: "run", leaderId: "code", keys: ["m", "t"], revision: "rev-9", leaveMs: 180 }));
  });

  it.each(["macos", "windows", "linux"] as const)("knows the accent keys of the keyboard in use on %s", async (platform) => {
    onTestFinished(() => rememberCharacters());
    start(() => loaded([leader("main", "Main")]), () => platform, {
      runtime_request: ({ request }) => request.kind === "platform" ? platform : request.kind === "keyLayout" ? { ...NO_LAYOUT, characters: { Quote: ["'", "\""] } } : null,
    });
    await screen.findByRole("dialog", { name: "Main leader menu" });
    await waitFor(() => expect(characterOf("Quote", false)).toBe("'"));
  });

  it("queues native submenu keys for the current menu without taking DOM focus", async () => {
    const user = userEvent.setup();
    const { leaderRequests } = start(() => loaded([leader("main", "Main")]), () => "linux");
    await screen.findByRole("dialog", { name: "Main leader menu" });
    await act(() => emit(ACTIVATE_EVENT, { leader: leader("code", "Code"), revision: "rev-8", path: [], capture: 8 }));
    const dialog = screen.getByRole("dialog", { name: "Code leader menu" });
    expect(dialog).not.toHaveFocus();
    await user.keyboard("m");
    expect(screen.queryByRole("navigation", { name: "Menu path" })).not.toBeInTheDocument();

    await act(async () => {
      await emit(NATIVE_INPUT_EVENT, { capture: 7, input: { kind: "key", key: "Escape" } });
      await emit(NATIVE_INPUT_EVENT, { capture: 8, input: { kind: "key", key: "m" } });
      await emit(NATIVE_INPUT_EVENT, { capture: 8, input: { kind: "key", key: "t" } });
    });
    await waitFor(() => expect(leaderRequests()).toEqual([
      { kind: "load" },
      { kind: "run", leaderId: "code", keys: ["m", "t"], revision: "rev-8", capture: 8, leaveMs: 180 },
    ]));
  });

  it("takes keys, in any script, for a menu that opened before the window was listening", async () => {
    const { leaderRequests } = start(() => ({
      ...loaded([leader("main", "Main")]),
      activation: { leader: leader("code", "Code"), revision: "rev-8", path: [], capture: 8 },
    }));
    expect(await screen.findByRole("dialog", { name: "Code leader menu" })).not.toHaveFocus();
    await act(async () => {
      await emit(NATIVE_INPUT_EVENT, { capture: 8, input: { kind: "key", key: "ь", latin: "M" } });
      await emit(NATIVE_INPUT_EVENT, { capture: 8, input: { kind: "key", key: "е", latin: "T" } });
    });
    await waitFor(() => expect(leaderRequests()).toContainEqual({ kind: "run", leaderId: "code", keys: ["m", "t"], revision: "rev-8", capture: 8, leaveMs: 180 }));
  });

  it("runs keys pressed while it was starting once, and keeps its place when the same menu arrives twice", async () => {
    const activation = { leader: leader("code", "Code"), revision: "rev-8", path: [], capture: 8 };
    const key = (seq: number, name: string) => ({ capture: 8, seq, input: { kind: "key" as const, key: name } });
    const { leaderRequests } = start(() => ({ ...loaded([leader("main", "Main")]), activation, keys: [key(1, "m")] }));
    const path = () => screen.queryByRole("navigation", { name: "Menu path" });
    await waitFor(() => expect(path()).toHaveTextContent("Code›Tools"));
    await act(async () => {
      await emit(ACTIVATE_EVENT, activation);
      await emit(NATIVE_INPUT_EVENT, key(1, "m"));
    });
    expect(path()).toHaveTextContent("Code›Tools");
    expect(screen.getByRole("status")).toBeEmptyDOMElement();
    await act(() => emit(NATIVE_INPUT_EVENT, key(2, "t")));
    await waitFor(() => expect(leaderRequests().filter(({ kind }) => kind === "run")).toEqual([
      { kind: "run", leaderId: "code", keys: ["m", "t"], revision: "rev-8", capture: 8, leaveMs: 180 },
    ]));
  });

  it("dispatches a captured click to its choice and lets the current error report be dismissed", async () => {
    const { leaderRequests } = start(() => loaded([leader("main", "Main")]), () => "windows");
    await screen.findByRole("dialog", { name: "Main leader menu" });
    await act(() => emit(ACTIVATE_EVENT, { leader: leader("code", "Code"), revision: "rev-9", path: [], capture: 9 }));
    const hit = vi.fn<(x: number, y: number) => HTMLElement | null>(() => screen.getByRole("button", { name: /Tools/ }));
    Object.defineProperty(document, "elementFromPoint", { configurable: true, value: hit });
    try {
      const pointer = (down: boolean) => emit(NATIVE_INPUT_EVENT, { capture: 9, input: { kind: "pointer", down, x: 0.5, y: 0.25 } });
      hit.mockReturnValueOnce(null);
      await act(() => pointer(true));
      await act(() => pointer(false));
      expect(screen.queryByRole("navigation", { name: "Menu path" })).not.toBeInTheDocument();
      await act(() => pointer(true));
      await act(() => pointer(false));
      expect(hit).toHaveBeenCalledWith(window.innerWidth / 2, window.innerHeight / 4);
      expect(screen.getByRole("navigation", { name: "Menu path" })).toHaveTextContent("Code›Tools");
    } finally {
      Reflect.deleteProperty(document, "elementFromPoint");
    }
    await act(() => emit(ERROR_EVENT, { message: "The action could not start.", capture: 10 }));
    expect(screen.getByRole("status")).toHaveTextContent("The action could not start.");
    await act(() => emit(NATIVE_INPUT_EVENT, { capture: 10, input: { kind: "key", key: "t" } }));
    expect(screen.getByRole("status")).toHaveTextContent("The action could not start.");
    await act(() => emit(NATIVE_INPUT_EVENT, { capture: 10, input: { kind: "key", key: "Backspace" } }));
    await waitFor(() => expect(leaderRequests()).toEqual([{ kind: "load" }, { kind: "dismiss", capture: 10, leaveMs: 122 }]));
  });

  it("restores focused keys when a captured cut reports an error without capture", async () => {
    const user = userEvent.setup();
    const { leaderRequests } = start(() => loaded([leader("main", "Main")]), () => "windows");
    await screen.findByRole("dialog", { name: "Main leader menu" });
    await act(() => emit(ACTIVATE_EVENT, { leader: leader("code", "Code"), revision: "rev-9", path: [], capture: 9 }));
    expect(screen.getByRole("dialog", { name: "Code leader menu" })).not.toHaveFocus();
    await act(() => emit(ERROR_EVENT, { message: "Could not open the app.", capture: null }));
    expect(screen.getByRole("dialog", { name: "Code leader menu" })).toHaveFocus();
    expect(screen.getByRole("status")).toHaveTextContent("Could not open the app.");
    await user.keyboard("{Escape}");
    await waitFor(() => expect(leaderRequests()).toEqual([{ kind: "load" }, { kind: "dismiss", leaveMs: 122 }]));
  });

  it("opens an activation at the root when it names no path", async () => {
    start(() => loaded([leader("main", "Main")]));
    await screen.findByRole("dialog", { name: "Main leader menu" });
    const partial = { leader: leader("code", "Code"), revision: "rev-2" };
    await act(() => emit(ACTIVATE_EVENT, partial));
    expect(screen.queryByRole("navigation", { name: "Menu path" })).not.toBeInTheDocument();
  });

  it("reloads the first leader on an activation without one, and on focus", async () => {
    let revision = 1;
    const { leaderRequests } = start(() => loaded([leader("main", `Main ${revision}`)], `rev-${revision}`));
    await screen.findByRole("dialog", { name: "Main 1 leader menu" });
    revision = 2;
    await act(() => emit(ACTIVATE_EVENT, null));
    expect(await screen.findByRole("dialog", { name: "Main 2 leader menu" })).toBeInTheDocument();
    revision = 3;
    await act(async () => {
      window.dispatchEvent(new Event("focus"));
    });
    expect(await screen.findByRole("dialog", { name: "Main 3 leader menu" })).toBeInTheDocument();
    expect(leaderRequests()).toEqual([{ kind: "load" }, { kind: "load" }, { kind: "load" }]);
  });

  it("runs a pressed key once when the next leader key replaces its menu", async () => {
    const { leaderRequests } = start(() => loaded([leader("main", "Main")]));
    await screen.findByRole("dialog", { name: "Main leader menu" });
    await act(() => emit(ACTIVATE_EVENT, { leader: leader("code", "Code"), revision: "rev-8", path: ["m"], capture: 8 }));
    await act(() => emit(NATIVE_INPUT_EVENT, { capture: 8, input: { kind: "key", key: "t" } }));
    await act(() => emit(ACTIVATE_EVENT, { leader: leader("code", "Code"), revision: "rev-8", path: [], capture: 9 }));
    await act(async () => new Promise((resolve) => setTimeout(resolve, 250)));
    expect(leaderRequests()).toEqual([{ kind: "load" }, { kind: "run", leaderId: "code", keys: ["m", "t"], revision: "rev-8", capture: 8, leaveMs: 180 }]);
  });

  it("drops a load that a newer activation overtook", async () => {
    let finish: (value: LoadedConfig) => void = () => {};
    start(() => loaded([leader("main", "Main")]), undefined, {
      leader_request: ({ request }) => {
        if (request.kind !== "load") return null;
        return new Promise<LoadedConfig>((resolve) => (finish = resolve));
      },
    });
    await act(async () => {});
    await act(() => emit(ACTIVATE_EVENT, { leader: leader("code", "Code"), revision: "rev-9", path: [] }));
    await act(async () => finish(loaded([leader("main", "Main")])));
    expect(screen.getByRole("dialog", { name: "Code leader menu" })).toBeInTheDocument();
  });

  it("dresses the menu in this computer's settings and follows changes", async () => {
    const saved: MenuSettings = { place: "topRight", screen: "main", seeThrough: 50, roundness: 8, motion: "off" };
    const { allRequests } = start(() => loaded([leader("main", "Main")]), () => "macos", {
      leader_request: ({ request }) => (request.kind === "load" ? loaded([leader("main", "Main")]) : request.kind === "menuSettings" ? saved : null),
    });
    const menu = await screen.findByRole("dialog", { name: "Main leader menu" });
    expect(document.documentElement).toHaveClass("overlay-window");
    await waitFor(() => expect(menu.style.getPropertyValue("--round")).toBe("8px"));
    expect(menu.style.getPropertyValue("--alpha")).toBe("0.5");
    expect(menu).toHaveAttribute("data-motion", "off");
    expect(allRequests()).toContainEqual({ kind: "menuSettings" });
    await act(() => emit(MENU_SETTINGS_EVENT, { ...saved, roundness: 24, motion: "calm" }));
    await waitFor(() => expect(screen.getByRole("dialog", { name: "Main leader menu" }).style.getPropertyValue("--round")).toBe("24px"));
    expect(screen.getByRole("dialog", { name: "Main leader menu" })).toHaveAttribute("data-motion", "calm");
  });

  it("keeps the default look when the settings cannot be read", async () => {
    start(() => loaded([leader("main", "Main")]), () => "macos", {
      leader_request: ({ request }) => {
        if (request.kind === "menuSettings") throw new Error("no");
        return request.kind === "load" ? loaded([leader("main", "Main")]) : null;
      },
    });
    const menu = await screen.findByRole("dialog", { name: "Main leader menu" });
    expect(menu.style.getPropertyValue("--round")).toBe("10px");
    expect(menu).toHaveAttribute("data-motion", "lively");
    expect(menu).toHaveClass("sk-monolith");
  });

  it("takes the bar theme of the display it opens on, and follows it to the next one", async () => {
    start(() => loaded([leader("main", "Main")]), () => "macos", {
      leader_request: ({ request }) => {
        if (request.kind === "menuLook") return { theme: { skin: "ember" }, place: "center" };
        return request.kind === "load" ? loaded([leader("main", "Main")]) : null;
      },
    });
    const menu = await screen.findByRole("dialog", { name: "Main leader menu" });
    await waitFor(() => expect(menu).toHaveClass("sk-ember"));
    await act(() => emit(MENU_LOOK_EVENT, { theme: { skin: "orchid" }, place: "center" }));
    expect(screen.getByRole("dialog", { name: "Main leader menu" })).toHaveClass("sk-orchid");
  });
});
