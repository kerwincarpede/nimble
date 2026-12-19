import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent, { type UserEvent } from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { HostContext } from "../app/platform";
import type { Platform } from "../runtime/types";
import { mockCommands } from "../test/mockCommands";
import WorkspacesPage from "./WorkspacesPage";
import type { ManagementStatus, WorkspaceSnapshot } from "./api";
import type { TilingSettings } from "./tiling";

const display = { id: "D-1", name: "Built-in", primary: true, builtIn: true, workArea: { x: 0, y: 0, width: 1512, height: 945 } };

function backend({ tiling = null, status = {}, problem = null }: { tiling?: TilingSettings | null; status?: Partial<ManagementStatus>; problem?: string | null } = {}) {
  let value: WorkspaceSnapshot = {
    folder: "/test/nimble", revision: "r1", upgraded: false, upgradeError: null, problem, notice: null, benches: [],
    workspaces: [], overlay: "", tiling, leaderKeys: [],
    status: { ownership: "manager", enabled: true, permission: true, workspaceMode: "focus", displays: [display], capabilities: { management: true, pointer: true }, ...status },
  };
  let revision = 1;
  const saves: TilingSettings[] = [];
  mockCommands({
    live_workspace_request: ({ request }) => {
      if (request.kind === "load") return value;
      if (request.kind === "status") return value.status;
      throw new Error(`Unexpected ${request.kind}`);
    },
    runtime_request: ({ request }) => {
      if (request.kind === "permissions") return { accessibility: "allowed", inputMonitoring: "allowed" };
      if (request.kind !== "saveNamespace") throw new Error(`Unexpected ${request.kind}`);
      saves.push(request.value as TilingSettings);
      value = { ...value, tiling: request.value as TilingSettings, revision: `r${++revision}` };
      return { revision: value.revision };
    },
  });
  return { saves };
}

function page(platform: Platform = "macos", wayland = false, compositor?: "sway" | "kde" | "hyprland") {
  const host = { platform, wayland, compositor: compositor && { code: compositor, name: compositor, ready: true, reason: null } };
  return render(<HostContext.Provider value={host}><WorkspacesPage /></HostContext.Provider>);
}

const menu = async () => within(await screen.findByRole("navigation", { name: "Workspaces page" }));

async function openMouse(user: UserEvent) {
  const entry = (await menu()).getByRole("button", { name: /^Mouse and trackpad/ });
  await user.click(entry);
  return entry;
}

describe("Mouse and trackpad", () => {
  beforeEach(() => localStorage.clear());

  it("starts with the pointer staying put, and saves each choice so it is there after reopening", async () => {
    const user = userEvent.setup();
    const { saves } = backend();
    const { unmount } = page();
    const entry = await openMouse(user);
    expect(entry).toHaveTextContent("Pointer stays put");
    expect(screen.getByRole("heading", { name: "Mouse and trackpad" })).toBeVisible();
    const pointer = within(screen.getByRole("region", { name: "Pointer" }));
    const choices = pointer.getByRole("radiogroup", { name: "Move the pointer with focus" });
    expect(within(choices).getByRole("radio", { name: "Never" })).toBeChecked();
    expect(pointer.getByText("The pointer stays where you leave it.")).toBeVisible();

    await user.click(within(choices).getByRole("radio", { name: "Always" }));
    await waitFor(() => expect(saves).toEqual([{ pointer: { followsFocus: "window" } }]));
    expect(await pointer.findByText(/such as a key, a command or a closing window/)).toBeVisible();

    await user.click(within(choices).getByRole("radio", { name: "To another display" }));
    await waitFor(() => expect(saves).toHaveLength(2));
    expect(saves[1]).toEqual({ pointer: { followsFocus: "display" } });

    unmount();
    page();
    const reopened = await openMouse(user);
    expect(reopened).toHaveTextContent("Pointer follows focus to another display");
    expect(screen.getByRole("radio", { name: "To another display" })).toBeChecked();
  });

  it("keeps the other pointer settings when it saves a choice", async () => {
    const user = userEvent.setup();
    const { saves } = backend({ tiling: { layout: "accordion", pointer: { followsFocus: "window", gestures: true } } });
    page();
    await openMouse(user);
    await user.click(screen.getByRole("radio", { name: "Never" }));
    await waitFor(() => expect(saves).toEqual([{ layout: "accordion", pointer: { followsFocus: "off", gestures: true } }]));
  });

  it("explains why the pointer can't move, as on KDE Plasma, and offers no choice", async () => {
    const user = userEvent.setup();
    const reason = "KDE Plasma doesn't let apps move the pointer.";
    const { saves } = backend({ status: { capabilities: { management: true, pointer: false }, pointerUnavailable: reason } });
    page("linux", true);
    const entry = await openMouse(user);
    expect(entry).toHaveTextContent("Not available here");
    const pointer = within(screen.getByRole("region", { name: "Pointer" }));
    expect(pointer.getByRole("note")).toHaveTextContent(reason);
    for (const name of ["Never", "To another display", "Always"]) {
      const choice = pointer.getByRole("radio", { name });
      expect(choice).toBeDisabled();
      expect(choice).toHaveAccessibleDescription(reason);
    }
    await user.click(pointer.getByRole("radio", { name: "Always" }));
    expect(saves).toEqual([]);
  });

  it("holds the choice while the configuration has a problem", async () => {
    const user = userEvent.setup();
    backend({ problem: "tiling.toml line 3 is not valid." });
    page();
    await openMouse(user);
    expect(screen.getByRole("radio", { name: "Always" })).toHaveAccessibleDescription("Fix the configuration first.");
  });

  it("turns on focus following the pointer, then saves the wait before focusing", async () => {
    const user = userEvent.setup();
    const { saves } = backend({ tiling: { pointer: { followsFocus: "window" } } });
    page("windows");
    await openMouse(user);
    const pointer = within(screen.getByRole("region", { name: "Pointer" }));
    const follows = pointer.getByRole("switch", { name: "Focus follows the pointer" });
    expect(follows).not.toBeChecked();
    expect(pointer.queryByRole("spinbutton", { name: "Wait before focusing" })).not.toBeInTheDocument();

    await user.click(follows);
    await waitFor(() => expect(saves).toEqual([{ pointer: { followsFocus: "window", focusFollows: true } }]));
    const wait = await pointer.findByRole("spinbutton", { name: "Wait before focusing" });
    expect(wait).toHaveValue(150);

    await user.clear(wait);
    await user.type(wait, "300");
    await user.tab();
    await waitFor(() => expect(saves).toHaveLength(2));
    expect(saves[1]).toEqual({ pointer: { followsFocus: "window", focusFollows: true, delay: 300 } });
  });

  it("on Wayland shows the desktop's own focus setting with a line to copy", async () => {
    const user = userEvent.setup();
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
    backend();
    page("linux", true, "sway");
    await openMouse(user);
    const pointer = within(screen.getByRole("region", { name: "Pointer" }));
    expect(pointer.queryByRole("switch", { name: "Focus follows the pointer" })).not.toBeInTheDocument();
    expect(pointer.getByText(/Your desktop decides which window the pointer focuses/)).toBeVisible();
    expect(pointer.getByText("focus_follows_mouse yes")).toBeVisible();
    await user.click(pointer.getByRole("button", { name: "Copy the desktop’s focus setting" }));
    expect(writeText).toHaveBeenCalledWith("focus_follows_mouse yes");
  });

  it("on GNOME shows the focus mode to set", async () => {
    const user = userEvent.setup();
    backend();
    page("linux", true);
    await openMouse(user);
    expect(screen.getByText("gsettings set org.gnome.desktop.wm.preferences focus-mode 'sloppy'")).toBeVisible();
  });
});
