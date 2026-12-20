import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { HostContext } from "../app/platform";
import type { Platform } from "../runtime/types";
import { choose } from "../test/choose";
import type { ManagementStatus, WorkspaceSnapshot } from "./api";
import MousePage from "./MousePage";
import type { TilingSettings } from "./tiling";

function page({ platform = "macos", wayland = false, tiling = null, status = {} }: {
  platform?: Platform;
  wayland?: boolean;
  tiling?: TilingSettings | null;
  status?: Partial<ManagementStatus>;
} = {}) {
  let saved: TilingSettings = tiling ?? {};
  const snapshot = {
    folder: "/test/nimble", revision: "r1", upgraded: false, upgradeError: null, problem: null, notice: null, benches: [],
    workspaces: [], overlay: "", tiling, leaderKeys: [],
    status: { ownership: "manager", enabled: true, displays: [], ...status },
  } as WorkspaceSnapshot;
  const save = (update: (current: TilingSettings, snapshot: WorkspaceSnapshot) => TilingSettings) => {
    saved = update(saved, snapshot);
    return Promise.resolve(true);
  };
  render(<HostContext.Provider value={{ platform, wayland }}><MousePage snapshot={snapshot} disabled={false} save={save} saveStatus={null} /></HostContext.Provider>);
  return { saved: () => saved };
}

describe("Mouse and trackpad", () => {
  it("starts with ⌃ ⌥ on a Mac and saves the key the user picks", async () => {
    const user = userEvent.setup();
    const { saved } = page({ tiling: { zoneDragModifier: "command" } });
    const card = screen.getByRole("region", { name: "Move and resize" });
    expect(card).toHaveTextContent("Right-drag, or add ⇧, to resize it");
    const key = screen.getByRole("combobox", { name: "Move key" });
    expect(key).toHaveTextContent("⌃ ⌥");
    await choose(user, key, "⌘ ⌥");
    expect(saved()).toEqual({ zoneDragModifier: "command", pointer: { moveDragModifier: "command-option" } });
  });

  it("starts off on Windows and says only right-drag resizes with Alt Shift", async () => {
    const user = userEvent.setup();
    const { saved } = page({ platform: "windows", tiling: { pointer: { moveDragModifier: "option" } } });
    const key = screen.getByRole("combobox", { name: "Move key" });
    expect(key).toHaveTextContent("Off");
    expect(screen.getByText(/Turn on a key/)).toBeInTheDocument();
    await choose(user, key, "Alt Shift");
    expect(saved().pointer).toEqual({ moveDragModifier: "option", desktopMoveDragModifier: "alt-shift" });
  });

  it("names a key the X11 desktop refused", () => {
    page({ platform: "linux", tiling: { pointer: { desktopMoveDragModifier: "super" } }, status: { moveDragRefused: true } });
    expect(screen.getByRole("status")).toHaveTextContent("Another app holds Super-drag on this desktop");
  });

  it("explains that Wayland moves windows its own way", () => {
    page({ platform: "linux", wayland: true });
    expect(screen.getByRole("combobox", { name: "Move key" })).toBeDisabled();
    expect(within(screen.getByRole("region", { name: "Move and resize" })).getByText(/Not available on Wayland yet/)).toBeInTheDocument();
    const wheel = screen.getByRole("region", { name: "Wheel and buttons" });
    expect(wheel).toHaveTextContent("Bind the wheel to nimble commands in your compositor");
    expect(wheel).toHaveTextContent("Workspace bar only");
    expect(wheel).not.toHaveTextContent("Everywhere");
  });

  it("lists the Mac's wheel bindings and saves the command picked for one", async () => {
    const user = userEvent.setup();
    const { saved } = page({ tiling: { gestures: { "Alt+MiddleClick": { run: "open -a Terminal" } } } });
    const card = screen.getByRole("region", { name: "Wheel and buttons" });
    const list = within(card).getByRole("list", { name: "Wheel and button bindings" });
    expect(within(list).getAllByRole("listitem")).toHaveLength(3);
    expect(list).toHaveTextContent("Runs a command");
    const down = within(card).getByRole("combobox", { name: "⌃ ⌥ Wheel down runs" });
    expect(down).toHaveTextContent("Next window");
    await choose(user, down, "Next Workspace");
    expect(saved().gestures).toEqual({ "Alt+MiddleClick": { run: "open -a Terminal" }, "Control+Alt+WheelDown": "workspace-next" });
  });

  it("starts with no wheel bindings on Windows and says how to add one", () => {
    page({ platform: "windows" });
    const card = screen.getByRole("region", { name: "Wheel and buttons" });
    expect(card).toHaveTextContent("None yet");
    expect(card).toHaveTextContent("Scroll over the Workspace bar");
  });

  it("lists a default once when the user spells its keys another way", () => {
    page({ tiling: { gestures: { "Ctrl+Option+WheelDown": "workspace-next" } } });
    const list = screen.getByRole("list", { name: "Wheel and button bindings" });
    expect(within(list).getAllByRole("listitem")).toHaveLength(2);
    expect(within(list).getByRole("combobox", { name: "⌃ ⌥ Wheel down runs" })).toHaveTextContent("Next Workspace");
  });
});
