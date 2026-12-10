import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent, { type UserEvent } from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ToastProvider } from "../app/toasts";
import type { BarSettingsRequest } from "../bar/api";
import { mockCommands } from "../test/mockCommands";
import WorkspacesPage from "./WorkspacesPage";
import type { NamedWorkspace, WorkspaceEdit, WorkspaceSnapshot } from "./api";
import type { TilingSettings } from "./tiling";

const builtIn = { id: "B", name: "Built-in", primary: true, builtIn: true, workArea: { x: 0, y: 0, width: 1512, height: 945 } };
const dell = { id: "D", name: "DELL", primary: false, workArea: { x: 1512, y: 0, width: 1920, height: 1080 } };
const row = (name: string, display: string): NamedWorkspace =>
  ({ name, color: null, display, enter: [], leave: [], keys: [], benches: [], commands: [] });

function backend() {
  let value: WorkspaceSnapshot = {
    folder: "/n", revision: "r1", upgraded: false, upgradeError: null, problem: null, notice: null, benches: [], overlay: "",
    workspaces: [row("Code", ""), row("Mail", "H")], tiling: { displays: [{ id: "H", layout: "accordion" }] }, leaderKeys: [],
    status: { ownership: "manager", enabled: true, permission: true, displays: [builtIn, dell] },
  };
  let revision = 1;
  const edits: WorkspaceEdit[] = [];
  const saves: TilingSettings[] = [];
  const bars: BarSettingsRequest[] = [];
  let kept = ["H"];
  mockCommands({
    live_workspace_request: ({ request }) => {
      if (request.kind === "load") return value;
      if (request.kind === "status") return value.status;
      if (request.kind === "edit") {
        const { edit } = request;
        edits.push(edit);
        if (edit.kind === "display") {
          value = { ...value, workspaces: value.workspaces.map((entry) => entry.name === edit.name ? { ...entry, display: edit.display } : entry) };
        }
        value = { ...value, revision: `r${++revision}` };
        return value;
      }
      return value;
    },
    runtime_request: ({ request }) => {
      if (request.kind !== "saveNamespace") throw new Error(`Unexpected ${request.kind}`);
      saves.push(request.value as TilingSettings);
      value = { ...value, tiling: request.value as TilingSettings, revision: `r${++revision}` };
      return { revision: value.revision };
    },
    bar_settings: (request) => {
      bars.push(request);
      if (request.forget) kept = kept.filter((id) => id !== request.forget);
      return { enabled: true, menuBarAutoHide: false, displays: [], kept };
    },
  });
  return {
    edits, saves, bars,
    plug: (displays: WorkspaceSnapshot["status"]["displays"], keptNow: string[]) => {
      value = { ...value, status: { ...value.status, displays } };
      kept = keptNow;
    },
  };
}

function page() {
  return render(<ToastProvider><WorkspacesPage /></ToastProvider>);
}

async function openDisconnected(user: UserEvent) {
  const trigger = await screen.findByRole("button", { name: "More desktop map actions" });
  expect(trigger.closest("header")).toHaveTextContent("Your desktop");
  expect(screen.queryByRole("menuitem", { name: "Disconnected displays 1" })).toBeNull();
  await user.click(trigger);
  await user.click(screen.getByRole("menuitem", { name: "Disconnected displays 1" }));
  return trigger;
}

describe("the Workspaces map", () => {
  beforeEach(() => {
    localStorage.clear();
    localStorage.setItem("nimble.workspaces.knownDisplays", JSON.stringify([{ id: "H", name: "HISENSE" }]));
  });

  it("moves a Workspace by dragging its chip to another display, with Undo", async () => {
    const user = userEvent.setup();
    const { edits } = backend();
    page();
    const chip = await screen.findByRole("button", { name: "Code, Workspace 1" });
    const target = screen.getByRole("list", { name: "Workspaces on DELL" });
    fireEvent.dragStart(chip.closest("li")!, { dataTransfer: { setData: () => {}, effectAllowed: "" } });
    fireEvent.dragOver(target);
    fireEvent.drop(target);
    await waitFor(() => expect(edits).toContainEqual({ kind: "display", name: "Code", display: "DELL" }));
    expect(await screen.findByText(/Moved Code to DELL\./)).toBeVisible();
    await waitFor(() => expect(within(screen.getByRole("list", { name: "Workspaces on DELL" })).getByRole("button", { name: "Code, Workspace 1" })).toBeVisible());
    await user.click(screen.getByRole("button", { name: "Undo" }));
    await waitFor(() => expect(edits).toContainEqual({ kind: "display", name: "Code", display: "" }));
    expect(screen.queryByText(/Moved Code to DELL\./)).toBeNull();
  });

  it("lists the bar settings of a display unplugged while the page is open", async () => {
    const user = userEvent.setup();
    const hisense = { id: "H", name: "HISENSE", primary: false, workArea: { x: 3432, y: 0, width: 3840, height: 2160 } };
    const { plug } = backend();
    plug([builtIn, dell, hisense], []);
    page();
    expect(await screen.findByRole("list", { name: "Workspaces on HISENSE" })).toBeInTheDocument();
    plug([builtIn, dell], ["H"]);
    await act(async () => { window.dispatchEvent(new Event("focus")); });
    expect(screen.queryByRole("button", { name: /HISENSE/ })).toBeNull();
    const map = screen.getByRole("region", { name: "Your desktop" });
    const header = within(map).getByRole("heading", { name: "Your desktop" }).closest("header")!;
    expect(within(header).getAllByRole("button")).toEqual([
      screen.getByRole("button", { name: "Workspace keys" }),
      screen.getByRole("button", { name: "More desktop map actions" }),
    ]);
    await openDisconnected(user);
    const away = screen.getByRole("list", { name: "Disconnected displays" });
    await user.click(await within(away).findByRole("button", { name: /HISENSE/ }));
    expect(await screen.findByText("Its bar layout and readings")).toBeVisible();
    await user.click(screen.getByRole("button", { name: "All disconnected displays" }));
    expect(screen.getByRole("list", { name: "Disconnected displays" })).toBeVisible();
    plug([builtIn, dell, hisense], []);
    await act(async () => { window.dispatchEvent(new Event("focus")); });
    expect(screen.queryByRole("button", { name: "More desktop map actions" })).toBeNull();
    expect(screen.getByText("No disconnected displays with saved settings.")).toBeVisible();
    expect(screen.getByRole("list", { name: "Workspaces on HISENSE" })).toBeInTheDocument();
  });

  it("opens the disconnected list as an inspector sheet in a narrow window", async () => {
    const user = userEvent.setup();
    const width = vi.spyOn(window, "innerWidth", "get").mockReturnValue(600);
    try {
      backend();
      page();
      const trigger = await openDisconnected(user);
      const list = screen.getByRole("list", { name: "Disconnected displays" });
      expect(screen.getByRole("button", { name: "Back to the map" })).toHaveFocus();
      await user.click(within(list).getByRole("button", { name: /HISENSE/ }));
      expect(screen.getByRole("heading", { name: "HISENSE" })).toBeVisible();
      await user.click(screen.getByRole("button", { name: "All disconnected displays" }));
      expect(screen.getByRole("list", { name: "Disconnected displays" })).toBeVisible();
      await user.click(screen.getByRole("button", { name: "Back to the map" }));
      expect(screen.queryByRole("list", { name: "Disconnected displays" })).toBeNull();
      expect(trigger).toBeVisible();
    } finally {
      width.mockRestore();
    }
  });

  it("draws each display's name and size and its Workspaces under the screen, and the bar's numbers and readings", async () => {
    backend();
    page();
    const shelf = await screen.findByRole("list", { name: "Workspaces on Built-in" });
    expect(shelf.previousElementSibling).toHaveTextContent("Built-in");
    expect(shelf.previousElementSibling).toHaveTextContent("1512 × 945");
    expect(shelf.previousElementSibling?.previousElementSibling).toHaveClass("map-base");
    expect(shelf.previousElementSibling?.previousElementSibling?.previousElementSibling).toHaveClass("map-frame");
    expect(screen.getByRole("button", { name: "Workspace numbers on Built-in" })).toHaveTextContent("1");
    expect(screen.getByRole("button", { name: "Battery on Built-in" })).toHaveTextContent("100%");
    expect(screen.getByRole("button", { name: "Clock on Built-in" })).toHaveTextContent(/^\d\d:\d\d$/);
  });

  it("forgets a display that isn't connected: its layout, bar settings and Workspaces", async () => {
    const user = userEvent.setup();
    const { edits, saves, bars } = backend();
    page();
    expect(screen.queryByRole("button", { name: /HISENSE/ })).toBeNull();
    await openDisconnected(user);
    const away = screen.getByRole("list", { name: "Disconnected displays" });
    await user.click(await within(away).findByRole("button", { name: /HISENSE/ }));
    expect(screen.getByText("Its bar layout and readings")).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Forget…" }));
    await user.click(within(screen.getByRole("dialog", { name: "Forget HISENSE?" })).getByRole("button", { name: "Forget" }));
    await waitFor(() => expect(edits).toContainEqual({ kind: "display", name: "Mail", display: "" }));
    await waitFor(() => expect(saves[saves.length - 1]).toEqual({}));
    expect(bars).toContainEqual({ forget: "H" });
    expect(await screen.findByText("Forgot HISENSE")).toBeVisible();
    expect(screen.queryByRole("button", { name: "More desktop map actions" })).toBeNull();
    expect(screen.getByText("No disconnected displays with saved settings.")).toBeVisible();
  });

  it("routes the Workspace-wide Zones option to the Workspace scope even with a display override", async () => {
    const user = userEvent.setup();
    const edits: WorkspaceEdit[] = [];
    const snapshot: WorkspaceSnapshot = {
      folder: "/n", revision: "r1", upgraded: false, upgradeError: null, problem: null, notice: null, benches: [], overlay: "",
      workspaces: [{ ...row("Docs", ""), displayLayouts: { [builtIn.id]: { zoneLayout: "thirds" } } }],
      tiling: { layout: "tiles" }, leaderKeys: [],
      status: { ownership: "manager", enabled: true, permission: true, displays: [builtIn, dell] },
    };
    mockCommands({
      live_workspace_request: ({ request }) => {
        if (request.kind === "edit") {
          edits.push(request.edit);
          return { ...snapshot, revision: "r2" };
        }
        return request.kind === "status" ? snapshot.status : snapshot;
      },
      bar_settings: () => ({ enabled: true, menuBarAutoHide: false, displays: [], kept: [] }),
    });
    page();
    await user.click(await screen.findByRole("button", { name: "Docs, Workspace 1" }));
    await user.click(screen.getByRole("radio", { name: /Zones/ }));
    const dialog = within(screen.getByRole("dialog"));
    expect(dialog.getByRole("button", { name: "Workspace, Docs" })).toBeVisible();
    expect(dialog.getByRole("button", { name: "Display, every display" })).toBeVisible();
    await user.click(dialog.getByRole("switch", { name: "Use zones" }));
    await user.click(dialog.getByRole("button", { name: "Apply" }));
    await waitFor(() => expect(edits).toContainEqual({
      kind: "zones",
      update: { layouts: [], levels: [{ workspace: "Docs", display: null, settings: { layout: "zones" } }] },
    }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  });
});
