import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import { ToastProvider } from "../app/toasts";
import type { BarSettingsRequest } from "../bar/api";
import { choose } from "../test/choose";
import { mockCommands } from "../test/mockCommands";
import WorkspacesPage from "./WorkspacesPage";
import type { NamedWorkspace, WorkspaceEdit, WorkspaceSnapshot } from "./api";
import type { TilingSettings } from "./tiling";

const builtIn = { id: "B", name: "Built-in", primary: true, builtIn: true, workArea: { x: 0, y: 0, width: 1512, height: 945 } };
const dell = { id: "D", name: "DELL", primary: false, workArea: { x: 1512, y: 0, width: 1920, height: 1080 } };
const row = (name: string, display: string): NamedWorkspace =>
  ({ name, color: null, display, enter: [], leave: [], keys: [], benches: [], commands: [] });

function backend(tiling: TilingSettings = { displays: [{ id: "H", layout: "accordion" }] }) {
  let value: WorkspaceSnapshot = {
    folder: "/n", revision: "r1", upgraded: false, upgradeError: null, problem: null, notice: null, benches: [], overlay: "",
    workspaces: [row("Code", ""), row("Mail", "H")], tiling, leaderKeys: [],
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
    expect(await screen.findByText("Moved Code to DELL")).toBeVisible();
    await waitFor(() => expect(within(screen.getByRole("list", { name: "Workspaces on DELL" })).getByRole("button", { name: "Code, Workspace 1" })).toBeVisible());
    await user.click(screen.getByRole("button", { name: "Undo" }));
    await waitFor(() => expect(edits).toContainEqual({ kind: "display", name: "Code", display: "" }));
    expect(screen.queryByText("Moved Code to DELL")).toBeNull();
  });

  it("shows a display unplugged while the page is open, and what it keeps", async () => {
    const user = userEvent.setup();
    const hisense = { id: "H", name: "HISENSE", primary: false, workArea: { x: 3432, y: 0, width: 3840, height: 2160 } };
    const { plug } = backend();
    plug([builtIn, dell, hisense], []);
    page();
    expect(await screen.findByRole("list", { name: "Workspaces on HISENSE" })).toBeInTheDocument();
    plug([builtIn, dell], ["H"]);
    await act(async () => { window.dispatchEvent(new Event("focus")); });
    await user.click(await screen.findByRole("button", { name: "HISENSE, not connected" }));
    expect(within(await screen.findByRole("region", { name: "Kept until you plug it in" })).getByText("Its bar layout and readings")).toBeVisible();
    expect(screen.getByRole("button", { name: "Displays, 1 display not connected" })).toBeVisible();
    plug([builtIn, dell, hisense], []);
    await act(async () => { window.dispatchEvent(new Event("focus")); });
    expect(screen.queryByRole("button", { name: "HISENSE, not connected" })).toBeNull();
    expect(screen.getByRole("heading", { name: "HISENSE", level: 2 })).toBeVisible();
  });

  it("starts on the focused display, and keeps its size and place between Displays and a Workspace", async () => {
    const user = userEvent.setup();
    const { plug } = backend();
    plug([builtIn, dell], []);
    page();
    const map = await screen.findByRole("region", { name: "Your displays" });
    expect(screen.getByRole("heading", { name: "Built-in", level: 2 })).toBeVisible();
    const chip = screen.getByRole("button", { name: "Code, Workspace 1" });
    await user.click(chip);
    expect(screen.getByRole("heading", { name: "Code", level: 1 })).toBeVisible();
    expect(screen.getByRole("region", { name: "Your displays" })).toBe(map);
    expect(chip).toHaveAttribute("aria-pressed", "true");
    expect(chip).toHaveFocus();
    await user.click(screen.getByRole("button", { name: "Workspace bar on DELL" }));
    expect(screen.getByRole("heading", { name: "DELL", level: 2 })).toBeVisible();
    await waitFor(() => expect(screen.getByRole("region", { name: "Workspace bar" })).toHaveFocus());
  });

  it("fixes a waiting Workspace from its display, with Undo, and removes kept settings with Undo", async () => {
    const user = userEvent.setup();
    const { edits, saves } = backend();
    page();
    await user.click(await screen.findByRole("button", { name: "HISENSE, not connected" }));
    await user.click(screen.getByRole("button", { name: "Remove the layout for HISENSE" }));
    await waitFor(() => expect(saves[saves.length - 1]).toEqual({}));
    await user.click(await screen.findByRole("button", { name: "Undo" }));
    await waitFor(() => expect(saves[saves.length - 1]).toEqual({ displays: [{ id: "H", layout: "accordion" }] }));
    await user.click(screen.getByRole("button", { name: "Keep Mail on Built-in" }));
    await waitFor(() => expect(edits).toContainEqual({ kind: "display", name: "Mail", display: "built-in" }));
    await user.click(await screen.findByRole("button", { name: "Undo" }));
    await waitFor(() => expect(edits[edits.length - 1]).toEqual({ kind: "display", name: "Mail", display: "H" }));
  });

  it("puts back only what each Undo removed, whatever changed since", async () => {
    const user = userEvent.setup();
    const { saves } = backend({ displays: [{ id: "H", layout: "accordion", inner: 4 }] });
    const latest = () => saves[saves.length - 1];
    page();
    await user.click(await screen.findByRole("button", { name: "HISENSE, not connected" }));
    await user.click(screen.getByRole("button", { name: "Remove the layout for HISENSE" }));
    await waitFor(() => expect(latest()).toEqual({ displays: [{ id: "H", inner: 4 }] }));
    await user.click(screen.getByRole("button", { name: "Remove the gaps for HISENSE" }));
    await waitFor(() => expect(latest()).toEqual({}));
    await waitFor(() => expect(screen.getAllByRole("button", { name: "Undo" })).toHaveLength(2));
    await user.click(screen.getAllByRole("button", { name: "Undo" })[0]);
    await waitFor(() => expect(latest()).toEqual({ displays: [{ id: "H", layout: "accordion" }] }));
    await user.click(screen.getByRole("button", { name: "Undo" }));
    await waitFor(() => expect(latest()).toEqual({ displays: [{ id: "H", layout: "accordion", inner: 4 }] }));
  });

  it("forgets a display that isn't connected: its layout, bar settings and Workspaces", async () => {
    const user = userEvent.setup();
    const { edits, saves, bars } = backend();
    page();
    await user.click(await screen.findByRole("button", { name: "HISENSE, not connected" }));
    await user.click(screen.getByRole("button", { name: "Forget HISENSE…" }));
    const dialog = screen.getByRole("dialog", { name: "Forget HISENSE?" });
    expect(dialog).toHaveTextContent("Nimble forgets its own layout and its bar layout and readings. Mail moves to the main display.");
    await user.click(within(dialog).getByRole("button", { name: "Forget" }));
    await waitFor(() => expect(edits).toContainEqual({ kind: "display", name: "Mail", display: "" }));
    await waitFor(() => expect(saves[saves.length - 1]).toEqual({}));
    expect(bars).toContainEqual({ forget: "H" });
    expect(await screen.findByText("Forgot HISENSE")).toBeVisible();
    await waitFor(() => expect(screen.queryByRole("button", { name: "HISENSE, not connected" })).toBeNull());
    expect(screen.getByRole("heading", { name: "Built-in", level: 2 })).toBeVisible();
  });

  it("gives a display its own layout, links to what overrides it, and lists it with the defaults", async () => {
    const user = userEvent.setup();
    const { saves } = backend();
    page();
    const layout = within(await screen.findByRole("radiogroup", { name: "Layout on Built-in" }));
    expect(layout.getByRole("radio", { name: "Use the default · Tiles" })).toBeChecked();
    await user.click(layout.getByRole("radio", { name: "Accordion" }));
    await waitFor(() => expect(saves[saves.length - 1].displays).toContainEqual({ name: "Built-in", layout: "accordion" }));
    await user.click(screen.getByRole("button", { name: /^Layout and spacing/ }));
    expect(screen.queryByRole("region", { name: "Your displays" })).toBeNull();
    const own = within(screen.getByRole("region", { name: "Displays and Workspaces with their own" }));
    expect(own.getAllByRole("button").map((button) => button.textContent)).toEqual(["Built-in Accordion", "HISENSE Not connected · own layout"]);
    await user.click(own.getByRole("button", { name: /^Built-in/ }));
    await waitFor(() => expect(screen.getByRole("heading", { name: "Displays", level: 1 })).toHaveFocus());
  });

  it("reopens the setup checklist from More after it was hidden", async () => {
    const user = userEvent.setup();
    backend();
    page();
    await user.click(within(await screen.findByRole("region", { name: "Set up your Workspaces" })).getByRole("button", { name: "Hide" }));
    expect(screen.queryByRole("region", { name: "Set up your Workspaces" })).toBeNull();
    await user.click(screen.getByRole("button", { name: /^Events/ }));
    await user.click(screen.getByRole("button", { name: "More window management actions" }));
    await user.click(screen.getByRole("menuitem", { name: "Show setup guide" }));
    await waitFor(() => expect(screen.getByRole("heading", { name: "Set up your Workspaces" })).toHaveFocus());
  });

  it("overrides a Workspace's layout on one display and shows where it comes from", async () => {
    const user = userEvent.setup();
    const { edits } = backend();
    page();
    await user.click(await screen.findByRole("button", { name: "Code, Workspace 1" }));
    await choose(user, screen.getByRole("combobox", { name: "Layout for Code on Built-in" }), "Accordion");
    await waitFor(() => expect(edits).toContainEqual({ kind: "zones", update: { layouts: [], levels: [{ workspace: "Code", display: "B", settings: { layout: "accordion" } }] } }));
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
