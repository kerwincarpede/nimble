import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { beforeEach, describe, expect, it } from "vitest";
import { HostContext } from "../app/platform";
import { appItem } from "../onboarding/setup";
import { mockCommands } from "../test/mockCommands";
import type { InstalledApp } from "../workspace/api";
import { forgetInstalledApps } from "../workspace/apps";
import AppShortcuts from "./AppShortcuts";
import { namedItem } from "./keymap";
import { newLeader, type Leader, type MenuItem } from "./types";

const app = (name: string): InstalledApp => ({ name, app: { kind: "desktopId", id: `${name}.desktop` } });
const FIREFOX = app("Firefox");
const FILES = app("Files");
const TERMINAL = app("Terminal");

const leader = (id: string, name: string, items: MenuItem[], mode: "shortcut" | "hyper" = "shortcut"): Leader =>
  ({ ...newLeader(name), id, trigger: { key: mode === "hyper" ? "Hyper" : "Control+Alt+Space", mode, holdMs: 300 }, items });

function show(start: Leader[], hyper = true) {
  mockCommands({
    workspace_request: ({ request }) => {
      if (request.kind === "apps") return [TERMINAL, FIREFOX, FILES] as never;
      throw new Error(`Unexpected ${request.kind}`);
    },
  });
  let leaders = start;
  function Harness() {
    const [own, setOwn] = useState(start);
    return <AppShortcuts leaders={own} hyper={hyper} onLeaders={(next) => {
      leaders = next;
      setOwn(next);
    }} onClose={() => {}} />;
  }
  render(<HostContext.Provider value={{ platform: "linux", wayland: false }}><Harness /></HostContext.Provider>);
  const keysOf = (which: Leader | undefined) => Object.fromEntries((which?.items ?? []).map((item) => [item.key, item.type === "action" ? item.action.label : item.label]));
  return {
    keys: (name: string) => keysOf(leaders.find((each) => each.name === name)),
    leaders: () => leaders,
  };
}

const cell = (app: string, column: string) => screen.getByRole("button", { name: new RegExp(`^${app}, ${column}[.:]`) });
const message = () => screen.getByRole("status").textContent?.replace(/\s+/g, " ").trim();
const rows = () => screen.getAllByRole("row").slice(1).map((row) => within(row).getByRole("rowheader").textContent?.slice(2));

describe("AppShortcuts", () => {
  beforeEach(forgetInstalledApps);

  it("lists apps with a shortcut first and filters them by name", async () => {
    const user = userEvent.setup();
    show([leader("main", "Main", [appItem("t", TERMINAL, "linux")])]);
    await screen.findByRole("rowheader", { name: /Terminal/ });
    expect(rows()).toEqual(["Terminal", "Files", "Firefox"]);
    await user.type(screen.getByRole("searchbox", { name: "Search installed apps" }), "fi");
    expect(rows()).toEqual(["Files", "Firefox"]);
  });

  it("sets a leader key with a click and a key press, then undoes it", async () => {
    const user = userEvent.setup();
    const { keys } = show([leader("main", "Main", [])]);
    await user.click(await screen.findByRole("button", { name: /^Firefox, Main:/ }));
    expect(message()).toMatch(/^Press a key for Firefox in Main\./);
    await user.keyboard("w");
    expect(keys("Main")).toEqual({ w: "Firefox" });
    expect(cell("Firefox", "Main")).toHaveAccessibleName("Firefox, Main: W. Click, then press a key.");
    await user.click(screen.getByRole("button", { name: "Undo" }));
    expect(keys("Main")).toEqual({});
    expect(message()).toBe("Undone.");
  });

  it("accepts named keys, refuses reserved ones and stops on Escape", async () => {
    const user = userEvent.setup();
    const { keys } = show([leader("main", "Main", [])]);
    await user.click(await screen.findByRole("button", { name: /^Files, Main:/ }));
    await user.keyboard("?");
    expect(message()).toMatch(/Esc, ⌫ and \? are kept for every menu\./);
    await user.keyboard("{Escape}");
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    expect(keys("Main")).toEqual({});
    await user.click(cell("Files", "Main"));
    await user.keyboard("{F5}");
    expect(keys("Main")).toEqual({ F5: "Files" });
  });

  it("clears a key with its button or Backspace", async () => {
    const user = userEvent.setup();
    const { keys } = show([leader("main", "Main", [appItem("t", TERMINAL, "linux"), appItem("f", FILES, "linux")])]);
    await user.click(await screen.findByRole("button", { name: "Clear Main key for Terminal" }));
    expect(keys("Main")).toEqual({ f: "Files" });
    expect(message()).toMatch(/^Terminal no longer has a Main key\./);
    await user.click(cell("Files", "Main"));
    await user.keyboard("{Backspace}");
    expect(keys("Main")).toEqual({});
  });

  it("warns about a taken key and replaces it on a second press", async () => {
    const user = userEvent.setup();
    const { keys } = show([leader("main", "Main", [appItem("f", FILES, "linux")])]);
    await user.click(await screen.findByRole("button", { name: /^Firefox, Main:/ }));
    await user.keyboard("f");
    expect(keys("Main")).toEqual({ f: "Files" });
    expect(message()).toBe("F already opens Files in Main. Press F again to replace it.");
    expect(cell("Firefox", "Main")).toHaveTextContent("FFiles");
    await user.keyboard("f");
    expect(keys("Main")).toEqual({ f: "Firefox" });
    expect(message()).toMatch(/opens Firefox\. Files no longer has a key there\./);
    await user.click(screen.getByRole("button", { name: "Undo" }));
    expect(keys("Main")).toEqual({ f: "Files" });
  });

  it("listens in another cell pressed while a taken-key warning shows", async () => {
    const user = userEvent.setup();
    const { keys } = show([leader("main", "Main", [appItem("w", FILES, "linux")]), leader("hyper", "Hyper Key", [appItem("b", FIREFOX, "linux")], "hyper")]);
    await user.click(await screen.findByRole("button", { name: /^Firefox, Main:/ }));
    await user.keyboard("w");
    expect(message()).toBe("W already opens Files in Main. Press W again to replace it.");
    // Leaving the warned cell can move the grid, so the button may come up elsewhere: the press alone must start listening.
    await user.pointer({ keys: "[MouseLeft>]", target: cell("Terminal", "Hyper Key") });
    expect(cell("Terminal", "Hyper Key")).toHaveAccessibleName(/^Terminal, Hyper Key\. Listening\./);
    expect(cell("Terminal", "Hyper Key")).toHaveFocus();
    await user.pointer({ keys: "[/MouseLeft]", target: screen.getByRole("status") });
    await user.keyboard("b");
    expect(message()).toBe("B already opens Firefox in Hyper Key. Press B again to replace it.");
    expect(keys("Main")).toEqual({ w: "Files" });
  });

  it("moves an app's own key instead of adding a second one", async () => {
    const user = userEvent.setup();
    const { keys } = show([leader("main", "Main", [namedItem(appItem("t", TERMINAL, "linux"), "Shell", false)])]);
    await user.click(await screen.findByRole("button", { name: /^Terminal, Main:/ }));
    await user.keyboard("s");
    expect(keys("Main")).toEqual({ s: "Shell" });
  });

  it("keeps a sub-menu out of reach and shows sub-menu keys read-only", async () => {
    const user = userEvent.setup();
    const tools: MenuItem = { type: "submenu", key: "o", label: "Tools", items: [appItem("t", TERMINAL, "linux")] };
    const { keys } = show([leader("main", "Main", [tools])]);
    const row = (await screen.findByRole("rowheader", { name: /Terminal/ })).closest("tr")!;
    expect(within(row).getByText("O then T")).toBeVisible();
    expect(cell("Terminal", "Main")).toHaveAccessibleName("Terminal, Main: no key. Click, then press a key.");
    await user.click(cell("Files", "Main"));
    await user.keyboard("o");
    expect(message()).toBe("O opens the Tools menu in Main. Choose another key.");
    expect(keys("Main")).toEqual({ o: "Tools" });
  });

  it("gives one app both a Hyper key and a leader key, creating the Hyper Key leader", async () => {
    const user = userEvent.setup();
    const { keys, leaders } = show([leader("main", "Main", []), leader("code", "Code", [])]);
    expect(screen.getAllByRole("columnheader").map((header) => header.firstElementChild?.textContent)).toEqual(["App", "Hyper Key", "Main", "Code"]);
    await user.click(await screen.findByRole("button", { name: /^Terminal, Hyper Key:/ }));
    await user.keyboard("t");
    expect(leaders().map(({ name, trigger }) => `${name} ${trigger.mode}`)).toEqual(["Main shortcut", "Code shortcut", "Hyper Key hyper"]);
    await user.click(cell("Terminal", "Code"));
    await user.keyboard("1");
    expect(keys("Hyper Key")).toEqual({ t: "Terminal" });
    expect(keys("Code")).toEqual({ 1: "Terminal" });
    expect(keys("Main")).toEqual({});
    await user.click(cell("Terminal", "Hyper Key"));
    await user.keyboard("é");
    expect(message()).toMatch(/^Hyper keys are letters, numbers, punctuation/);
    await user.keyboard("{Shift>}Y{/Shift}");
    expect(keys("Hyper Key")).toEqual({ y: "Terminal" });
    await user.click(cell("Files", "Hyper Key"));
    await user.keyboard("{Shift>}Y{/Shift}");
    expect(message()).toBe("Y already opens Terminal in Hyper Key. Press Y again to replace it.");
    expect(leaders().filter(({ trigger }) => trigger.mode === "hyper")).toHaveLength(1);
  });

  it("warns before taking a named Hyper key another app holds", async () => {
    const user = userEvent.setup();
    const { keys } = show([leader("main", "Main", []), leader("hyper", "Hyper Key", [appItem("F5", FILES, "linux")], "hyper")]);
    await user.click(await screen.findByRole("button", { name: /^Firefox, Hyper Key:/ }));
    await user.keyboard("{F5}");
    expect(message()).toBe("F5 already opens Files in Hyper Key. Press F5 again to replace it.");
    expect(keys("Hyper Key")).toEqual({ F5: "Files" });
    await user.keyboard("{F5}");
    expect(keys("Hyper Key")).toEqual({ F5: "Firefox" });
  });

  it("hides the Hyper column when Hyper is not available", async () => {
    show([leader("main", "Main", []), leader("hyper", "Hyper Key", [appItem("t", TERMINAL, "linux")], "hyper")], false);
    await screen.findByRole("rowheader", { name: /Terminal/ });
    expect(screen.queryByRole("columnheader", { name: /Hyper/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^Terminal, Hyper Key/ })).not.toBeInTheDocument();
    expect(rows()).toEqual(["Files", "Firefox", "Terminal"]);
  });
});
