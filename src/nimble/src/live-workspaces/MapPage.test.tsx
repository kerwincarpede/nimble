import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import { HostContext } from "../app/platform";
import { ToastProvider } from "../app/toasts";
import type { BarSettingsRequest } from "../bar/api";
import { choose } from "../test/choose";
import { applyBarRequest, barStatus, HISENSE, MACBOOK, mapDisplays, mockBarSettings, ownerSetup } from "../test/mockBarSettings";
import { mockCommands } from "../test/mockCommands";
import { replaceText } from "../test/replaceText";
import WorkspacesPage from "./WorkspacesPage";
import type { NamedWorkspace, WorkspaceEdit, WorkspaceSnapshot } from "./api";
import type { TilingSettings } from "./tiling";

const builtIn = { id: "B", name: "Built-in", primary: true, builtIn: true, workArea: { x: 0, y: 0, width: 1512, height: 945 } };
const dell = { id: "D", name: "DELL", primary: false, workArea: { x: 1512, y: 0, width: 1920, height: 1080 } };
const twoBars = barStatus({
  ...ownerSetup(),
  menuBarAutoHide: false,
  menuBarHiddenByNimble: false,
  displays: [{ ...MACBOOK, id: "B", name: "Built-in", size: [1512, 945] }, { ...HISENSE, id: "D", name: "DELL", size: [1920, 1080], origin: [1512, 0] }],
});
const row = (name: string, display: string): NamedWorkspace =>
  ({ name, color: null, displays: display ? [display] : [], enter: [], leave: [], keys: [], benches: [], commands: [] });

function backend(tiling: TilingSettings = { displays: [{ id: "H", layout: "accordion" }] }, saveError: string | null = null) {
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
        if (edit.kind === "displays") {
          value = { ...value, workspaces: value.workspaces.map((entry) => entry.name === edit.name ? { ...entry, displays: edit.displays } : entry) };
        }
        value = { ...value, revision: `r${++revision}` };
        return value;
      }
      return value;
    },
    runtime_request: ({ request }) => {
      if (request.kind !== "saveNamespace") throw new Error(`Unexpected ${request.kind}`);
      if (saveError) throw new Error(saveError);
      saves.push(request.value as TilingSettings);
      value = { ...value, tiling: request.value as TilingSettings, revision: `r${++revision}` };
      return { revision: value.revision };
    },
    bar_settings: (request) => {
      bars.push(request);
      if (request.forget) kept = kept.filter((id) => id !== request.forget);
      return { ...twoBars, kept };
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
    await waitFor(() => expect(edits).toContainEqual({ kind: "displays", name: "Code", displays: ["DELL"] }));
    expect(await screen.findByText("Moved Code to DELL")).toBeVisible();
    await waitFor(() => expect(within(screen.getByRole("list", { name: "Workspaces on DELL" })).getByRole("button", { name: "Code, Workspace 1" })).toBeVisible());
    await user.click(screen.getByRole("button", { name: "Undo" }));
    await waitFor(() => expect(edits).toContainEqual({ kind: "displays", name: "Code", displays: [] }));
    expect(screen.queryByText("Moved Code to DELL")).toBeNull();
  });

  it("keeps an unplugged display first when a Workspace moves at another desk, and goes back to it", async () => {
    const hisense = { id: "H", name: "HISENSE", primary: false, workArea: { x: 1512, y: 0, width: 3840, height: 2160 } };
    const { edits, plug } = backend();
    page();
    const chip = await screen.findByRole("button", { name: "Mail, Workspace 2" });
    const target = screen.getByRole("list", { name: "Workspaces on DELL" });
    fireEvent.dragStart(chip.closest("li")!, { dataTransfer: { setData: () => {}, effectAllowed: "" } });
    fireEvent.dragOver(target);
    fireEvent.drop(target);
    await waitFor(() => expect(edits).toContainEqual({ kind: "displays", name: "Mail", displays: ["H", "DELL"] }));
    plug([builtIn, hisense], []);
    await act(async () => { window.dispatchEvent(new Event("focus")); });
    expect(await within(await screen.findByRole("list", { name: "Workspaces on HISENSE" })).findByRole("button", { name: "Mail, Workspace 2" })).toBeVisible();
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
    await user.click(await screen.findByRole("switch", { name: "Show disconnected displays" }));
    await user.click(await screen.findByRole("button", { name: "HISENSE, not connected" }));
    expect(within(await screen.findByRole("region", { name: "Kept until you plug it in" })).getByText("Its bar layout and readings")).toBeVisible();
    expect(screen.getByRole("button", { name: /^Displays, / })).not.toHaveAccessibleName(/not connected/);
    plug([builtIn, dell, hisense], []);
    await act(async () => { window.dispatchEvent(new Event("focus")); });
    expect(screen.queryByRole("button", { name: "HISENSE, not connected" })).toBeNull();
    expect(screen.getByRole("heading", { name: "HISENSE", level: 2 })).toBeVisible();
  });

  it("hides disconnected displays on the Themes page until asked, and forgets one's bar settings", async () => {
    const user = userEvent.setup();
    const { bars } = backend();
    render(<HostContext.Provider value={{ platform: "macos", wayland: false }}><ToastProvider><WorkspacesPage start={{ kind: "themes" }} /></ToastProvider></HostContext.Provider>);
    const shows = await screen.findByRole("region", { name: "What each display shows" });
    expect(within(shows).getByRole("radio", { name: "Built-in" })).toBeChecked();
    expect(screen.queryByRole("button", { name: "HISENSE, not connected" })).toBeNull();
    await user.click(screen.getByRole("switch", { name: "Show disconnected displays" }));
    await user.click(await screen.findByRole("button", { name: "HISENSE, not connected" }));
    expect(within(shows).getByRole("heading", { name: "HISENSE" })).toBeVisible();
    expect(within(shows).getByText("Not connected")).toBeVisible();
    await user.click(within(shows).getByRole("button", { name: "Forget its bar settings" }));
    await waitFor(() => expect(bars).toContainEqual({ forget: "H" }));
    expect(shows).toHaveFocus();
    await user.click(screen.getByRole("switch", { name: "Show disconnected displays" }));
    expect(screen.queryByRole("button", { name: "HISENSE, not connected" })).toBeNull();
    expect(within(shows).getByRole("radio", { name: "Built-in" })).toBeChecked();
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
    await user.click(await screen.findByRole("switch", { name: "Show disconnected displays" }));
    await user.click(await screen.findByRole("button", { name: "HISENSE, not connected" }));
    await user.click(screen.getByRole("button", { name: "Remove the layout for HISENSE" }));
    await waitFor(() => expect(saves[saves.length - 1]).toEqual({}));
    await waitFor(() => expect(screen.getByRole("button", { name: "Forget HISENSE…" })).toHaveFocus());
    await user.click(await screen.findByRole("button", { name: "Undo" }));
    await waitFor(() => expect(saves[saves.length - 1]).toEqual({ displays: [{ id: "H", layout: "accordion" }] }));
    await user.click(screen.getByRole("button", { name: "Remove HISENSE from Mail’s preferred displays" }));
    await waitFor(() => expect(edits).toContainEqual({ kind: "displays", name: "Mail", displays: [] }));
    await waitFor(() => expect(screen.getByRole("button", { name: "Forget HISENSE…" })).toHaveFocus());
    await user.click(await screen.findByRole("button", { name: "Undo" }));
    await waitFor(() => expect(edits[edits.length - 1]).toEqual({ kind: "displays", name: "Mail", displays: ["H"] }));
  });

  it("puts back only what each Undo removed, whatever changed since", async () => {
    const user = userEvent.setup();
    const { saves } = backend({ displays: [{ id: "H", layout: "accordion", inner: 4 }] });
    const latest = () => saves[saves.length - 1];
    page();
    await user.click(await screen.findByRole("switch", { name: "Show disconnected displays" }));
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
    await user.click(await screen.findByRole("switch", { name: "Show disconnected displays" }));
    await user.click(await screen.findByRole("button", { name: "HISENSE, not connected" }));
    await user.click(screen.getByRole("button", { name: "Forget HISENSE…" }));
    const dialog = screen.getByRole("dialog", { name: "Forget HISENSE?" });
    expect(dialog).toHaveTextContent("Nimble forgets its own layout and its bar layout and readings. Mail no longer prefers it.");
    await user.click(within(dialog).getByRole("button", { name: "Forget" }));
    await waitFor(() => expect(edits).toContainEqual({ kind: "displays", name: "Mail", displays: [] }));
    await waitFor(() => expect(saves[saves.length - 1]).toEqual({}));
    expect(bars).toContainEqual({ forget: "H" });
    expect(await screen.findByText("Forgot HISENSE")).toBeVisible();
    await waitFor(() => expect(screen.queryByRole("button", { name: "HISENSE, not connected" })).toBeNull());
    expect(screen.getByRole("heading", { name: "Built-in", level: 2 })).toBeVisible();
  });

  it("keeps a disconnected display's main area until it is removed or forgotten", async () => {
    const user = userEvent.setup();
    const displays = [{ id: "H", mainAndStack: { side: "right", size: 70 } }];
    const { saves } = backend({ displays });
    page();
    await user.click(await screen.findByRole("switch", { name: "Show disconnected displays" }));
    await user.click(await screen.findByRole("button", { name: "HISENSE, not connected" }));
    const kept = within(await screen.findByRole("region", { name: "Kept until you plug it in" }));
    expect(kept.getByText("In Main and stack, side Right, size 70%")).toBeVisible();
    await user.click(kept.getByRole("button", { name: "Remove the main area for HISENSE" }));
    await waitFor(() => expect(saves[saves.length - 1]).toEqual({}));
    await user.click(await screen.findByRole("button", { name: "Undo" }));
    await waitFor(() => expect(saves[saves.length - 1]).toEqual({ displays }));
    await user.click(screen.getByRole("button", { name: "Forget HISENSE…" }));
    const dialog = screen.getByRole("dialog", { name: "Forget HISENSE?" });
    expect(dialog).toHaveTextContent("Nimble forgets its own main area and its bar layout and readings.");
    await user.click(within(dialog).getByRole("button", { name: "Forget" }));
    await waitFor(() => expect(saves[saves.length - 1]).toEqual({}));
  });

  it("doesn't say a display was forgotten when saving that fails", async () => {
    const user = userEvent.setup();
    const { edits } = backend(undefined, "settings.toml is read-only");
    page();
    await user.click(await screen.findByRole("switch", { name: "Show disconnected displays" }));
    await user.click(await screen.findByRole("button", { name: "HISENSE, not connected" }));
    await user.click(screen.getByRole("button", { name: "Forget HISENSE…" }));
    await user.click(within(screen.getByRole("dialog", { name: "Forget HISENSE?" })).getByRole("button", { name: "Forget" }));
    expect(await screen.findByText(/settings\.toml is read-only/)).toBeVisible();
    expect(edits).toEqual([]);
    expect(screen.queryByText("Forgot HISENSE")).toBeNull();
  });

  it("gives a display its own layout", async () => {
    const user = userEvent.setup();
    const { saves } = backend();
    page();
    const layout = within(await screen.findByRole("radiogroup", { name: "Layout on Built-in" }));
    expect(layout.getByRole("radio", { name: "Use the default · Tiles" })).toBeChecked();
    await user.click(layout.getByRole("radio", { name: "Accordion" }));
    await waitFor(() => expect(saves[saves.length - 1].displays).toContainEqual({ name: "Built-in", layout: "accordion" }));
  });

  it("gives a display its own side windows in Scrolling, and goes back to the default when they are cleared", async () => {
    const user = userEvent.setup();
    const { saves } = backend({ scrolling: { peek: 14 } });
    page();
    const layout = within(await screen.findByRole("radiogroup", { name: "Layout on Built-in" }));
    expect(screen.queryByRole("group", { name: /^Side windows/ })).toBeNull();
    await user.click(layout.getByRole("radio", { name: "Scrolling" }));
    const sides = within(await screen.findByRole("group", { name: "Side windows" }));
    const left = sides.getByRole("spinbutton", { name: "Shown left on Built-in, percent" });
    expect(left).toHaveValue(null);
    expect(left).toHaveAttribute("placeholder", "14");
    await replaceText(user, left, "41");
    await user.tab();
    expect(sides.getByRole("alert")).toHaveTextContent("Enter a whole number from 0 to 40.");
    await replaceText(user, left, "18");
    await user.tab();
    await waitFor(() => expect(saves[saves.length - 1].displays).toEqual([{ name: "Built-in", layout: "scrolling", scrolling: { peek: { left: 18 } } }]));
    await replaceText(user, sides.getByRole("spinbutton", { name: "Shown right on Built-in, percent" }), "18");
    await user.tab();
    await waitFor(() => expect(saves[saves.length - 1].displays).toEqual([{ name: "Built-in", layout: "scrolling", scrolling: { peek: 18 } }]));
    await user.click(layout.getByRole("radio", { name: /^Use the default/ }));
    expect(await screen.findByRole("group", { name: "Side windows in Scrolling" })).toBeVisible();
    for (const side of ["left", "right"]) {
      await replaceText(user, await screen.findByRole("spinbutton", { name: `Shown ${side} on Built-in, percent` }), "");
      await user.tab();
    }
    await waitFor(() => expect(saves[saves.length - 1].displays).toBeUndefined());
    expect(screen.queryByRole("group", { name: /^Side windows/ })).toBeNull();
  });

  it("names the side windows Above and Below on a portrait display", async () => {
    const { plug } = backend({ layout: "scrolling" });
    plug([{ ...builtIn, workArea: { x: 0, y: 0, width: 1080, height: 1920 } }], []);
    page();
    const sides = within(await screen.findByRole("group", { name: "Side windows" }));
    expect(sides.getByText("Above")).toBeVisible();
    expect(sides.getByRole("spinbutton", { name: "Shown below on Built-in, percent" })).toHaveAttribute("placeholder", "12");
  });

  it("keeps a disconnected display's side windows until they are removed, with Undo", async () => {
    const user = userEvent.setup();
    const displays = [{ id: "H", scrolling: { peek: { left: 10, right: 25 } } }];
    const { saves } = backend({ displays });
    page();
    await user.click(await screen.findByRole("switch", { name: "Show disconnected displays" }));
    await user.click(await screen.findByRole("button", { name: "HISENSE, not connected" }));
    const kept = within(await screen.findByRole("region", { name: "Kept until you plug it in" }));
    expect(kept.getByText("In Scrolling, 10% on the left, 25% on the right")).toBeVisible();
    await user.click(kept.getByRole("button", { name: "Forget HISENSE…" }));
    expect(screen.getByRole("dialog", { name: "Forget HISENSE?" })).toHaveTextContent("Nimble forgets its own side windows and its bar layout and readings.");
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    await user.click(kept.getByRole("button", { name: "Remove the side windows for HISENSE" }));
    await waitFor(() => expect(saves[saves.length - 1]).toEqual({}));
    await user.click(await screen.findByRole("button", { name: "Undo" }));
    await waitFor(() => expect(saves[saves.length - 1]).toEqual({ displays }));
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

  it("labels the Workspace zone button like the other zone buttons", async () => {
    const user = userEvent.setup();
    const snapshot: WorkspaceSnapshot = {
      folder: "/n", revision: "r1", upgraded: false, upgradeError: null, problem: null, notice: null, benches: [], overlay: "",
      workspaces: [{ ...row("Docs", ""), layout: "zones" }], tiling: { layout: "tiles" }, leaderKeys: [],
      status: { ownership: "manager", enabled: true, permission: true, displays: [builtIn, dell] },
    };
    mockCommands({
      live_workspace_request: ({ request }) => request.kind === "status" ? snapshot.status : snapshot,
      bar_settings: () => twoBars,
    });
    page();
    await user.click(await screen.findByRole("button", { name: "Docs, Workspace 1" }));
    await user.click(screen.getByRole("button", { name: "Edit zones…" }));
    expect(screen.getByRole("dialog")).toBeVisible();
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
      bar_settings: () => twoBars,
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

  it("draws each display's real bar, and keeps tiled windows clear of a rail", async () => {
    const setup = applyBarRequest(ownerSetup(), { display: { id: HISENSE.id, position: "left" } });
    const bar = mockBarSettings(setup);
    const snapshot: WorkspaceSnapshot = {
      folder: "/n", revision: "r1", upgraded: false, upgradeError: null, problem: null, notice: null, benches: [], overlay: "",
      workspaces: [row("Code", MACBOOK.id), row("Mail", HISENSE.id)], tiling: { layout: "tiles" }, leaderKeys: [],
      status: { ownership: "manager", enabled: true, permission: true, displays: mapDisplays(setup) },
    };
    mockCommands({
      live_workspace_request: ({ request }) => request.kind === "status" ? snapshot.status : snapshot,
      bar_settings: bar.handler,
    });
    page();
    const screenOf = async (name: string) => (await screen.findByRole("button", { name: new RegExp(`^${name}`) })).closest(".dd")!;
    const hisense = await screenOf("HISENSE");
    await waitFor(() => expect(hisense.querySelector("main.workspace-bar")).toHaveAttribute("data-side", "left"));
    const percent = (element: Element | null, side: "left" | "top" | "width" | "height") => parseFloat((element as HTMLElement).style[side]);
    const hisenseArea = hisense.querySelector(".dd-area");
    const rail = screen.getByRole("button", { name: "Workspace bar on HISENSE" });
    expect(percent(hisenseArea, "top")).toBe(0);
    expect(percent(hisenseArea, "left")).toBeGreaterThanOrEqual(percent(rail, "left") + percent(rail, "width"));
    expect(percent(hisenseArea, "left")).toBeGreaterThanOrEqual(44 * 100 / 3840);
    const macbook = await screenOf("Built-in Retina Display");
    expect(macbook.querySelector("main.workspace-bar")).toHaveClass("bar-capsules");
    const macbookArea = macbook.querySelector(".dd-area");
    expect(percent(macbookArea, "left")).toBe(0);
    expect(percent(macbookArea, "top")).toBeCloseTo(percent(screen.getByRole("button", { name: "Workspace bar on Built-in Retina Display" }), "height"));
    expect(percent(macbookArea, "top")).toBeGreaterThanOrEqual(46 * 100 / 982);
  });
});
