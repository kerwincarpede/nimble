import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { choose } from "../test/choose";
import userEvent, { type UserEvent } from "@testing-library/user-event";
import { replaceText } from "../test/replaceText";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { HostContext } from "../app/platform";
import { ToastProvider } from "../app/toasts";
import { mockCommands } from "../test/mockCommands";
import { mockWorkspaceConfig } from "../test/mockWorkspaceConfig";
import { APP_ID_HELP } from "../workspace/apps";
import WorkspacesPage from "./WorkspacesPage";
import type { NamedWorkspace, WorkspaceEdit, WorkspaceSnapshot } from "./api";

const first: NamedWorkspace = {
  name: "Code", color: null, display: "HISENSE", enter: [], leave: [],
  keys: [{ chord: "Alt+1", scope: "direct", command: "workspace-switch Code" }],
  benches: [{ name: "Morning", landing: true, placements: 2 }], commands: ["Leader Cut Main › W › 1"],
};
const second: NamedWorkspace = {
  name: "Mail", color: "#123456", display: "DELL", enter: [], leave: [], keys: [], benches: [], commands: [],
};
const builtin = { id: "built-in-uuid", name: "Built-in", primary: true, builtIn: true, workArea: { x: 0, y: 0, width: 100, height: 80 } };
const initial: WorkspaceSnapshot = {
  folder: "/test/nimble", revision: "r1", upgraded: false, upgradeError: null, problem: null, notice: null, benches: ["Inbox zero", "Morning"],
  workspaces: [], overlay: "", tiling: null, leaderKeys: [],
  status: { ownership: "disabled", permission: true, displays: [builtin] },
};

function backend(workspaces: NamedWorkspace[] = [], overrides: Partial<WorkspaceSnapshot> = {}, pendingEdit?: Promise<void>) {
  let fail = "";
  const edits = vi.fn<(edit: WorkspaceEdit) => void>(() => {
    if (fail) throw fail;
  });
  const config = mockWorkspaceConfig({ workspaces: { ...initial, workspaces, ...overrides }, onEdit: edits });
  const calls = mockCommands({
    live_workspace_request: async (args) => {
      if (args.request.kind === "edit") await pendingEdit;
      return config.workspaces(args);
    },
    workspace_request: ({ request }) => {
      if (request.kind === "apps") {
        return [{ name: "Spotify", app: { kind: "bundleId", id: "com.spotify.client" } }];
      }
      if (request.kind === "appRules") {
        return { folder: "/test/nimble", revision: "r1", problem: null, float: [], exclude: [], pendingReleases: [], problems: [] };
      }
      return [];
    },
  });
  return {
    calls, edits, reject: (error: string) => { fail = error; },
    replaceWorkspaces: config.replaceWorkspaces,
  };
}

const button = (name: string) => screen.getByRole("button", { name });
const list = () => screen.getByRole("listbox", { name: "Workspaces" });
const openWorkspace = async (user: UserEvent, name: string) => user.click(await screen.findByRole("option", { name: new RegExp(name) }));

describe("Workspaces", () => {
  beforeEach(() => localStorage.clear());

  it("starts empty, can turn on management with zero Workspaces, and creates through a keyboard form", async () => {
    const user = userEvent.setup();
    const { calls, edits } = backend();
    render(<ToastProvider><WorkspacesPage /></ToastProvider>);
    expect(await screen.findByText("No Workspaces yet")).toBeVisible();
    expect(screen.getByText("With no Workspaces, each display tiles as one group.")).toBeVisible();
    await user.click(button("Turn on"));
    expect(await screen.findByText("Managing windows", { exact: false })).toBeVisible();
    await user.click(button("Pause"));
    expect(await screen.findByText("Paused", { exact: false })).toBeVisible();
    await user.click(button("Resume"));
    const create = () => screen.getAllByRole("button", { name: "New Workspace" })[0];
    await waitFor(() => expect(create()).toBeEnabled());
    await user.click(create());
    const dialog = screen.getByRole("dialog", { name: "New Workspace" });
    const name = within(dialog).getByRole("textbox", { name: "Name" });
    expect(name).toHaveFocus();
    expect(button("Create")).toBeDisabled();
    await user.type(name, "  Design  ");
    await user.click(button("Blue"));
    await user.click(button("Auto"));
    await choose(user, screen.getByRole("combobox", { name: "Display" }), "Built-in, Main");
    await user.click(screen.getByRole("checkbox", { name: "No keys for now" }));
    name.focus();
    await user.keyboard("{Enter}");
    expect(await screen.findByRole("option", { name: /Design/ })).toBeVisible();
    expect(screen.getByText("Created Design")).toBeVisible();
    expect(edits).toHaveBeenCalledWith({ kind: "create", name: "Design", display: "built-in", color: null, position: 0 });
    expect(calls).toContainEqual({ cmd: "live_workspace_request", payload: { request: { kind: "manage", action: "enable" } } });
  });

  it("uses one list Tab stop, opens with Enter and reorders by Alt+Arrow without reassigning keys", async () => {
    const user = userEvent.setup();
    const { edits } = backend([first, second]);
    render(<WorkspacesPage />);
    expect(await screen.findByRole("listbox")).toHaveAttribute("tabindex", "0");
    expect(list()).toHaveAccessibleDescription("Drag, or press ⌥ ↑ or ⌥ ↓, to reorder.");
    expect(within(list()).getAllByRole("option").every((option) => !option.hasAttribute("tabindex"))).toBe(true);
    list().focus();
    await user.keyboard("{ArrowDown}{Enter}");
    expect(button("Rename Mail")).toBeVisible();
    expect(screen.getByText("#123456")).toBeVisible();
    await user.keyboard("{Alt>}{ArrowUp}{/Alt}");
    expect(await screen.findByText("Mail moved to position 1 of 2.")).toBeInTheDocument();
    expect(edits).toHaveBeenCalledWith({ kind: "reorder", name: "Mail", position: 0 });
    expect(within(list()).getAllByRole("option")[1]).toHaveTextContent("⌥1");
  });

  it("explains why switching is unavailable while management is paused", async () => {
    const user = userEvent.setup();
    backend([first], { status: { ...initial.status, ownership: "manager", enabled: true, paused: true } });
    render(<WorkspacesPage />);
    await openWorkspace(user, "Code");
    const change = await screen.findByRole("button", { name: "Switch to" });
    expect(change).toBeDisabled();
    expect(change).toHaveAccessibleDescription("Resume window management to switch.");
    expect(screen.getByText("Resume window management to switch.")).toBeVisible();
  });

  it("lists fallback and live state with words and sets the display on this Mac", async () => {
    const user = userEvent.setup();
    let finishEdit = () => {};
    const pendingEdit = new Promise<void>((resolve) => { finishEdit = resolve; });
    const { edits } = backend([first, second], { status: {
      ...initial.status, ownership: "manager",
      workspaces: [
        { name: "Mail", displayId: builtin.id, active: true, focused: false, members: 2, parked: 0, fallback: true },
      ],
    } }, pendingEdit);
    render(<WorkspacesPage />);
    expect(await screen.findByRole("option", { name: /Code.*Waiting.*Built-in/ })).toBeVisible();
    expect(screen.getByRole("option", { name: /Mail.*Active.*Built-in/ })).toBeVisible();
    const showing = within(screen.getByRole("region", { name: "Now" })).getByRole("button", { name: "Mail Showing · 2 windows" });
    expect(within(showing).getByText("Mail")).toBeVisible();
    expect(within(showing).getByText("Showing · 2 windows")).toBeVisible();
    await user.click(showing);
    expect(screen.getByRole("combobox", { name: "Preferred display" })).toHaveTextContent("DELLNot connected");
    await openWorkspace(user, "Code");
    expect(screen.getByText("HISENSE is disconnected. This Workspace falls back to Built-in.")).toBeVisible();
    await user.click(screen.getByRole("option", { name: /Mail/ }));
    expect(screen.getByRole("combobox", { name: "Preferred display" })).toHaveTextContent("DELLNot connected");
    expect(screen.queryByLabelText("On this Mac")).toBeNull();
    expect(screen.getByText("Changes save as you go.")).toBeVisible();
    await choose(user, screen.getByRole("combobox", { name: "Preferred display" }), "Main display");
    expect(screen.getByText("Saving…")).toBeVisible();
    finishEdit();
    await waitFor(() => expect(screen.getByRole("combobox", { name: "Preferred display" })).toHaveTextContent("Main display"));
    expect(edits).toHaveBeenCalledWith({ kind: "display", name: "Mail", display: "" });
  });

  it("opens on Your desktop, starts each pane at its top and words each key", async () => {
    const user = userEvent.setup();
    backend([first, second]);
    render(<WorkspacesPage />);
    expect(await screen.findAllByRole("heading", { name: "Your desktop", level: 2 })).toHaveLength(2);
    const pane = screen.getByRole("article");
    Object.defineProperty(pane, "scrollTop", { value: 640, writable: true });
    await openWorkspace(user, "Code");
    expect(pane.scrollTop).toBe(0);
    expect(screen.getByText("Switches to Code")).toBeVisible();
    expect(screen.getByText("Shows on")).toBeVisible();
    pane.scrollTop = 640;
    await user.click(screen.getByRole("button", { name: "Clear selection" }));
    expect(await screen.findAllByRole("heading", { name: "Your desktop", level: 2 })).toHaveLength(2);
    expect(pane.scrollTop).toBe(0);
    expect(within(list()).queryByRole("option", { selected: true })).toBeNull();
  });

  it("sets a Workspace's own layout and lists its number keys", async () => {
    const user = userEvent.setup();
    const { edits } = backend([first, second], { tiling: { shortcuts: { direct: { "Alt+1": "workspace-switch Code", "Alt+Shift+1": "workspace-send-and-follow Code" } } } });
    render(<WorkspacesPage />);
    await openWorkspace(user, "Code");
    const layout = screen.getByRole("radiogroup", { name: "Layout for Code" });
    expect(within(layout).getByRole("radio", { name: "Zones" })).toBeEnabled();
    expect(within(layout).getByRole("radio", { name: "Display default · Tiles" })).toBeChecked();
    await user.click(within(layout).getByRole("radio", { name: "Accordion" }));
    await waitFor(() => expect(edits).toHaveBeenCalledWith({ kind: "layout", name: "Code", layout: "accordion" }));
    expect(await screen.findByText("Code uses Accordion on every display.")).toBeVisible();
    await user.click(within(screen.getByRole("radiogroup", { name: "Layout for Code" })).getByRole("radio", { name: /^Display default/ }));
    await waitFor(() => expect(edits).toHaveBeenLastCalledWith({ kind: "layout", name: "Code", layout: null }));
    const keys = screen.getByRole("combobox", { name: "Keys" });
    expect(keys).toHaveTextContent("⌥1 switches⌥⇧1 sends the window");
    await user.click(keys);
    const digits = within(screen.getByRole("listbox", { name: "Keys" }));
    expect(digits.getByRole("option", { name: "No number keys" })).toBeInTheDocument();
    expect(digits.getByRole("option", { name: "⌥1 switches, ⌥⇧1 sends the window", selected: true })).toBeInTheDocument();
  });

  it("selects only the Behaviour row while its page is open", async () => {
    const user = userEvent.setup();
    backend([first, second]);
    render(<WorkspacesPage />);
    expect(await screen.findAllByRole("heading", { name: "Your desktop", level: 2 })).toHaveLength(2);
    await openWorkspace(user, "Code");
    expect(screen.getByRole("option", { name: /Code/, selected: true })).toBeInTheDocument();

    expect(screen.queryByRole("button", { name: /^Displays/ })).toBeNull();
    const spacing = screen.getAllByRole("button", { name: /^Layout and spacing/ })[0];
    await user.click(spacing);

    expect(spacing).toHaveAttribute("aria-current", "page");
    expect(within(list()).queryByRole("option", { selected: true })).toBeNull();
  });

  it("selects the nearest Workspace after a reload removes the selection", async () => {
    const user = userEvent.setup();
    const third = { ...second, name: "Web" };
    const { replaceWorkspaces } = backend([first, second, third]);
    render(<WorkspacesPage />);
    await user.click(await screen.findByRole("option", { name: /Mail/ }));

    replaceWorkspaces([first, third]);
    fireEvent(window, new Event("focus"));
    expect(await screen.findByRole("option", { name: /Web/, selected: true })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Rename Web" })).toBeInTheDocument();

    replaceWorkspaces([first]);
    fireEvent(window, new Event("focus"));
    expect(await screen.findByRole("option", { name: /Code/, selected: true })).toBeInTheDocument();
  });

  it("shows the Workspace ID read-only and keeps it through a rename", async () => {
    const user = userEvent.setup();
    backend([{ ...first, id: "code" }, second]);
    render(<ToastProvider><WorkspacesPage /></ToastProvider>);
    await openWorkspace(user, "Code");
    expect(await screen.findByLabelText("Workspace ID")).toHaveTextContent("code");
    expect(screen.queryByRole("textbox", { name: /ID/ })).toBeNull();
    await user.click(button("Rename Code"));
    await replaceText(user, screen.getByRole("textbox", { name: "Name" }), "Review");
    await user.click(button("Continue"));
    await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Rename" }));
    expect(await screen.findByRole("button", { name: "Rename Review" })).toBeVisible();
    expect(screen.getByLabelText("Workspace ID")).toHaveTextContent("code");
  });

  it("guards duplicate names and previews rename links before any save", async () => {
    const user = userEvent.setup();
    const { edits, calls } = backend([first, second]);
    render(<ToastProvider><WorkspacesPage /></ToastProvider>);
    await openWorkspace(user, "Code");
    await user.click(await screen.findByRole("button", { name: "Rename Code" }));
    const name = screen.getByRole("textbox", { name: "Name" });
    await user.clear(name);
    await user.type(name, " mAIL ");
    expect(screen.getByRole("alert")).toHaveTextContent("Mail already uses that name");
    expect(button("Continue")).toBeDisabled();
    await user.clear(name);
    await user.type(name, "Review");
    await user.click(button("Continue"));
    const dialog = screen.getByRole("dialog");
    expect(within(dialog).getByText("Leader Cut Main › W › 1")).toBeVisible();
    expect(within(dialog).getByText("Morning")).toBeVisible();
    expect(edits).not.toHaveBeenCalled();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog")).toBeNull();
    await user.click(button("Rename Code"));
    const rename = screen.getByRole("textbox", { name: "Name" });
    await user.clear(rename);
    await user.type(rename, "Review");
    await user.click(button("Continue"));
    await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Rename" }));
    expect(await screen.findByRole("button", { name: "Rename Review" })).toBeVisible();
    expect(screen.getByText("Renamed Code to Review")).toBeVisible();
    expect(calls).toContainEqual({
      cmd: "live_workspace_request",
      payload: { request: { kind: "edit", folder: "/test/nimble", basedOn: "r1", edit: { kind: "rename", name: "Code", target: "Review" } } },
    });
  });

  it("undoes a removal with the Workspace's colour, display, place, layout and actions", async () => {
    const user = userEvent.setup();
    const mail: NamedWorkspace = { ...second, layout: "accordion", enter: [{ command: "echo in" }], leave: [{ url: "https://example.com" }] };
    const { edits } = backend([first, mail]);
    render(<ToastProvider><WorkspacesPage /></ToastProvider>);
    await openWorkspace(user, "Mail");
    await user.click(await screen.findByLabelText("More actions for Mail"));
    await user.click(screen.getByRole("menuitem", { name: "Remove…" }));
    await user.click(button("Remove Mail"));
    const notice = await screen.findByText(/^Removed Mail\./);
    await user.click(within(notice).getByRole("button", { name: "Undo" }));
    await waitFor(() => expect(edits).toHaveBeenCalledWith({ kind: "addAction", name: "Mail", trigger: "leave", action: { url: "https://example.com" } }));
    expect(edits).toHaveBeenCalledWith({ kind: "create", name: "Mail", color: "#123456", display: "DELL", position: 1 });
    expect(edits).toHaveBeenCalledWith({ kind: "layout", name: "Mail", layout: "accordion" });
    expect(edits).toHaveBeenCalledWith({ kind: "addAction", name: "Mail", trigger: "enter", action: { command: "echo in" } });
    expect(screen.queryByText(/^Removed Mail\./)).toBeNull();
  });

  it("requires a destination, reports a stale removal, and returns to first run after the last removal", async () => {
    const user = userEvent.setup();
    const { edits, reject } = backend([first, second]);
    render(<ToastProvider><WorkspacesPage /></ToastProvider>);
    const remove = async (name: string) => {
      await openWorkspace(user, name);
      await user.click(await screen.findByRole("button", { name: `More actions for ${name}` }));
      await user.click(screen.getByRole("menuitem", { name: "Remove…" }));
    };
    await remove("Code");
    expect(screen.getByRole("combobox", { name: "Move its windows and Bench targets to" })).toHaveTextContent("Mail");
    await user.click(button("Remove Code"));
    expect(await screen.findByText(/^Removed Code\. Its windows moved to Mail/)).toBeVisible();
    expect(edits).toHaveBeenCalledWith({ kind: "remove", name: "Code", target: "Mail" });
    await remove("Mail");
    expect(screen.getByText("Windows stay on their displays.", { exact: false })).toBeVisible();
    reject("The configuration changed outside Nimble. Reload it before saving.");
    await user.click(button("Remove Mail"));
    expect(await screen.findByRole("alert")).toHaveTextContent("changed outside");
    expect(button("Remove Mail")).toBeDisabled();
    expect(screen.queryByText(/^Removed Mail/)).not.toBeInTheDocument();
    await user.click(button("Reload"));
    reject("");
    await remove("Mail");
    await user.click(button("Remove Mail"));
    expect(await screen.findByText("No Workspaces yet")).toBeVisible();
    expect(edits).toHaveBeenLastCalledWith({ kind: "remove", name: "Mail", target: null });
  });

  it("folds the left panel into a remembered rail and puts focus on the replacement control", async () => {
    const user = userEvent.setup();
    backend([first]);
    render(<WorkspacesPage />);
    await screen.findByRole("listbox");
    const separator = screen.getByRole("separator", { name: "Resize Workspaces" });
    separator.focus();
    await user.keyboard("{ArrowRight}");
    expect(localStorage.getItem("nimble.workspaces.listWidth")).toBe("316");
    await user.click(button("Hide Workspaces"));
    expect(button("Show Workspaces")).toHaveFocus();
    expect(screen.queryByRole("listbox")).toBeNull();
    expect(localStorage.getItem("nimble.workspaces.listFolded")).toBe("true");
    await user.click(button("Show Workspaces"));
    expect(button("Hide Workspaces")).toHaveFocus();
  });

  it("keeps the map beside a rail at a narrow width and returns to the rail on Escape", async () => {
    const user = userEvent.setup();
    const width = vi.spyOn(window, "innerWidth", "get").mockReturnValue(750);
    try {
      backend([first]);
      render(<WorkspacesPage />);
      const rail = within(await screen.findByRole("navigation", { name: "Workspaces and Behaviour" }));
      expect(screen.queryByRole("listbox")).toBeNull();
      expect(screen.queryByRole("separator", { name: "Resize pane" })).toBeNull();
      expect(screen.getByRole("separator", { name: "Resize action panel" })).toBeVisible();
      expect(screen.getAllByRole("heading", { name: "Your desktop" })[0]).toBeVisible();
      await user.click(rail.getByRole("button", { name: "Code" }));
      expect(button("Back to the map")).toHaveFocus();
      expect(screen.getByRole("button", { name: "Rename Code" })).toBeVisible();
      await user.keyboard("{Escape}");
      await waitFor(() => expect(rail.getByRole("button", { name: "Code" })).toHaveFocus());
      await user.click(rail.getByRole("button", { name: /^Keys/ }));
      expect(await screen.findByRole("heading", { name: "Keys" })).toBeVisible();
    } finally {
      width.mockRestore();
    }
  });


  it("shows a recovered configuration without letting edits overwrite it", async () => {
    const user = userEvent.setup();
    backend([first], { upgraded: true, problem: "tiling.toml has a mistake" });
    render(<WorkspacesPage />);
    expect(await screen.findByRole("alert")).toHaveTextContent("tiling.toml has a mistake");
    await openWorkspace(user, "Code");
    expect(button("New")).toBeDisabled();
    expect(button("Rename Code")).toBeDisabled();
    expect(screen.getByText("Saving unavailable.")).toBeVisible();
    expect(screen.getByText(/previous built-in Workspaces/)).toBeVisible();
  });

  it("remembers that the upgrade notice was dismissed", async () => {
    const user = userEvent.setup();
    backend([first], { upgraded: true });
    const { unmount } = render(<WorkspacesPage />);
    const notice = await screen.findByText(/previous built-in Workspaces were saved/);
    expect(notice.closest(".notice")).toHaveClass("info");
    await user.click(button("Dismiss"));
    expect(screen.queryByText(/previous built-in Workspaces/)).toBeNull();
    expect(localStorage.getItem("nimble.workspaces.upgradeNoticeDismissed")).toBe("true");
    unmount();
    render(<WorkspacesPage />);
    await screen.findByRole("listbox");
    expect(screen.queryByText(/previous built-in Workspaces/)).toBeNull();
  });

  it("explains an unsaved upgrade until it can be saved, and an undone edit until dismissed", async () => {
    const user = userEvent.setup();
    backend([first], {
      upgraded: true, upgradeError: "tiling.toml has a mistake on line 3.",
      notice: "Nimble undid a Workspace edit that could not finish.",
    });
    render(<WorkspacesPage />);
    const alerts = await screen.findAllByRole("alert");
    expect(alerts.map((alert) => alert.textContent).join(" ")).toMatch(/couldn’t save them to the configuration yet\. tiling.toml has a mistake on line 3\./);
    expect(button("Try again")).toBeVisible();
    expect(button("New")).toBeEnabled();
    await user.click(button("Dismiss"));
    expect(screen.queryByText(/undid a Workspace edit/)).toBeNull();
    expect(screen.getByText(/couldn’t save them/)).toBeVisible();
  });

  it("adds, reorders, removes and reports results on enter and leave actions", async () => {
    const user = userEvent.setup();
    const mail: NamedWorkspace = {
      ...second,
      enter: [
        { bench: "Inbox zero" },
        { command: 'shortcuts run "Focus: Mail"' },
        { app: "com.spotify.client", label: "Spotify" },
      ],
      leave: [{ command: 'shortcuts run "Focus: Off"' }],
    };
    const { edits } = backend([mail], {
      status: {
        ...initial.status,
        ownership: "manager",
        enabled: true,
        actionResults: {
          Mail: {
            enter: [
              { ok: true, message: "Switched", atMs: 1000 },
              null,
              { ok: false, message: "Spotify isn’t installed.", atMs: 1001 },
            ],
            leave: [{ ok: true, message: "Ran · exit 0", atMs: 1002 }],
          },
        },
      },
    });
    render(<WorkspacesPage />);
    await openWorkspace(user, "Mail");
    const enterSec = await screen.findByRole("region", { name: "When you switch to Mail" });
    const leaveSec = screen.getByRole("region", { name: "When you leave Mail" });

    expect(within(enterSec).getByText("Switch to Bench Inbox zero")).toBeVisible();
    expect(within(enterSec).getByText("Switched")).toBeVisible();
    expect(within(enterSec).getByText('shortcuts run "Focus: Mail"')).toBeVisible();
    expect(within(enterSec).getByText(/Failed · Spotify isn’t installed\./)).toBeVisible();
    expect(within(leaveSec).getByText("Ran · exit 0")).toBeVisible();
    expect(screen.queryByText("4 Workspace actions")).not.toBeInTheDocument();

    expect(within(enterSec).getByRole("list")).toHaveAccessibleDescription("Drag, or press ⌥ ↑ or ⌥ ↓, to reorder.");
    expect(within(enterSec).getAllByTitle("Drag, or press ⌥ ↑ or ⌥ ↓, to reorder.")).toHaveLength(3);

    const secondItem = within(enterSec).getByLabelText(/Run a command, action 2 of 3/);
    secondItem.focus();
    await user.keyboard("{Alt>}{ArrowUp}{/Alt}");
    await waitFor(() => expect(edits).toHaveBeenCalledWith({
      kind: "reorderAction", name: "Mail", trigger: "enter", from: 1, to: 0,
    }));

    const items = within(enterSec).getAllByRole("listitem");
    const dataTransfer = { effectAllowed: "", setData: vi.fn() };
    fireEvent.dragStart(items[0], { dataTransfer });
    fireEvent.dragOver(items[2], { dataTransfer });
    fireEvent.drop(items[2], { dataTransfer });
    await waitFor(() => expect(edits).toHaveBeenCalledWith({
      kind: "reorderAction", name: "Mail", trigger: "enter", from: 0, to: 2,
    }));

    await user.click(within(enterSec).getByRole("button", { name: "Remove Open Spotify" }));
    await waitFor(() => expect(edits).toHaveBeenCalledWith({
      kind: "removeAction", name: "Mail", trigger: "enter", index: 1,
    }));

    await user.click(within(enterSec).getByRole("button", { name: "Add action" }));
    await user.click(within(enterSec).getByRole("menuitem", { name: "Open a URL" }));
    const urlInput = within(enterSec).getByRole("textbox", { name: "URL" });
    await replaceText(user, urlInput, "not-a-url");
    await user.click(within(enterSec).getByRole("button", { name: "Add" }));
    expect(within(enterSec).getByRole("alert")).toHaveTextContent("Enter an http://, https:// or mailto: URL.");
    await replaceText(user, urlInput, "file:///Users/me/notes.txt");
    await user.click(within(enterSec).getByRole("button", { name: "Add" }));
    expect(within(enterSec).getByRole("alert")).toHaveTextContent("Enter an http://, https:// or mailto: URL.");
    await replaceText(user, urlInput, "https://mail.example.com");
    await user.click(within(enterSec).getByRole("button", { name: "Add" }));
    await waitFor(() => expect(edits).toHaveBeenCalledWith({
      kind: "addAction", name: "Mail", trigger: "enter", action: { url: "https://mail.example.com" },
    }));

    await user.click(within(leaveSec).getByRole("button", { name: "Add action" }));
    await user.click(within(leaveSec).getByRole("menuitem", { name: "Switch to a Bench" }));
    await choose(user, within(leaveSec).getByRole("combobox", { name: "Bench" }), "Morning");
    await user.click(within(leaveSec).getByRole("button", { name: "Add" }));
    await waitFor(() => expect(edits).toHaveBeenCalledWith({
      kind: "addAction", name: "Mail", trigger: "leave", action: { bench: "Morning" },
    }));

    await user.click(within(enterSec).getByRole("button", { name: "Add action" }));
    await user.click(within(enterSec).getByRole("menuitem", { name: "Open an app" }));
    await user.click(await within(enterSec).findByRole("button", { name: /Spotify/ }));
    await waitFor(() => expect(edits).toHaveBeenCalledWith({
      kind: "addAction", name: "Mail", trigger: "enter", action: { app: "com.spotify.client", label: "Spotify" },
    }));

    await user.click(within(leaveSec).getByRole("button", { name: "Add action" }));
    await user.click(within(leaveSec).getByRole("menuitem", { name: "Run a command" }));
    await user.click(within(leaveSec).getByRole("button", { name: "Add" }));
    expect(within(leaveSec).getByRole("alert")).toHaveTextContent("Enter a command to run.");
    await replaceText(user, within(leaveSec).getByRole("textbox", { name: "Command" }), "echo bye");
    await user.click(within(leaveSec).getByRole("button", { name: "Add" }));
    await waitFor(() => expect(edits).toHaveBeenCalledWith({
      kind: "addAction", name: "Mail", trigger: "leave", action: { command: "echo bye" },
    }));
  });

  it("explains why a Bench action is unavailable when there are no Benches", async () => {
    const user = userEvent.setup();
    backend([first], { benches: [] });
    render(<WorkspacesPage />);
    await openWorkspace(user, "Code");
    const enter = within(await screen.findByRole("region", { name: "When you switch to Code" }));
    await user.click(enter.getByRole("button", { name: "Add action" }));
    expect(enter.getByRole("menuitem", { name: /Switch to a Bench.*Make a Bench first/ })).toBeDisabled();
    expect(enter.getByRole("menuitem", { name: "Run a command" })).toBeEnabled();
  });

  it("explains on Linux why the bar is missing", async () => {
    backend([second]);
    const unavailable = "Install gtk-layer-shell (package gtk-layer-shell or libgtk-layer-shell0) and restart Nimble to use the bar.";
    render(
      <HostContext.Provider value={{ platform: "linux", wayland: true, bar: { showsBar: false, reservesSpace: false, unavailable } }}>
        <WorkspacesPage />
      </HostContext.Provider>,
    );
    expect(await screen.findByRole("note")).toHaveTextContent(unavailable);
  });

  it.each([
    ["windows", "C:\\Tools\\code.exe"],
    ["linux", "org.gnome.Calculator"],
  ] as const)("picks a local app for Workspace actions on %s", async (platform, appId) => {
    const user = userEvent.setup();
    const mail: NamedWorkspace = { ...second, enter: [{ command: "echo hi" }] };
    const { edits } = backend([mail]);
    render(
      <HostContext.Provider value={{ platform, wayland: false }}>
        <WorkspacesPage />
      </HostContext.Provider>,
    );
    await openWorkspace(user, "Mail");
    const enter = within(await screen.findByRole("region", { name: "When you switch to Mail" }));
    expect(screen.getByText("Workspace actions run while Nimble manages windows.")).toBeVisible();
    await user.click(enter.getByRole("button", { name: "Remove Run a command" }));
    await waitFor(() => expect(enter.queryByText("echo hi")).toBeNull());

    await user.click(enter.getByRole("button", { name: "Add action" }));
    await user.click(enter.getByRole("menuitem", { name: "Open an app" }));
    await user.click(await enter.findByRole("button", { name: "Enter an app ID by hand" }));
    await replaceText(user, enter.getByRole("textbox", { name: APP_ID_HELP[platform] }), appId);
    await replaceText(user, enter.getByRole("textbox", { name: "Name" }), "Tool");
    await user.click(enter.getByRole("button", { name: "Add app" }));
    expect(edits).toHaveBeenLastCalledWith({
      kind: "addAction", name: "Mail", trigger: "enter", action: { app: appId, label: "Tool" },
    });
  });
});
