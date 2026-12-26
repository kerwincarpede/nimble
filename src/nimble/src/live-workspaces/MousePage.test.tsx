import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent, { type UserEvent } from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { HostContext } from "../app/platform";
import type { Platform } from "../runtime/types";
import { choose } from "../test/choose";
import { mockCommands } from "../test/mockCommands";
import type { ManagementStatus, WorkspaceSnapshot } from "./api";
import MousePage from "./MousePage";
import WorkspacesPage from "./WorkspacesPage";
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

it("lists the Workspaces overview once among what a swipe can do", async () => {
  const user = userEvent.setup();
  page({ tiling: { pointer: { swipes: true } } });
  await user.click(screen.getAllByRole("combobox").find((box) => /overview/i.test(box.textContent ?? ""))!);
  expect(screen.getAllByRole("option").map((option) => option.textContent).filter((name) => /overview/i.test(name ?? ""))).toEqual(["Workspaces overview"]);
});

function workspaces(platform: Platform = "macos", wayland = false, compositor?: "sway" | "kde" | "hyprland") {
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
  it("starts with ⌃ ⌥ on a Mac and saves the key the user picks", async () => {
    const user = userEvent.setup();
    const { saved } = page({ tiling: { zoneDragModifier: "command" } });
    const card = screen.getByRole("region", { name: "Move and resize" });
    expect(card).toHaveTextContent("Right-drag, or add ⇧, to resize from the nearest corner.");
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
    expect(screen.getByText("Off: drag windows by their title bar.")).toBeInTheDocument();
    expect(screen.queryByText(/A tiled window swaps/)).not.toBeInTheDocument();
    await choose(user, key, "Alt Shift");
    expect(saved().pointer).toEqual({ moveDragModifier: "option", desktopMoveDragModifier: "alt-shift" });
  });

  it("names a key the X11 desktop refused", () => {
    page({ platform: "linux", tiling: { pointer: { desktopMoveDragModifier: "super" } }, status: { moveDragRefused: true } });
    expect(screen.getByRole("status")).toHaveTextContent("Another app holds Super-drag on this desktop");
  });

  it("explains that Wayland moves windows its own way", () => {
    page({ platform: "linux", wayland: true, tiling: { pointer: { desktopMoveDragModifier: "alt" }, gestures: { "Alt+WheelDown": "workspace-next" } } });
    const key = screen.getByRole("combobox", { name: "Move key" });
    expect(key).toBeDisabled();
    expect(key).toHaveTextContent("Off");
    const move = screen.getByRole("region", { name: "Move and resize" });
    expect(within(move).getByText(/Not available on Wayland yet/)).toBeInTheDocument();
    expect(move).not.toHaveTextContent("A tiled window swaps");
    expect(screen.queryByRole("list", { name: "Wheel and button bindings" })).not.toBeInTheDocument();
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

  it("starts swipes off and turns them on", async () => {
    const user = userEvent.setup();
    const { saved } = page({ tiling: { pointer: { moveDragModifier: "option" } } });
    const card = screen.getByRole("region", { name: "Swipes" });
    const swipes = within(card).getByRole("switch", { name: "Swipe with three and four fingers" });
    expect(swipes).toHaveAttribute("aria-checked", "false");
    expect(within(card).queryByRole("list")).not.toBeInTheDocument();
    await user.click(swipes);
    expect(saved().pointer).toEqual({ moveDragModifier: "option", swipes: true });
  });

  it("lists the swipes with their commands and saves the one picked", async () => {
    const user = userEvent.setup();
    const { saved } = page({ tiling: { pointer: { swipes: true } } });
    const list = within(screen.getByRole("region", { name: "Swipes" })).getByRole("list", { name: "Swipe bindings" });
    expect(within(list).getAllByRole("listitem")).toHaveLength(6);
    expect(within(list).getByRole("combobox", { name: "3 fingers left runs" })).toHaveTextContent("Next window");
    const up = within(list).getByRole("combobox", { name: "4 fingers up runs" });
    expect(up).toHaveTextContent("Workspaces overview");
    await choose(user, up, "Off");
    expect(saved().gestures).toEqual({ Swipe4Up: "off" });
  });

  it("keeps each swipe and wheel binding in its place when its command changes", async () => {
    const user = userEvent.setup();
    backend({ tiling: { pointer: { swipes: true } } });
    workspaces();
    await openMouse(user);
    const names = (list: string) => within(screen.getByRole("list", { name: list })).getAllByRole("combobox").map((box) => box.getAttribute("aria-label"));
    const swipes = names("Swipe bindings");
    const wheel = names("Wheel and button bindings");
    await choose(user, screen.getByRole("combobox", { name: "4 fingers up runs" }), "Off");
    await choose(user, screen.getByRole("combobox", { name: "4 fingers down runs" }), "Off");
    await choose(user, screen.getByRole("combobox", { name: "⌃ ⌥ Wheel down runs" }), "Next Workspace");
    await waitFor(() => expect(screen.getByRole("combobox", { name: "⌃ ⌥ Wheel down runs" })).toHaveTextContent("Next Workspace"));
    expect(screen.getByRole("combobox", { name: "4 fingers up runs" })).toHaveTextContent("Off");
    expect(names("Swipe bindings")).toEqual(swipes);
    expect(names("Wheel and button bindings")).toEqual(wheel);
  });

  it("leaves a swipe to Mission Control while macOS uses it", () => {
    page({ tiling: { pointer: { swipes: true }, gestures: { Swipe4Up: "off" } }, status: { swipesKept: ["Swipe4Up", "Swipe4Down"] } });
    const card = screen.getByRole("region", { name: "Swipes" });
    const list = within(card).getByRole("list", { name: "Swipe bindings" });
    expect(within(list).getAllByText("Mission Control")).toHaveLength(2);
    expect(within(list).queryByRole("combobox", { name: "4 fingers up runs" })).not.toBeInTheDocument();
    expect(within(list).getByRole("combobox", { name: "4 fingers left runs" })).toHaveTextContent("Next Workspace");
    expect(card).toHaveTextContent("To choose what those swipes run here, turn off Mission Control and App Exposé in System Settings > Trackpad > More Gestures.");
    expect(within(card).queryByRole("status")).not.toBeInTheDocument();
  });

  it("leaves the overview off four fingers on Windows", () => {
    page({ platform: "windows", tiling: { pointer: { swipes: true } } });
    const list = screen.getByRole("list", { name: "Swipe bindings" });
    expect(within(list).getAllByRole("listitem")).toHaveLength(4);
    expect(list).not.toHaveTextContent("4 fingers up");
  });

  it("names the Mac gestures that also fire with a swipe", () => {
    page({ tiling: { pointer: { swipes: true } }, status: { swipeClashes: ["three-finger drag", "four-finger Mission Control and App Exposé"] } });
    expect(within(screen.getByRole("region", { name: "Swipes" })).getByRole("status"))
      .toHaveTextContent("macOS also runs three-finger drag and four-finger Mission Control and App Exposé with the same fingers. Turn them off in System Settings");
  });

  it("says when the system can't read swipes", () => {
    page({ platform: "linux", tiling: { pointer: { swipes: true } }, status: { swipesUnavailable: "This X server can't report swipes." } });
    const card = screen.getByRole("region", { name: "Swipes" });
    expect(card).toHaveTextContent("This X server can't report swipes.");
    const swipes = within(card).getByRole("switch", { name: "Swipe with three and four fingers" });
    expect(swipes).toBeDisabled();
    expect(swipes).toHaveAttribute("aria-checked", "false");
    expect(within(card).queryByRole("list", { name: "Swipe bindings" })).not.toBeInTheDocument();
    page({ platform: "linux", wayland: true });
    expect(screen.getAllByRole("switch", { name: "Swipe with three and four fingers" })[1]).toBeDisabled();
  });

  it("names no clashes on a system that can't read swipes", () => {
    page({ platform: "windows", tiling: { pointer: { swipes: true } },
      status: { swipesUnavailable: "Nimble can't read swipes on Windows yet.", swipeClashes: ["Windows' three-finger swipes"] } });
    const card = screen.getByRole("region", { name: "Swipes" });
    expect(card).toHaveTextContent("Nimble can't read swipes on Windows yet.");
    expect(within(card).queryByRole("status")).not.toBeInTheDocument();
  });
});

describe("Mouse and trackpad Pointer card", () => {
  beforeEach(() => localStorage.clear());

  it("starts with the pointer staying put, and saves each choice so it is there after reopening", async () => {
    const user = userEvent.setup();
    const { saves } = backend();
    const { unmount } = workspaces();
    const entry = await openMouse(user);
    expect(entry).toHaveTextContent("Move key: ⌃ ⌥");
    expect(entry).not.toHaveTextContent("Pointer follows");
    expect(screen.getByRole("heading", { name: "Mouse and trackpad" })).toBeVisible();
    const pointer = within(screen.getByRole("region", { name: "Pointer" }));
    const follows = pointer.getByRole("combobox", { name: "Move the pointer with focus" });
    expect(follows).toHaveTextContent("Never");
    expect(pointer.getByText("The pointer stays where you leave it.")).toBeVisible();

    await choose(user, follows, "Always");
    await waitFor(() => expect(saves).toEqual([{ pointer: { followsFocus: "window" } }]));
    expect(await pointer.findByText(/such as a key, a command or a closing window/)).toBeVisible();

    await choose(user, pointer.getByRole("combobox", { name: "Move the pointer with focus" }), "To another display");
    await waitFor(() => expect(saves).toHaveLength(2));
    expect(saves[1]).toEqual({ pointer: { followsFocus: "display" } });

    unmount();
    workspaces();
    const reopened = await openMouse(user);
    expect(reopened).toHaveTextContent("⌃ ⌥ · Pointer follows");
    expect(screen.getByRole("combobox", { name: "Move the pointer with focus" })).toHaveTextContent("To another display");
  });

  it("keeps the other pointer settings when it saves a choice", async () => {
    const user = userEvent.setup();
    const { saves } = backend({ tiling: { layout: "accordion", pointer: { followsFocus: "window", moveDragModifier: "option", swipes: true, focusFollows: true, delay: 300 } } });
    workspaces();
    await openMouse(user);
    await choose(user, screen.getByRole("combobox", { name: "Move the pointer with focus" }), "Never");
    await waitFor(() => expect(saves).toEqual([{ layout: "accordion", pointer: { followsFocus: "off", moveDragModifier: "option", swipes: true, focusFollows: true, delay: 300 } }]));
  });

  it("explains why the pointer can't move, as on KDE Plasma, and offers no choice", async () => {
    const user = userEvent.setup();
    const reason = "KDE Plasma doesn't let apps move the pointer.";
    const { saves } = backend({ tiling: { pointer: { followsFocus: "window" } }, status: { capabilities: { management: true, pointer: false }, pointerUnavailable: reason } });
    workspaces("linux", true);
    const entry = await openMouse(user);
    expect(entry).toHaveTextContent("Move key: Off");
    const card = screen.getByRole("region", { name: "Pointer" });
    expect(card).toHaveTextContent(reason);
    expect(card).not.toHaveTextContent("A click, the Workspace bar");
    const follows = within(card).getByRole("combobox", { name: "Move the pointer with focus" });
    expect(follows).toHaveTextContent("Never");
    expect(follows).toBeDisabled();
    expect(follows).toHaveAccessibleDescription(reason);
    await user.click(follows);
    expect(saves).toEqual([]);
  });

  it("doesn't claim a move key the page shows as unavailable on Wayland", async () => {
    const user = userEvent.setup();
    backend({ tiling: { pointer: { desktopMoveDragModifier: "alt" } }, status: { capabilities: { management: true, pointer: false }, pointerUnavailable: "KDE Plasma doesn't let apps move the pointer.", moveDragRefused: true } });
    workspaces("linux", true);
    const entry = await openMouse(user);
    expect(entry).toHaveTextContent("Move key: Off");
    expect(entry).not.toHaveTextContent("Alt");
    expect(entry).not.toHaveTextContent("held by the desktop");
    expect(screen.getByRole("combobox", { name: "Move key" })).toHaveTextContent("Off");
  });

  it("doesn't say the pointer follows when the desktop can't move it", async () => {
    const user = userEvent.setup();
    backend({ tiling: { pointer: { followsFocus: "display", desktopMoveDragModifier: "super" } }, status: { capabilities: { management: true, pointer: false } } });
    workspaces("windows");
    const entry = await openMouse(user);
    expect(entry).toHaveTextContent("Move key: Super");
    expect(entry).not.toHaveTextContent("Pointer follows");
  });

  it("says the pointer follows on a Wayland desktop that can move it, without a move key", async () => {
    const user = userEvent.setup();
    backend({ tiling: { pointer: { followsFocus: "window", desktopMoveDragModifier: "alt" } } });
    workspaces("linux", true);
    const entry = await openMouse(user);
    expect(entry).toHaveTextContent("Pointer follows focus");
    expect(entry).not.toHaveTextContent("Alt");
  });

  it("holds the choice while the configuration has a problem", async () => {
    const user = userEvent.setup();
    backend({ problem: "tiling.toml line 3 is not valid." });
    workspaces();
    await openMouse(user);
    const follows = screen.getByRole("combobox", { name: "Move the pointer with focus" });
    expect(follows).toBeDisabled();
    expect(follows).toHaveAccessibleDescription("Fix the configuration first.");
  });

  it("turns on focus following the pointer, then saves the wait before focusing", async () => {
    const user = userEvent.setup();
    const { saves } = backend({ tiling: { pointer: { followsFocus: "window" } } });
    workspaces("windows");
    await openMouse(user);
    const pointer = within(screen.getByRole("region", { name: "Pointer" }));
    const follows = pointer.getByRole("switch", { name: "Focus follows the pointer" });
    expect(follows).not.toBeChecked();
    expect(pointer.queryByRole("spinbutton", { name: "Wait before focusing" })).not.toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Pointer" })).not.toHaveTextContent("Focus stays put");

    await user.click(follows);
    await waitFor(() => expect(saves).toEqual([{ pointer: { followsFocus: "window", focusFollows: true } }]));
    const wait = await pointer.findByRole("spinbutton", { name: "Wait before focusing" });
    expect(wait).toHaveValue(150);
    expect(pointer.getByText(/Focus stays put while you type or hold a button/)).toBeVisible();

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
    workspaces("linux", true, "sway");
    await openMouse(user);
    const pointer = within(screen.getByRole("region", { name: "Pointer" }));
    expect(pointer.queryByRole("switch", { name: "Focus follows the pointer" })).not.toBeInTheDocument();
    expect(pointer.getByText(/Your desktop decides which window the pointer focuses/)).toBeVisible();
    expect(screen.getByRole("region", { name: "Pointer" })).not.toHaveTextContent("Focus stays put");
    expect(pointer.getByText("focus_follows_mouse yes")).toBeVisible();
    await user.click(pointer.getByRole("button", { name: "Copy the desktop’s focus setting" }));
    expect(writeText).toHaveBeenCalledWith("focus_follows_mouse yes");
  });

  it("on GNOME shows the focus mode to set", async () => {
    const user = userEvent.setup();
    backend();
    workspaces("linux", true);
    await openMouse(user);
    expect(screen.getByText("gsettings set org.gnome.desktop.wm.preferences focus-mode 'sloppy'")).toBeVisible();
  });
});
