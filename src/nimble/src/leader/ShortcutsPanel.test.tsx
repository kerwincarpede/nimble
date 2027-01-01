import { emit } from "@tauri-apps/api/event";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { HostContext } from "../app/platform";
import { appItem } from "../onboarding/setup";
import { CONFIG_CHANGED_EVENT } from "../runtime/api";
import type { Platform } from "../runtime/types";
import { mockCommands } from "../test/mockCommands";
import type { InstalledApp, OpenWindow, Profile } from "../workspace/api";
import { forgetInstalledApps } from "../workspace/apps";
import { labelOf } from "./keymap";
import ShortcutsPanel from "./ShortcutsPanel";
import { newLeader, type Leader, type MenuItem, type Trigger } from "./types";

const app = (name: string): InstalledApp => ({ name, app: { kind: "desktopId", id: `${name}.desktop` } });
const FIREFOX = app("Firefox");
const FILES = app("Files");
const TERMINAL = app("Terminal");
const opens = (key: string, which: InstalledApp) => appItem(key, which, "linux");
const menu = (key: string, label: string, items: MenuItem[]): MenuItem => ({ type: "submenu", key, label, items });
const leader = (name: string, items: MenuItem[], trigger: Partial<Trigger> = {}): Leader =>
  ({ ...newLeader(name), id: name, trigger: { key: "Control+Alt+Space", mode: "shortcut", holdMs: 300, ...trigger }, items });
const HYPER = { key: "Hyper", mode: "hyper" } as const;
const running = ({ name, app }: InstalledApp) => ({ id: name, app, appName: name, title: name }) as OpenWindow;

const shape = (items: MenuItem[]): Record<string, unknown> => Object.fromEntries(items.map((item) => [item.key, item.type === "submenu" ? shape(item.items) : labelOf(item)]));

function show(start: Leader[], { hyper = false, hyperPlace = null, stillActive = () => false, windows = [], platform = "linux", outside = (leaders) => leaders, profiles = [], workspaces }: {
  hyper?: boolean; hyperPlace?: string | null; stillActive?: () => boolean; windows?: InstalledApp[]; platform?: Platform; outside?: (leaders: Leader[]) => Leader[]; profiles?: Profile[]; workspaces?: { id: string; name: string }[];
} = {}) {
  const paused: boolean[] = [];
  mockCommands({
    workspace_request: ({ request }) => {
      if (request.kind === "apps") return [TERMINAL, FIREFOX, FILES] as never;
      if (request.kind === "openWindows") return { available: true, reason: null, displays: [], windows: windows.map(running) } as never;
      throw new Error(`Unexpected ${request.kind}`);
    },
    leader_request: ({ request }) => {
      if (request.kind === "recordTrigger") paused.push(request.enabled);
      if (request.kind === "stillActive") return stillActive() as never;
      return null as never;
    },
    live_workspace_request: () => null as never,
  });
  let leaders = start;
  const closed = vi.fn();
  function Harness() {
    const [own, setOwn] = useState(start);
    const change = (next: Leader[]) => {
      leaders = next;
      setOwn(next);
    };
    return <>
      <ShortcutsPanel leaders={own} hyper={hyper} hyperPlace={hyperPlace} start={null} profiles={profiles} workspaces={workspaces} onLeaders={change} onClose={closed} />
      <button type="button" onClick={() => change(outside(own))}>Change the file</button>
    </>;
  }
  const { unmount } = render(<HostContext.Provider value={{ platform, wayland: false }}><Harness /></HostContext.Provider>);
  return { unmount, keys: (name = "Main") => shape(leaders.find((each) => each.name === name)?.items ?? []), leaders: () => leaders, paused, closed };
}

const row = (name: string) => screen.findByRole("row", { name: new RegExp(`^${name}`) });
const search = () => screen.getByRole("combobox");
const recorder = (name: string) => screen.getByRole("region", { name: `Shortcut for ${name}` });
const asked = (name: string) => within(recorder(name)).getByRole("status").textContent?.replace(/\s+/g, " ").trim();
const saved = () => within(screen.getByRole("contentinfo")).getByRole("status").textContent?.replace(/\s+/g, " ").trim();
const rows = () => screen.getAllByRole("rowgroup").map((group) => [group.getAttribute("aria-label"), within(group).getAllByRole("row").map((each) => each.querySelector("b")?.textContent)]);
const shortcuts = async (name: string) => within(await row(name)).queryAllByRole("button", { name: /^Change / }).map((chip) => chip.textContent);

describe("ShortcutsPanel", () => {
  beforeEach(() => {
    forgetInstalledApps();
    localStorage.clear();
  });

  it("finds an app and gives it a key without the mouse, then undoes it", async () => {
    const user = userEvent.setup();
    const { keys } = show([leader("Main", [])]);
    await row("Firefox");
    await user.keyboard("fire{Enter}");
    expect(asked("Firefox")).toMatch(/^Press a shortcut for Firefox\./);
    await user.keyboard("w");
    expect(keys()).toEqual({ w: "Firefox" });
    expect(saved()).toMatch(/W opens Firefox\./);
    expect(search()).toHaveFocus();
    await user.click(screen.getByRole("button", { name: "Undo" }));
    expect(keys()).toEqual({});
    expect(saved()).toBe("Undone.");
  });

  it("adds a second shortcut beside the first and shows both on the row", async () => {
    const user = userEvent.setup();
    const { keys } = show([leader("Main", [opens("f", FIREFOX)])]);
    await user.click(await row("Firefox"));
    expect(asked("Firefox")).toMatch(/^Press another shortcut for Firefox\./);
    await user.keyboard("w");
    expect(keys()).toEqual({ f: "Firefox", w: "Firefox" });
    expect(await shortcuts("Firefox")).toEqual(["Ctrl+Alt+SpaceF", "Ctrl+Alt+SpaceW"]);
    expect(saved()).toMatch(/W also opens Firefox\./);
  });

  it("shows four shortcuts on a row and counts the rest", async () => {
    const user = userEvent.setup();
    show([leader("Main", [..."abcde"].map((key) => opens(key, FIREFOX)))]);
    expect(await shortcuts("Firefox")).toHaveLength(4);
    await user.click(screen.getByRole("button", { name: "Show all 5 shortcuts for Firefox" }));
    expect(await shortcuts("Firefox")).toHaveLength(5);
  });

  it("changes one shortcut and leaves the others", async () => {
    const user = userEvent.setup();
    const { keys } = show([leader("Main", [opens("f", FIREFOX), opens("b", FIREFOX)])]);
    await user.click(within(await row("Firefox")).getByRole("button", { name: /then B for Firefox$/ }));
    expect(asked("Firefox")).toMatch(/^Press a new shortcut for Firefox, in place of/);
    await user.keyboard("w");
    expect(keys()).toEqual({ f: "Firefox", w: "Firefox" });
  });

  it("removes one shortcut with its cross, Backspace or the actions menu", async () => {
    const user = userEvent.setup();
    const { keys } = show([leader("Main", [..."abc"].map((key) => opens(key, FIREFOX)))]);
    await user.click(await row("Firefox"));
    await user.click(within(await row("Firefox")).getByRole("button", { name: /^Remove .* then A from Firefox$/ }));
    expect(keys()).toEqual({ b: "Firefox", c: "Firefox" });
    await user.keyboard("{Escape}");
    await user.click(within(await row("Firefox")).getByRole("button", { name: /then B for Firefox$/ }));
    await user.keyboard("{Backspace}");
    expect(keys()).toEqual({ c: "Firefox" });
    await user.keyboard("{Escape}");
    await user.click(screen.getByRole("button", { name: "Actions for Firefox" }));
    await user.click(screen.getByRole("menuitem", { name: /^Remove/ }));
    expect(keys()).toEqual({});
    expect(saved()).toMatch(/A?C no longer opens Firefox\./);
    await waitFor(() => expect(screen.getByRole("dialog")).toContainElement(document.activeElement as HTMLElement));
  });

  it("offers to move the app that holds a key, and moves it on Enter", async () => {
    const user = userEvent.setup();
    const { keys } = show([leader("Main", [opens("f", FILES)])]);
    await user.click(await row("Firefox"));
    await user.keyboard("f");
    expect(keys()).toEqual({ f: "Files" });
    expect(asked("Firefox")).toBe("F opens Files now.Or press another key.");
    expect(screen.getByRole("button", { name: /^Move Files to I/ })).toBeInTheDocument();
    await user.keyboard("{Enter}");
    expect(keys()).toEqual({ f: "Firefox", i: "Files" });
    expect(saved()).toMatch(/F opens Firefox\. Files moved to I\./);
    await user.click(screen.getByRole("button", { name: "Undo" }));
    expect(keys()).toEqual({ f: "Files" });
  });

  it("replaces the app that holds a key only when asked to", async () => {
    const user = userEvent.setup();
    const { keys } = show([leader("Main", [opens("f", FILES)])]);
    await user.click(await row("Firefox"));
    await user.keyboard("f");
    await user.click(screen.getByRole("button", { name: "Replace Files" }));
    expect(keys()).toEqual({ f: "Firefox" });
    expect(saved()).toMatch(/Files lost that shortcut\./);
  });

  it("swaps two apps when one takes the other's key", async () => {
    const user = userEvent.setup();
    const { keys } = show([leader("Main", [opens("f", FILES), opens("w", FIREFOX)])]);
    await user.click(within(await row("Firefox")).getByRole("button", { name: /^Change/ }));
    await user.keyboard("f{Enter}");
    expect(keys()).toEqual({ w: "Files", f: "Firefox" });
  });

  it("steps into a menu by its key and back out with Backspace", async () => {
    const user = userEvent.setup();
    const { keys } = show([leader("Main", [menu("a", "Apps", [opens("t", TERMINAL)])])]);
    await user.click(await row("Files"));
    await user.keyboard("a");
    expect(asked("Files")).toMatch(/^Press a key for Files in Apps\./);
    await user.keyboard("{Backspace}");
    expect(asked("Files")).toMatch(/^Press a shortcut for Files\./);
    await user.keyboard("at");
    expect(asked("Files")).toMatch(/^T opens Terminal now\./);
    await user.keyboard("g");
    expect(keys()).toEqual({ a: { t: "Terminal", g: "Files" } });
    expect(await shortcuts("Files")).toEqual(["Ctrl+Alt+SpaceAG"]);
  });

  it("follows the leader you press, and Hyper held with a key", async () => {
    const user = userEvent.setup();
    const { keys, leaders } = show([leader("Main", []), leader("Code", [], { key: "MetaRight", mode: "tap" })], { hyper: true });
    await user.click(await row("Files"));
    fireEvent.keyDown(window, { key: "Meta", code: "MetaRight", metaKey: true });
    await user.keyboard("f");
    expect(keys("Code")).toEqual({ f: "Files" });
    expect(keys("Main")).toEqual({});
    await user.click(await row("Files"));
    fireEvent.keyDown(window, { key: "Í", code: "KeyG", ctrlKey: true, altKey: true, shiftKey: true, metaKey: true });
    expect(leaders().map(({ name, trigger }) => `${name} ${trigger.mode}`)).toEqual(["Main shortcut", "Code tap", "Hyper Key hyper"]);
    expect(Object.values(keys("Hyper Key"))).toEqual(["Files"]);
  });

  const pressSuper = (type: "keyDown" | "keyUp") => fireEvent[type](window, { key: "Super", code: "OSLeft", ctrlKey: true, altKey: true });

  it("records Hyper held with a key on X11, where Hyper hides the window's focus and WebKit doesn't say Super is held", async () => {
    const user = userEvent.setup();
    let active = true;
    const { keys } = show([leader("Main", [])], { hyper: true, hyperPlace: "CapsLock", stillActive: () => active });
    await user.click(await row("Files"));
    fireEvent.blur(window);
    await act(() => new Promise((done) => { setTimeout(done, 250); }));
    expect(asked("Files")).toMatch(/^Press a shortcut for Files\./);
    fireEvent.focus(window);
    pressSuper("keyDown");
    fireEvent.keyDown(window, { key: "K", code: "KeyK", ctrlKey: true, altKey: true, shiftKey: true });
    pressSuper("keyUp");
    expect(keys("Hyper Key")).toEqual({ k: "Files" });
    expect(keys("Main")).toEqual({});
    await user.click(await row("Firefox"));
    await user.keyboard("w");
    expect(keys("Hyper Key")).toEqual({ k: "Files", w: "Firefox" });
    await user.click(await row("Terminal"));
    fireEvent.blur(window);
    active = false;
    await waitFor(() => expect(screen.queryByRole("region")).not.toBeInTheDocument());
  });

  it("records the Hyper key itself held with a key on Wayland, and a key after it as before", async () => {
    const user = userEvent.setup();
    const { keys } = show([leader("Main", []), leader("Jump", [], { key: "F12", mode: "tap" })], { hyper: true, hyperPlace: "CapsLock" });
    await user.click(await row("Files"));
    fireEvent.keyDown(window, { key: "CapsLock", code: "CapsLock" });
    fireEvent.keyDown(window, { key: "K", code: "KeyK" });
    fireEvent.keyUp(window, { key: "CapsLock", code: "CapsLock" });
    expect(keys("Hyper Key")).toEqual({ k: "Files" });
    await user.click(await row("Firefox"));
    fireEvent.keyDown(window, { key: "F12", code: "F12" });
    await user.keyboard("w");
    expect(keys("Jump")).toEqual({ w: "Firefox" });
    expect(keys("Main")).toEqual({});
  });

  it("chooses a Shortcut leader pressed with Hyper", async () => {
    const user = userEvent.setup();
    const { keys } = show([leader("Main", []), leader("Jump", [], { key: "Hyper+Space" })], { hyper: true, hyperPlace: "CapsLock" });
    await user.click(await row("Files"));
    pressSuper("keyDown");
    fireEvent.keyDown(window, { key: " ", code: "Space", ctrlKey: true, altKey: true, shiftKey: true });
    pressSuper("keyUp");
    await user.keyboard("j");
    expect(keys("Jump")).toEqual({ j: "Files" });
  });

  it("chooses a leader with its button and keeps it for the next app", async () => {
    const user = userEvent.setup();
    const { keys } = show([leader("Main", []), leader("Hyper Key", [], HYPER)], { hyper: true });
    await user.click(await row("Files"));
    await user.click(screen.getByRole("radio", { name: "Hyper" }));
    await user.keyboard("{Shift>}Y{/Shift}");
    await user.click(await row("Firefox"));
    await user.keyboard("é");
    expect(asked("Firefox")).toMatch(/Hyper takes a letter, number/);
    await user.keyboard("w");
    expect(keys("Hyper Key")).toEqual({ y: "Files", w: "Firefox" });
  });

  it("leaves Hyper out when it is not available", async () => {
    const user = userEvent.setup();
    show([leader("Main", []), leader("Hyper Key", [opens("t", TERMINAL)], HYPER)]);
    expect(await shortcuts("Terminal")).toEqual([]);
    await user.click(await row("Terminal"));
    expect(screen.queryByRole("radio", { name: "Hyper" })).not.toBeInTheDocument();
  });

  it("explains keys it cannot use and cancels on Escape without closing", async () => {
    const user = userEvent.setup();
    const { keys, closed } = show([leader("Main", [])]);
    await user.click(await row("Files"));
    await user.keyboard("?");
    expect(asked("Files")).toMatch(/belong to every menu/);
    await user.keyboard("{Control>}b{/Control}");
    expect(asked("Files")).toMatch(/^Press a shortcut for Files\.Start with Ctrl\+Alt\+Space\./);
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("region")).not.toBeInTheDocument();
    expect(keys()).toEqual({});
    await user.click(await row("Files"));
    await user.keyboard("{F5}");
    expect(keys()).toEqual({ F5: "Files" });
    expect(closed).not.toHaveBeenCalled();
    await user.keyboard("{Escape}");
    expect(closed).toHaveBeenCalledOnce();
  });

  it("does one thing for each press, however long the key is held", async () => {
    const user = userEvent.setup();
    const { keys } = show([leader("Main", [opens("f", FILES)])]);
    await row("Firefox");
    await user.keyboard("fire{Enter>5/}");
    expect(keys()).toEqual({ f: "Files" });
    await user.keyboard("{f>5/}");
    expect(keys()).toEqual({ f: "Files" });
    await user.keyboard("{w>5/}");
    expect(keys()).toEqual({ f: "Files", w: "Firefox" });
    expect(search()).toHaveValue("fire");
  });

  it("takes a fresh press on Linux that WebKit marks as a repeat", async () => {
    const user = userEvent.setup();
    const { keys } = show([leader("Main", [])]);
    await user.click(await row("Firefox"));
    fireEvent.keyDown(window, { key: "w", code: "KeyW", repeat: true });
    expect(keys()).toEqual({ w: "Firefox" });
  });

  it("uses the Latin letter of a key that types another script", async () => {
    const user = userEvent.setup();
    const { keys } = show([leader("Main", [])]);
    await user.click(await row("Firefox"));
    fireEvent.keyDown(window, { key: "ц", code: "KeyW" });
    expect(keys()).toEqual({ w: "Firefox" });
  });

  it("keeps listening when focus is lost, as a click does in WebKit", async () => {
    const user = userEvent.setup();
    const { keys } = show([leader("Main", [])]);
    await user.click(await row("Firefox"));
    act(() => (document.activeElement as HTMLElement).blur());
    await user.keyboard("w");
    expect(keys()).toEqual({ w: "Firefox" });
  });

  it("pauses leaders while it records, again after a save ends the pause, and stops when the window loses focus", async () => {
    const user = userEvent.setup();
    const { paused } = show([leader("Main", [])]);
    await user.click(await row("Firefox"));
    await waitFor(() => expect(paused).toEqual([true]));
    await act(() => emit(CONFIG_CHANGED_EVENT, { revision: "l2" }));
    await waitFor(() => expect(paused).toEqual([true, true]));
    fireEvent.blur(window);
    await waitFor(() => expect(paused).toEqual([true, true, false]));
    expect(screen.queryByRole("region")).not.toBeInTheDocument();
  });

  it("takes the suggested key with Tab after a search, and leaves Tab alone before one", async () => {
    const user = userEvent.setup();
    const { keys } = show([leader("Main", [])]);
    await row("Firefox");
    await user.tab();
    expect(keys()).toEqual({});
    await user.click(search());
    await user.keyboard("fire");
    await user.tab();
    expect(keys()).toEqual({ f: "Firefox" });
  });

  it("suggests keys for every open app without one, and keeps the ones you leave in", async () => {
    const user = userEvent.setup();
    const { keys } = show([leader("Main", [opens("x", TERMINAL)])], { windows: [FIREFOX, FILES, TERMINAL] });
    await user.click(await screen.findByRole("button", { name: "Suggest 2 keys" }));
    expect(keys()).toEqual({ x: "Terminal" });
    expect(rows()).toEqual([["Open now", ["Files", "Firefox"]]]);
    await user.click(screen.getByRole("button", { name: "Skip Files" }));
    expect(rows()).toEqual([["Open now", ["Firefox"]]]);
    await user.click(screen.getByRole("button", { name: /^Keep 1 key/ }));
    expect(keys()).toEqual({ x: "Terminal", i: "Firefox" });
    await user.click(screen.getByRole("button", { name: "Undo" }));
    expect(keys()).toEqual({ x: "Terminal" });
  });

  it("says so when a leader has no free key to suggest", async () => {
    const user = userEvent.setup();
    show([leader("Main", [..."abcdefghijklmnopqrstuvwxyz0123456789"].map((key) => opens(key, TERMINAL)))], { windows: [FIREFOX, FILES] });
    await user.click(await screen.findByRole("button", { name: "Suggest 2 keys" }));
    expect(saved()).toMatch(/has no free keys to suggest\.$/);
    expect(rows()).toEqual([["All apps", ["Files", "Firefox", "Terminal"]]]);
  });

  it("lists everything from A to Z, and remembers how you group it", async () => {
    const user = userEvent.setup();
    const leaders = [leader("Main", [opens("t", TERMINAL)])];
    const { unmount } = show(leaders, { windows: [FIREFOX], profiles: [{ id: "shop", name: "Shop", items: [] }] });
    await row("Files");
    expect(rows()).toEqual([["All apps", ["Files", "Firefox", "Shop", "Terminal"]]]);
    await user.click(screen.getByRole("button", { name: "Group by: None" }));
    await user.click(screen.getByRole("menuitem", { name: "Open now" }));
    expect(rows()).toEqual([["Open now", ["Firefox"]], ["Not open", ["Files", "Shop", "Terminal"]]]);
    expect(search()).toHaveFocus();
    unmount();
    show(leaders);
    expect(await screen.findByRole("button", { name: "Group by: Open now" })).toBeVisible();
  });

  it("moves an app to With shortcuts once it has one, and keeps it chosen", async () => {
    localStorage.setItem("nimble.leaderCuts.shortcutsGroupBy", "shortcuts");
    const user = userEvent.setup();
    show([leader("Main", [opens("t", TERMINAL)])]);
    await user.click(await row("Files"));
    await user.keyboard("w");
    expect(rows()).toEqual([["With shortcuts", ["Files", "Terminal"]], ["Without shortcuts", ["Firefox"]]]);
    expect(await row("Files")).toHaveAttribute("aria-selected", "true");
  });

  it("gives a typed link and a Bench a key", async () => {
    const user = userEvent.setup();
    const { keys, leaders } = show([leader("Main", [])], { profiles: [{ id: "shop", name: "Shop", items: [] }] });
    await row("Shop");
    await user.keyboard("example.com{Enter}e");
    await user.clear(search());
    await user.keyboard("shop{Enter}s");
    expect(keys()).toEqual({ e: "example.com", s: "Launch Shop" });
    expect(leaders()[0].items[1]).toMatchObject({ type: "workspace", profileId: "shop", mode: "activate" });
  });

  it("chooses the Workspace an app opens on", async () => {
    const user = userEvent.setup();
    const { leaders } = show([leader("Main", [opens("f", FIREFOX), opens("w", FIREFOX)])], { workspaces: [{ id: "mail", name: "Post" }] });
    await row("Firefox");
    await user.click(screen.getByRole("button", { name: "Actions for Firefox" }));
    await user.click(screen.getByRole("menuitem", { name: "Open on Post" }));
    expect(leaders()[0].items).toEqual([expect.objectContaining({ opensOn: "mail" }), expect.objectContaining({ opensOn: "mail" })]);
    expect(saved()).toMatch(/^Firefox opens on Post\./);
  });

  it("undoes only its own key after the file changed", async () => {
    const user = userEvent.setup();
    const { keys } = show([leader("Main", [])], { outside: ([main]) => [{ ...main, items: [...main.items, opens("x", TERMINAL)] }] });
    await user.click(await row("Firefox"));
    await user.keyboard("w");
    await user.click(screen.getByRole("button", { name: "Change the file" }));
    await user.click(screen.getByRole("button", { name: "Undo" }));
    expect(keys()).toEqual({ x: "Terminal" });
  });

  it("stops offering Undo once its key was changed in the file", async () => {
    const user = userEvent.setup();
    show([leader("Main", [])], { outside: ([main]) => [{ ...main, items: [opens("w", TERMINAL)] }] });
    await user.click(await row("Firefox"));
    await user.keyboard("w");
    await user.click(screen.getByRole("button", { name: "Change the file" }));
    expect(screen.queryByRole("button", { name: "Undo" })).not.toBeInTheDocument();
  });

  it("clears the search before Escape closes the panel", async () => {
    const user = userEvent.setup();
    const { closed } = show([leader("Main", [])]);
    await row("Firefox");
    await user.keyboard("zzz");
    expect(screen.getByText(/Nothing matches “zzz”/)).toBeInTheDocument();
    await user.keyboard("{Escape}");
    expect(search()).toHaveValue("");
    expect(closed).not.toHaveBeenCalled();
  });
});
