import { fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { beforeEach, describe, expect, it } from "vitest";
import { HostContext } from "../app/platform";
import { appItem } from "../onboarding/setup";
import { mockCommands } from "../test/mockCommands";
import type { InstalledApp, OpenWindow } from "../workspace/api";
import { forgetInstalledApps } from "../workspace/apps";
import QuickAssign from "./QuickAssign";
import { newLeader, type MenuItem } from "./types";

const app = (name: string): InstalledApp => ({ name, app: { kind: "desktopId", id: `${name}.desktop` } });
const FIREFOX = app("Firefox");
const FILES = app("Files");
const TERMINAL = app("Terminal");

function show(start: MenuItem[], installed = [FILES, FIREFOX, TERMINAL], windows: OpenWindow[] = [], outside: (items: MenuItem[]) => MenuItem[] = (items) => items) {
  mockCommands({
    workspace_request: ({ request }) => {
      if (request.kind === "apps") return installed as never;
      if (request.kind === "openWindows") return { available: true, reason: null, displays: [], windows };
      throw new Error(`Unexpected ${request.kind}`);
    },
  });
  let items = start;
  function Harness() {
    const [own, setOwn] = useState(start);
    const leader = { ...newLeader("Main"), trigger: { key: "Control+Alt+Space", mode: "shortcut" as const, holdMs: 300 }, items: own };
    const change = (next: MenuItem[]) => {
      items = next;
      setOwn(next);
    };
    return <>
      <QuickAssign leader={leader} onItems={change} onClose={() => {}} />
      <button type="button" onClick={() => change(outside(own))}>Change the file</button>
    </>;
  }
  render(<HostContext.Provider value={{ platform: "linux", wayland: false }}><Harness /></HostContext.Provider>);
  return () => Object.fromEntries(items.map((item) => [item.key, item.type === "action" ? item.action.label : item.label]));
}

const message = () => screen.getByRole("status").textContent?.replace(/(Ctrl|Alt)(?=\S)/g, "$1 ").replace(/\s+/g, " ").trim();

describe("QuickAssign", () => {
  beforeEach(forgetInstalledApps);

  it("undoes only its own key after the file changed", async () => {
    const user = userEvent.setup();
    const keys = show([appItem("w", FILES, "linux")], undefined, undefined, (items) => [...items, appItem("x", TERMINAL, "linux")]);
    await screen.findByRole("option", { name: /Firefox/ });
    await user.keyboard("fire{Enter}ww");
    expect(keys()).toEqual({ w: "Firefox" });
    await user.click(screen.getByRole("button", { name: "Change the file" }));
    await user.click(screen.getByRole("button", { name: "Undo" }));
    expect(keys()).toEqual({ w: "Files", x: "Terminal" });
  });

  it("finds an app, gives it a letter and undoes it without the mouse", async () => {
    const user = userEvent.setup();
    const keys = show([]);
    await screen.findByRole("option", { name: /Firefox/ });
    await user.keyboard("fire{Enter}w");
    expect(keys()).toEqual({ w: "Firefox" });
    expect(message()).toMatch(/^Ctrl Alt Space then W opens Firefox\./);
    await user.click(screen.getByRole("button", { name: "Undo" }));
    expect(keys()).toEqual({});
  });

  it("does one thing for each press, however long the key is held", async () => {
    const user = userEvent.setup();
    const keys = show([appItem("f", FILES, "linux")]);
    await screen.findByRole("option", { name: /Firefox/ });
    await user.keyboard("fire{Enter>5/}");
    expect(screen.getByText(/Press a letter for/)).toHaveTextContent("Press a letter for Firefox.");
    expect(keys()).toEqual({ f: "Files" });
    await user.keyboard("{f>5/}");
    expect(keys()).toEqual({ f: "Files" });
    expect(message()).toMatch(/^F already opens Files\./);
    await user.keyboard("{f>5/}");
    expect(keys()).toEqual({ f: "Firefox" });
    expect(screen.getByRole("combobox")).toHaveValue("");
    await user.keyboard("{e>3/}");
    expect(screen.getByRole("combobox")).toHaveValue("eee");
  });

  it("puts open apps first when a window reports another name for its app", async () => {
    const code: InstalledApp = { name: "Visual Studio Code", app: { kind: "bundleId", id: "com.microsoft.VSCode" } };
    const calendar: InstalledApp = { name: "Calendar", app: { kind: "bundleId", id: "com.apple.iCal" } };
    show([], [calendar, code], [{ id: "1", app: code.app, appName: "Code", title: "", displayId: "1", rect: { x: 0, y: 0, width: 100, height: 100 } }]);
    expect(await screen.findByRole("option", { name: /Visual Studio Code.*Running/ })).toBeInTheDocument();
    expect(screen.getAllByRole("option").map((option) => option.textContent)).toEqual([expect.stringContaining("Visual Studio Code"), expect.not.stringContaining("Running")]);
  });

  it("asks before taking a used letter, then replaces it", async () => {
    const user = userEvent.setup();
    const keys = show([appItem("f", FILES, "linux")]);
    await screen.findByRole("option", { name: /Firefox/ });
    await user.keyboard("fire{Enter}f");
    expect(keys()).toEqual({ f: "Files" });
    expect(screen.getByText("Use F")).toBeVisible();
    expect(message()).toMatch(/^F already opens Files\. Press F again to replace it, or Space to move Files to [A-Z]\s?\.$/);
    await user.keyboard("f");
    expect(keys()).toEqual({ f: "Firefox" });
  });

  it("moves the other app to a free letter with Space", async () => {
    const user = userEvent.setup();
    const keys = show([appItem("f", FILES, "linux")]);
    await screen.findByRole("option", { name: /Firefox/ });
    await user.keyboard("fire{Enter}f ");
    const after = keys();
    expect(after.f).toBe("Firefox");
    expect(Object.values(after).sort()).toEqual(["Files", "Firefox"]);
  });

  it("takes the plain letter and leaves the app on the same letter with Shift", async () => {
    const user = userEvent.setup();
    const keys = show([appItem("F", FILES, "linux"), appItem("f", TERMINAL, "linux")]);
    await screen.findByRole("option", { name: /Firefox/ });
    await user.keyboard("fire{Enter}f");
    expect(message()).toMatch(/^F already opens Terminal\./);
    await user.keyboard("f");
    expect(keys()).toEqual({ F: "Files", f: "Firefox" });
  });

  it("asks before an app moves from a letter with Shift to the same letter without it", async () => {
    const user = userEvent.setup();
    const keys = show([appItem("F", FIREFOX, "linux"), appItem("f", TERMINAL, "linux")]);
    await screen.findByRole("option", { name: /Firefox/ });
    await user.keyboard("fire{Enter}f");
    expect(message()).toMatch(/^F already opens Terminal\..* to move Terminal to T\.$/);
    await user.keyboard(" ");
    expect(keys()).toEqual({ f: "Firefox", t: "Terminal" });
  });

  it("takes the Latin letter of a key a Russian layout types ы with", async () => {
    const user = userEvent.setup();
    const keys = show([]);
    await screen.findByRole("option", { name: /Firefox/ });
    await user.keyboard("fire{Enter}");
    fireEvent.keyDown(screen.getByRole("combobox", { name: "Search installed apps" }), { key: "ы", code: "KeyS" });
    expect(keys()).toEqual({ s: "Firefox" });
  });

  it("goes back to search with Escape and removes a key", async () => {
    const user = userEvent.setup();
    const keys = show([appItem("t", TERMINAL, "linux")]);
    await user.click(await screen.findByRole("option", { name: /Terminal/ }));
    expect(screen.getByRole("combobox")).toHaveAttribute("readonly");
    await user.keyboard("{Escape}");
    expect(screen.getByRole("combobox")).not.toHaveAttribute("readonly");
    await user.click(within(screen.getByRole("group", { name: "App letters" })).getByRole("button", { name: "T, Terminal" }));
    await user.click(screen.getByRole("button", { name: "Remove key" }));
    expect(keys()).toEqual({});
  });
});
