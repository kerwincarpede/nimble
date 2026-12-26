import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { beforeEach, describe, expect, it } from "vitest";
import { HostContext } from "../app/platform";
import { appItem } from "../onboarding/setup";
import { mockCommands } from "../test/mockCommands";
import type { InstalledApp } from "../workspace/api";
import { forgetInstalledApps } from "../workspace/apps";
import QuickAssign from "./QuickAssign";
import { newLeader, type MenuItem } from "./types";

const app = (name: string): InstalledApp => ({ name, app: { kind: "desktopId", id: `${name}.desktop` } });
const FIREFOX = app("Firefox");
const FILES = app("Files");
const TERMINAL = app("Terminal");

function show(start: MenuItem[]) {
  mockCommands({
    workspace_request: ({ request }) => {
      if (request.kind === "apps") return [FILES, FIREFOX, TERMINAL] as never;
      if (request.kind === "openWindows") return { available: false, reason: "", displays: [], windows: [] };
      throw new Error(`Unexpected ${request.kind}`);
    },
  });
  let items = start;
  function Harness() {
    const [own, setOwn] = useState(start);
    const leader = { ...newLeader("Main"), trigger: { key: "Control+Alt+Space", mode: "shortcut" as const, holdMs: 300 }, items: own };
    return <QuickAssign leader={leader} onItems={(next) => {
      items = next;
      setOwn(next);
    }} onClose={() => {}} />;
  }
  render(<HostContext.Provider value={{ platform: "linux", wayland: false }}><Harness /></HostContext.Provider>);
  return () => Object.fromEntries(items.map((item) => [item.key, item.type === "action" ? item.action.label : item.label]));
}

const message = () => screen.getByRole("status").textContent?.replace(/(Ctrl|Alt)(?=\S)/g, "$1 ").replace(/\s+/g, " ").trim();

describe("QuickAssign", () => {
  beforeEach(forgetInstalledApps);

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
