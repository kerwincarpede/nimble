import { readFileSync } from "node:fs";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { choose } from "../test/choose";
import userEvent, { type UserEvent } from "@testing-library/user-event";
import { replaceText } from "../test/replaceText";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { HostContext } from "../app/platform";
import { ToastProvider } from "../app/toasts";
import { mockBarSettings, ownerSetup } from "../test/mockBarSettings";
import { mockCommands } from "../test/mockCommands";
import { mockWorkspaceConfig } from "../test/mockWorkspaceConfig";
import { APP_ID_HELP } from "../workspace/apps";
import WorkspacesPage from "./WorkspacesPage";
import type { NamedWorkspace, WorkspaceEdit, WorkspaceSnapshot } from "./api";

const first: NamedWorkspace = {
  name: "Code", color: null, displays: ["HISENSE"], enter: [], leave: [],
  keys: [{ chord: "Alt+1", scope: "direct", command: "workspace-switch Code" }],
  benches: [{ name: "Morning", landing: true, placements: 2 }], commands: ["Leader Cut Main › W › 1"],
};
const second: NamedWorkspace = {
  name: "Mail", color: "#123456", displays: ["DELL"], enter: [], leave: [], keys: [], benches: [], commands: [],
};
const builtin = { id: "built-in-uuid", name: "Built-in", primary: true, builtIn: true, workArea: { x: 0, y: 0, width: 100, height: 80 } };
const initial: WorkspaceSnapshot = {
  folder: "/test/nimble", revision: "r1", upgraded: false, upgradeError: null, problem: null, notice: null, benches: ["Inbox zero", "Morning"],
  workspaces: [], overlay: "", tiling: null, leaderKeys: [],
  status: { ownership: "disabled", permission: true, displays: [builtin] },
};

function backend(workspaces: NamedWorkspace[] = [], overrides: Partial<WorkspaceSnapshot> = {}, pendingEdit?: Promise<void>, problems: string[] = [], pendingSetting?: Promise<void>) {
  let fail = "";
  const edits = vi.fn<(edit: WorkspaceEdit) => void>(() => {
    if (fail) throw fail;
  });
  const config = mockWorkspaceConfig({ workspaces: { ...initial, workspaces, ...overrides }, onEdit: edits });
  const calls = mockCommands({
    bar_settings: mockBarSettings(ownerSetup()).handler,
    live_workspace_request: async (args) => {
      if (args.request.kind === "edit") await pendingEdit;
      return config.workspaces(args);
    },
    workspace_request: ({ request }) => {
      if (request.kind === "apps") {
        return [{ name: "Spotify", app: { kind: "bundleId", id: "com.spotify.client" } }];
      }
      if (request.kind === "appRules") {
        return { folder: "/test/nimble", revision: "r1", problem: null, float: [], exclude: [], builtInExclusions: [], returnReopenedApps: true, unlisted: 0, pendingReleases: [], problems };
      }
      return [];
    },
    runtime_request: async ({ request }) => {
      if (request.kind === "saveNamespace") return config.saveTiling(request.value as WorkspaceSnapshot["tiling"]);
      if (request.kind !== "setSetting") throw new Error(`Unexpected ${request.kind}`);
      await pendingSetting;
      return { revision: "r2" };
    },
  });
  return {
    calls, edits, reject: (error: string) => { fail = error; },
    replaceWorkspaces: config.replaceWorkspaces,
  };
}

const button = (name: string) => screen.getByRole("button", { name });
const menu = async () => within(await screen.findByRole("navigation", { name: "Workspaces page" }));
const entry = async (name: string) => (await menu()).getByRole("button", { name: new RegExp(`^${name}, Workspace`) });
const openWorkspace = async (user: UserEvent, name: string) => user.click(await entry(name));

describe("Workspaces", () => {
  beforeEach(() => localStorage.clear());

  it("starts empty, can turn on management with zero Workspaces, and creates through a keyboard form", async () => {
    const user = userEvent.setup();
    const { calls, edits } = backend();
    render(<ToastProvider><WorkspacesPage /></ToastProvider>);
    expect(await screen.findByRole("heading", { name: "Make your first Workspace" })).toBeVisible();
    expect(screen.getByText("With no Workspaces, each display tiles as one group.")).toBeVisible();
    await user.click(button("Turn on"));
    expect(await screen.findByText("Managing windows", { exact: false })).toBeVisible();
    await user.click(button("Pause"));
    expect(await screen.findByText("Paused", { exact: false })).toBeVisible();
    await waitFor(() => expect(button("Resume")).toHaveFocus());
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
    expect(await entry("Design")).toHaveAttribute("aria-current", "page");
    expect(screen.getByText("Created Design")).toBeVisible();
    expect(edits).toHaveBeenCalledWith({ kind: "create", name: "Design", displays: ["built-in"], color: null, position: 0 });
    expect(calls).toContainEqual({ cmd: "live_workspace_request", payload: { request: { kind: "manage", action: "enable" } } });
  });

  it.each(["windows", "linux"] as const)("asks for Workspace keys in the setup guide on %s where they work", async (platform) => {
    const user = userEvent.setup();
    const status = (automation: boolean) => ({ status: { ...initial.status, capabilities: { management: true, automation } } });
    const page = <HostContext.Provider value={{ platform, wayland: false }}><ToastProvider><WorkspacesPage /></ToastProvider></HostContext.Provider>;
    backend([second], status(true));
    const { unmount } = render(page);
    const steps = within(await screen.findByRole("list", { name: "Setup steps" }));
    await user.click(steps.getByRole("button", { name: "Give it keys" }));
    expect((await menu()).getByRole("button", { name: /^Keys/ })).toHaveAttribute("aria-current", "page");
    unmount();
    backend([second], status(false));
    render(page);
    expect(within(await screen.findByRole("list", { name: "Setup steps" })).queryByRole("button", { name: "Give it keys" })).toBeNull();
  });

  it("gives no keys to a Workspace that failed to save", async () => {
    const user = userEvent.setup();
    const { calls, reject } = backend([first]);
    render(<ToastProvider><WorkspacesPage /></ToastProvider>);
    await user.click(await screen.findByRole("button", { name: "New Workspace" }));
    const dialog = screen.getByRole("dialog", { name: "New Workspace" });
    expect(within(dialog).getByRole("button", { name: "1" })).toHaveAttribute("aria-pressed", "true");
    reject("The configuration changed on disk. Reload to continue.");
    await user.type(within(dialog).getByRole("textbox", { name: "Name" }), "Notes{Enter}");
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("The configuration changed on disk.");
    await act(async () => { await new Promise((done) => setTimeout(done, 0)); });
    expect(calls.filter(({ cmd, payload }) => cmd === "runtime_request" && JSON.stringify(payload).includes("saveNamespace"))).toEqual([]);
  });

  it("moves through the menu with arrows and reorders by Alt+Arrow without reassigning keys", async () => {
    const user = userEvent.setup();
    const { edits } = backend([first, second]);
    render(<WorkspacesPage />);
    const code = await entry("Code");
    expect(code).toHaveAccessibleDescription("Drag, or press ⌥ ↑ or ⌥ ↓, to reorder.");
    code.focus();
    await user.keyboard("{ArrowDown}");
    expect(await entry("Mail")).toHaveFocus();
    await user.keyboard("{Enter}");
    expect(button("Rename Mail")).toBeVisible();
    expect(screen.getByText("#123456")).toBeVisible();
    await user.keyboard("{Alt>}{ArrowUp}{/Alt}");
    expect(await screen.findByText("Mail moved to position 1 of 2.")).toBeInTheDocument();
    expect(edits).toHaveBeenCalledWith({ kind: "reorder", name: "Mail", position: 0 });
    expect(await entry("Mail")).toHaveFocus();
    expect((await menu()).getAllByRole("listitem")[1]).toHaveTextContent("⌥1");
  });

  it("puts the keyboard on the page title after Reload clears an error", async () => {
    const user = userEvent.setup();
    const { reject } = backend([first, second]);
    render(<WorkspacesPage />);
    (await entry("Code")).focus();
    reject("The disk is full");
    await user.keyboard("{Alt>}{ArrowDown}{/Alt}");
    const alert = await screen.findByRole("alert");
    reject("");
    await user.click(within(alert).getByRole("button", { name: "Reload" }));
    await waitFor(() => expect(screen.queryByText("The disk is full")).toBeNull());
    expect(screen.getByRole("heading", { level: 1 })).toHaveFocus();
  });

  it("leaves focus alone after a reorder that moved nothing or wasn't saved", async () => {
    const user = userEvent.setup();
    const { edits, reject, replaceWorkspaces } = backend([first, second]);
    render(<WorkspacesPage />);
    const typeAndReload = async () => {
      await user.click((await menu()).getByRole("button", { name: /^Events/ }));
      const command = screen.getAllByRole("textbox", { name: "Command" })[0];
      await user.click(command);
      replaceWorkspaces([{ ...first }, { ...second }]);
      await act(async () => { window.dispatchEvent(new Event("focus")); });
      expect(command).toHaveFocus();
    };
    (await entry("Code")).focus();
    await user.keyboard("{Alt>}{ArrowUp}{/Alt}");
    expect(edits).not.toHaveBeenCalled();
    await typeAndReload();

    reject("The disk is full");
    (await entry("Code")).focus();
    await user.keyboard("{Alt>}{ArrowDown}{/Alt}");
    expect(await screen.findByText("The disk is full")).toBeVisible();
    await typeAndReload();
  });

  it.each<{ name: string; overrides: Partial<WorkspaceSnapshot["status"]>; label: string; tiling?: WorkspaceSnapshot["tiling"] }>([
    { name: "keys another app holds", overrides: { shortcutError: "Cannot register alt+Digit7, alt+Digit8: taken" }, label: "Keys, 2 keys held by another app" },
    { name: "keys that are off", overrides: { shortcutError: "The shortcut service stopped." }, label: "Keys, Keys are off" },
    { name: "service keys that are off", overrides: { serviceKeyError: "Unknown window command: nonsense" }, label: "Keys, Service keys are off" },
    { name: "a window a rule hasn't released", overrides: { pendingExclusionReleases: [{ bundleId: "com.grabit.app", appName: "Grab-it", workspace: "Code", state: "blocked" }] }, label: "App rules, 1 window not released yet" },
    { name: "a failed Event", tiling: { hooks: { focusChanged: "missing" } }, overrides: { hooks: { focusChanged: { at: 1, ok: false, code: 127, message: "not found" } } }, label: "Events, 1 failed" },
    { name: "failed Workspace actions", overrides: { actionResults: { Mail: { enter: [{ ok: false, message: "No app", atMs: 1 }], leave: [{ ok: false, message: "No app", atMs: 1 }] } } }, label: "Mail, Workspace 1 of 1, 2 actions failed" },
  ])("marks the menu entry for $name", async ({ overrides, label, tiling = null }) => {
    backend([{ ...second, displays: [] }], { tiling, status: { ...initial.status, ownership: "manager", enabled: true, ...overrides } });
    render(<WorkspacesPage />);
    const marked = (await menu()).getByRole("button", { name: label });
    expect(within(marked).getByText(label.slice(label.lastIndexOf(", ") + 2))).toHaveClass("ws-warn");
  });

  it("marks App rules when a rule matches nothing", async () => {
    backend([first], {}, undefined, ["“Grab” matches no app."]);
    render(<WorkspacesPage />);
    expect(await screen.findByRole("button", { name: "App rules, 1 rule matches nothing" })).toBeVisible();
  });

  it("says Saving… while a window focus change is written, then Saved", async () => {
    const user = userEvent.setup();
    let finish = () => {};
    const written = new Promise<void>((resolve) => { finish = resolve; });
    backend([first], {}, undefined, [], written);
    render(<WorkspacesPage />);
    await user.click((await menu()).getByRole("button", { name: /^Themes/ }));
    expect(screen.getByText("Saved")).toBeVisible();
    await user.click(await screen.findByRole("switch", { name: "Window focus" }));
    expect(await screen.findByText("Saving…")).toBeVisible();
    finish();
    expect(await screen.findByText("Saved")).toBeVisible();
  });

  it("puts the keyboard back on a control that was off while its change saved", async () => {
    const user = userEvent.setup();
    let finish = () => {};
    const { edits } = backend([first, second], {}, new Promise<void>((resolve) => { finish = resolve; }));
    render(<><WorkspacesPage /><button type="button">Outside</button></>);
    await openWorkspace(user, "Code");
    const layouts = within(await screen.findByRole("radiogroup", { name: "Layout for Code" }));
    layouts.getByRole("radio", { name: "Accordion" }).focus();
    await user.keyboard(" ");
    const accordion = layouts.getByRole("radio", { name: "Accordion" });
    await waitFor(() => expect(accordion).toBeDisabled());
    act(() => {
      button("Outside").focus();
      button("Outside").blur();
    });
    expect(document.body).toHaveFocus();
    finish();
    await waitFor(() => expect(edits).toHaveBeenCalledWith({ kind: "layout", name: "Code", layout: "accordion" }));
    await waitFor(() => expect(accordion).toHaveFocus());
  });

  it("reorders Workspaces by dragging in the menu", async () => {
    const { edits } = backend([first, second]);
    render(<WorkspacesPage />);
    const dataTransfer = { effectAllowed: "", setData: vi.fn() };
    fireEvent.dragStart(await entry("Mail"), { dataTransfer });
    fireEvent.dragOver(await entry("Code"), { dataTransfer });
    fireEvent.drop(await entry("Code"), { dataTransfer });
    await waitFor(() => expect(edits).toHaveBeenCalledWith({ kind: "reorder", name: "Mail", position: 0 }));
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

  it("keeps the menu quiet about a waiting Workspace, says where it waits on its page and sets its display", async () => {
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
    expect(await entry("Code")).toHaveAccessibleName("Code, Workspace 1 of 2, Built-in");
    await openWorkspace(user, "Code");
    expect(screen.getByRole("note")).toHaveTextContent("HISENSE isn’t connected. Code shows on Built-in for now.");
    expect(button("Also prefer Built-in")).toBeEnabled();
    expect(button("Forget HISENSE…")).toBeEnabled();
    await openWorkspace(user, "Mail");
    const preferred = () => screen.getByRole("group", { name: "Preferred displays" });
    expect(preferred()).toHaveTextContent("DELL Not connected");
    expect(screen.getByText("Saved")).toBeVisible();
    await user.click(button("Remove DELL"));
    expect(screen.getByText("Saving…")).toBeVisible();
    finishEdit();
    await waitFor(() => expect(preferred()).toHaveTextContent("Main display, whichever that is."));
    expect(edits).toHaveBeenCalledWith({ kind: "displays", name: "Mail", displays: [] });
  });

  it("opens on Displays, ignores an older saved selection and starts each page at its top", async () => {
    const user = userEvent.setup();
    localStorage.setItem("nimble.workspaces.selection", JSON.stringify({ kind: "setup", page: "keys" }));
    backend([first, second]);
    render(<WorkspacesPage />);
    expect(await screen.findByRole("heading", { name: "Displays", level: 1 })).toBeVisible();
    expect((await menu()).getByRole("button", { name: /^Displays/ })).toHaveAttribute("aria-current", "page");
    const page = screen.getByRole("article");
    page.scrollTop = 640;
    await openWorkspace(user, "Code");
    expect(page.scrollTop).toBe(0);
    expect(screen.getByText("Switches to Code")).toBeVisible();
    expect(screen.getByText("Only Code")).toBeVisible();
  });

  it("sets a Workspace's own layout and lists its number keys", async () => {
    const user = userEvent.setup();
    const { edits } = backend([first, second], { tiling: { shortcuts: { direct: { "Alt+1": "workspace-switch Code", "Alt+Shift+1": "workspace-send-and-follow Code" } } } });
    render(<WorkspacesPage />);
    await openWorkspace(user, "Code");
    const layout = screen.getByRole("radiogroup", { name: "Layout for Code" });
    expect(within(layout).getByRole("radio", { name: "Zones" })).toBeEnabled();
    expect(within(layout).getByRole("radio", { name: "Follow Built-in · Tiles" })).toBeChecked();
    await user.click(within(layout).getByRole("radio", { name: "Accordion" }));
    await waitFor(() => expect(edits).toHaveBeenCalledWith({ kind: "layout", name: "Code", layout: "accordion" }));
    const trail = within(await screen.findByRole("list", { name: "Where this layout comes from" }));
    expect(trail.getAllByRole("listitem").map((step) => step.textContent)).toEqual(["Default Tiles", "Code Accordion"]);
    await user.click(within(layout).getByRole("radio", { name: "Scrolling" }));
    await waitFor(() => expect(edits).toHaveBeenLastCalledWith({ kind: "layout", name: "Code", layout: "scrolling" }));
    await waitFor(() => expect(trail.getAllByRole("listitem").map((step) => step.textContent)).toEqual(["Default Tiles", "Code Scrolling"]));
    expect(screen.queryByText(/Side windows/)).toBeNull();
    await user.click(within(screen.getByRole("radiogroup", { name: "Layout for Code" })).getByRole("radio", { name: /^Follow Built-in/ }));
    await waitFor(() => expect(edits).toHaveBeenLastCalledWith({ kind: "layout", name: "Code", layout: null }));
    const keys = screen.getByRole("combobox", { name: "Keys" });
    expect(keys).toHaveTextContent("⌥1 switches⌥⇧1 sends the window");
    await user.click(keys);
    const digits = within(screen.getByRole("listbox", { name: "Keys" }));
    expect(digits.getByRole("option", { name: "No number keys" })).toBeInTheDocument();
    expect(digits.getByRole("option", { name: "⌥1 switches, ⌥⇧1 sends the window", selected: true })).toBeInTheDocument();
  });

  const bound = (tiling: Record<string, string>, more: Partial<WorkspaceSnapshot> = {}) => backend([first, second], { tiling: { shortcuts: { direct: tiling } }, ...more });
  const labelled = async (user: UserEvent, name: string, label: string) => {
    await openWorkspace(user, name);
    const field = screen.getByRole("textbox", { name: "Label" });
    await user.clear(field);
    await user.type(field, `${label}{Enter}`);
  };

  it("labels a Workspace and gives it the label's keys", async () => {
    const user = userEvent.setup();
    const { edits } = bound({ "Alt+1": "workspace-switch Code", "Alt+Shift+1": "workspace-send-and-follow Code", "Alt+J": "cycle-layout" });
    render(<WorkspacesPage />);
    await labelled(user, "Code", "t");
    await waitFor(() => expect(edits).toHaveBeenCalledWith({ kind: "label", name: "Code", label: "T" }));
    expect(await (await menu()).findByRole("button", { name: /^Code, Workspace 1 of 2, label T/ })).toHaveTextContent(/^T/);
    expect(screen.getByRole("button", { name: "Code, Workspace T" })).toBeVisible();
    await user.click(await screen.findByRole("button", { name: "Use ⌥T and ⌥⇧T" }));
    await waitFor(() => expect(screen.getByRole("combobox", { name: "Keys" })).toHaveTextContent("⌥T switches⌥⇧T sends the window"));
    expect(screen.queryByRole("button", { name: "Use ⌥T and ⌥⇧T" })).toBeNull();
    await labelled(user, "Code", " ");
    await waitFor(() => expect(edits).toHaveBeenLastCalledWith({ kind: "label", name: "Code", label: null }));
  });

  it("names what uses a label's key and offers the next free number", async () => {
    const user = userEvent.setup();
    bound({ "Alt+T": "toggle-layout", "Alt+J": "cycle-layout", "Alt+1": "workspace-switch Mail" });
    render(<WorkspacesPage />);
    await labelled(user, "Code", "T");
    expect(await screen.findByText(/⌥T already switches between Tiles and Accordion/)).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Use ⌥2 and ⌥⇧2" }));
    expect(await screen.findByText(/Code keeps ⌥2/)).toBeVisible();
    expect(screen.getByRole("combobox", { name: "Keys" })).toHaveTextContent("⌥2 switches");
  });

  it("refuses a label another Workspace uses, or one longer than a character", async () => {
    const user = userEvent.setup();
    const { edits } = backend([{ ...first, label: "T" }, second]);
    render(<WorkspacesPage />);
    await labelled(user, "Mail", "t");
    expect(screen.getByRole("alert")).toHaveTextContent("Code already uses T. Choose another label.");
    await labelled(user, "Mail", "ab");
    expect(screen.getByRole("alert")).toHaveTextContent("Use one letter or digit.");
    expect(edits).not.toHaveBeenCalled();
  });

  it("dims a Workspace hidden with its display and keeps it editable", async () => {
    const user = userEvent.setup();
    const hidden = { name: "Mail", displayId: null, hidden: true, active: false, focused: false, members: 0, parked: 0, fallback: false };
    const { edits } = backend([first, { ...second, label: "T", onlyWhenConnected: true }], {
      status: { ownership: "manager", enabled: true, permission: true, displays: [builtin], workspaces: [{ ...hidden, name: "Code", hidden: false, displayId: builtin.id }, hidden] },
    });
    render(<WorkspacesPage />);
    const mail = await (await menu()).findByRole("button", { name: "Mail, Workspace 2 of 2, label T, Not connected" });
    expect(mail).toHaveClass("away");
    const css = readFileSync("src/live-workspaces/pages.css", "utf8");
    const short = css.split("@media (max-height: 760px) and (min-width: 860px) {")[1].split("\n}")[0];
    const style = document.createElement("style");
    style.textContent = `${css}\n${short}`;
    document.head.append(style);
    const mark = within(mail).getByText("Not connected");
    expect(getComputedStyle(mark).display).not.toBe("none");
    expect(getComputedStyle(mark.parentElement!).opacity).not.toBe("0.55");
    expect(getComputedStyle(within(mail).getByText("Mail")).opacity).toBe("0.55");
    expect(getComputedStyle((await entry("Code")).querySelector("small")!).display).toBe("none");
    style.remove();
    await user.click(mail);
    expect(screen.queryByRole("button", { name: "Mail, Workspace T" })).toBeNull();
    expect(screen.getByRole("button", { name: "Switch to" })).toBeDisabled();
    expect(screen.getByText("Mail needs DELL.")).toBeVisible();
    expect(screen.getByText(/Mail is hidden until it connects/)).toBeVisible();
    const only = screen.getByRole("switch", { name: "Only show when one of these is connected" });
    expect(only).toBeChecked();
    await user.click(only);
    await waitFor(() => expect(edits).toHaveBeenCalledWith({ kind: "onlyWhenConnected", name: "Mail", on: false }));
  });

  it("keeps a hidden Workspace dimmed and marked when one of its actions failed", async () => {
    backend([first, { ...second, onlyWhenConnected: true }], {
      status: {
        ownership: "manager", enabled: true, permission: true, displays: [builtin],
        workspaces: [{ name: "Mail", displayId: null, hidden: true, active: false, focused: false, members: 0, parked: 0, fallback: false }],
        actionResults: { Mail: { enter: [], leave: [{ ok: false, message: "No app", atMs: 1 }] } },
      },
    });
    render(<WorkspacesPage />);
    const mail = await (await menu()).findByRole("button", { name: "Mail, Workspace 2 of 2, Not connected · 1 action failed" });
    expect(mail).toHaveClass("away");
    expect(within(mail).getByText("Not connected · 1 action failed")).toHaveClass("ws-warn");
  });

  it("restores a removed Workspace's label, switch and keys on Undo", async () => {
    const user = userEvent.setup();
    const { edits } = backend([first, { ...second, label: "T", onlyWhenConnected: true }], {
      tiling: { shortcuts: { direct: { "Alt+T": "workspace-switch Mail", "Alt+Shift+T": "workspace-send-and-follow Mail", "Alt+J": "cycle-layout" } } },
    });
    render(<ToastProvider><WorkspacesPage /></ToastProvider>);
    await openWorkspace(user, "Mail");
    await user.click(button("More actions for Mail"));
    await user.click(screen.getByRole("menuitem", { name: "Remove…" }));
    await user.click(button("Remove Mail"));
    await user.click(await screen.findByRole("button", { name: "Undo" }));
    await waitFor(() => expect(edits).toHaveBeenLastCalledWith({ kind: "onlyWhenConnected", name: "Mail", on: true }));
    expect(edits).toHaveBeenCalledWith(expect.objectContaining({ kind: "create", name: "Mail", label: "T" }));
    await openWorkspace(user, "Mail");
    await waitFor(() => expect(screen.getByRole("combobox", { name: "Keys" })).toHaveTextContent("⌥T switches"));
  });

  it("restores the wheel, mouse button and swipe bindings of a removed Workspace on Undo", async () => {
    const user = userEvent.setup();
    const gestures = { "Alt+Button4": "workspace-switch mail", "Alt+WheelUp": "workspace-next", Swipe4Up: "workspace-send-and-follow Mail", "Alt+Button5": { run: "say Mail" } };
    const { calls } = backend([first, { ...second, id: "mail" }], { tiling: { gestures } });
    render(<ToastProvider><WorkspacesPage /></ToastProvider>);
    await openWorkspace(user, "Mail");
    await user.click(button("More actions for Mail"));
    await user.click(screen.getByRole("menuitem", { name: "Remove…" }));
    await user.click(button("Remove Mail"));
    await user.click(await screen.findByRole("button", { name: "Undo" }));
    await waitFor(() => expect(calls.map(({ payload }) => (payload as { request?: { kind?: string; value?: unknown } } | undefined)?.request)
      .filter((request) => request?.kind === "saveNamespace").pop()?.value).toEqual({ gestures: { ...gestures, "Alt+Button4": "workspace-switch Mail" } }));
  });

  it("restores every key of a removed Workspace on Undo, however it was set", async () => {
    const user = userEvent.setup();
    const { calls } = backend([first, { ...second, id: "mail" }], {
      tiling: { shortcuts: {
        direct: { "Control+Alt+M": "workspace-switch --toggle mail", "Alt+Shift+M": "workspace-send Mail", "Alt+J": "cycle-layout" },
        service: { M: "workspace-switch Mail" },
      } },
    });
    render(<ToastProvider><WorkspacesPage /></ToastProvider>);
    await openWorkspace(user, "Mail");
    await user.click(button("More actions for Mail"));
    await user.click(screen.getByRole("menuitem", { name: "Remove…" }));
    await user.click(button("Remove Mail"));
    await user.click(await screen.findByRole("button", { name: "Undo" }));
    await waitFor(() => expect(calls.map(({ payload }) => (payload as { request?: { kind?: string; value?: unknown } } | undefined)?.request)
      .filter((request) => request?.kind === "saveNamespace").pop()?.value).toEqual({ shortcuts: {
      direct: { "Control+Alt+M": "workspace-switch --toggle Mail", "Alt+Shift+M": "workspace-send Mail", "Alt+J": "cycle-layout" },
      service: { M: "workspace-switch Mail" },
    } }));
  });

  it("counts only connected displays whose own layout differs from the shared one", async () => {
    const dell = { id: "dell-uuid", name: "DELL", primary: false, builtIn: false, workArea: { x: 100, y: 0, width: 100, height: 80 } };
    const tiling = (rules: { id?: string; name?: string; layout?: string }[]) => ({ layout: "tiles", displays: rules }) as unknown as WorkspaceSnapshot["tiling"];
    const status = { ownership: "manager", permission: true, displays: [builtin, dell] } as WorkspaceSnapshot["status"];
    backend([first], {
      status,
      tiling: tiling([{ id: dell.id, layout: "accordion" }, { name: "SAMSUNG", layout: "scrolling" }, { id: builtin.id, layout: "tiles" }]),
    });
    const { unmount } = render(<WorkspacesPage />);
    expect(await (await menu()).findByRole("button", { name: /^Layout and spacing, Tiles · 1 display differs/ })).toBeInTheDocument();
    unmount();
    backend([first], { status, tiling: tiling([{ name: "SAMSUNG", layout: "scrolling" }, { id: builtin.id, layout: "tiles" }]) });
    render(<WorkspacesPage />);
    const layout = await (await menu()).findByRole("button", { name: /^Layout and spacing/ });
    expect(layout.getAttribute("aria-label")).not.toMatch(/differ/);
  });

  it("marks one entry as the open page", async () => {
    const user = userEvent.setup();
    backend([first, second]);
    render(<WorkspacesPage />);
    const current = async () => (await menu()).getAllByRole("button").filter((item) => item.getAttribute("aria-current") === "page").map((item) => item.getAttribute("aria-label"));
    await openWorkspace(user, "Code");
    expect(await current()).toEqual(["Code, Workspace 1 of 2, Built-in"]);
    await user.click((await menu()).getByRole("button", { name: /^Layout and spacing/ }));
    expect(await current()).toEqual(["Layout and spacing, Tiles"]);
    expect(screen.queryByRole("region", { name: "Your displays" })).toBeNull();
  });

  it("selects the nearest Workspace after a reload removes the selection", async () => {
    const user = userEvent.setup();
    const third = { ...second, name: "Web" };
    const { replaceWorkspaces } = backend([first, second, third]);
    render(<WorkspacesPage />);
    await openWorkspace(user, "Mail");

    replaceWorkspaces([first, third]);
    fireEvent(window, new Event("focus"));
    expect(await screen.findByRole("button", { name: "Rename Web" })).toBeVisible();
    expect(await entry("Web")).toHaveAttribute("aria-current", "page");
    expect(screen.getByRole("button", { name: "Rename Web" })).toBeInTheDocument();

    replaceWorkspaces([first]);
    fireEvent(window, new Event("focus"));
    expect(await screen.findByRole("button", { name: "Rename Code" })).toBeVisible();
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
    expect(await screen.findByText(/^Removed Mail\./)).toBeVisible();
    await user.click(button("Undo"));
    await waitFor(() => expect(edits).toHaveBeenCalledWith({ kind: "addAction", name: "Mail", trigger: "leave", action: { url: "https://example.com" } }));
    expect(edits).toHaveBeenCalledWith({ kind: "create", name: "Mail", color: "#123456", displays: ["DELL"], position: 1 });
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
    expect(await screen.findByRole("heading", { name: "Make your first Workspace" })).toBeVisible();
    expect(edits).toHaveBeenLastCalledWith({ kind: "remove", name: "Mail", target: null });
  });

  it("drops the error from a removal once the windows came back", async () => {
    const user = userEvent.setup();
    const { reject } = backend([first, second], { status: { ...initial.status, ownership: "manager", enabled: true } });
    render(<ToastProvider><WorkspacesPage /></ToastProvider>);
    await openWorkspace(user, "Code");
    await user.click(await screen.findByRole("button", { name: "More actions for Code" }));
    await user.click(screen.getByRole("menuitem", { name: "Remove…" }));
    reject("Some windows did not come back.");
    await user.click(button("Remove Code"));
    const dialog = within(screen.getByRole("dialog"));
    expect(await dialog.findByRole("alert")).toHaveTextContent("Some windows did not come back.");
    reject("");
    await user.click(dialog.getByRole("button", { name: "Bring all windows back" }));
    await waitFor(() => expect(dialog.queryByRole("alert")).toBeNull());
    expect(dialog.getByRole("button", { name: "Remove Code" })).toBeEnabled();
  });

  it("folds the left panel into a remembered rail and puts focus on the replacement control", async () => {
    const user = userEvent.setup();
    backend([first]);
    render(<WorkspacesPage />);
    await entry("Code");
    const separator = screen.getByRole("separator", { name: "Resize menu" });
    separator.focus();
    await user.keyboard("{ArrowRight}");
    expect(localStorage.getItem("nimble.workspaces.listWidth")).toBe("272");
    await user.click(button("Hide menu"));
    expect(button("Show menu")).toHaveFocus();
    expect(screen.queryByRole("separator")).toBeNull();
    expect(localStorage.getItem("nimble.workspaces.listFolded")).toBe("true");
    await user.click(button("Show menu"));
    expect(button("Hide menu")).toHaveFocus();
  });

  it("shows the menu as icons at a narrow width, and keeps the page full size", async () => {
    const user = userEvent.setup();
    const width = vi.spyOn(window, "innerWidth", "get").mockReturnValue(750);
    try {
      backend([first]);
      render(<WorkspacesPage />);
      const icons = await menu();
      expect(screen.getByRole("navigation", { name: "Workspaces page" })).toHaveClass("icons");
      expect(screen.queryByRole("separator")).toBeNull();
      expect(screen.queryByRole("button", { name: "Hide menu" })).toBeNull();
      await user.click(icons.getByRole("button", { name: /^Code/ }));
      expect(screen.getByRole("button", { name: "Rename Code" })).toBeVisible();
      await user.click(icons.getByRole("button", { name: /^Keys/ }));
      expect(await screen.findByRole("heading", { name: "Keys", level: 1 })).toBeVisible();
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
    expect(button("New Workspace")).toBeDisabled();
    expect(button("Rename Code")).toBeDisabled();
    expect(screen.getByText("Saving unavailable.")).toBeVisible();
    expect(screen.getByText(/previous built-in Workspaces/)).toBeVisible();
  });

  it("shows only the paused-saving notice while an upgrade is held", async () => {
    const reason = "Nimble couldn't upgrade your configuration to the current format, so it saves nothing until it can. tiling.toml has a mistake on line 2, column 1: expected a table.";
    backend([first], { upgraded: false, upgradeError: null, problem: reason });
    render(<WorkspacesPage />);
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("saves nothing until it can");
    expect(screen.getAllByRole("alert")).toHaveLength(1);
    expect(document.querySelectorAll(".notice")).toHaveLength(1);
    expect(screen.queryByText(/previous built-in Workspaces/)).toBeNull();
  });

  it("remembers that the upgrade notice was dismissed", async () => {
    const user = userEvent.setup();
    backend([first], { upgraded: true });
    const { unmount } = render(<WorkspacesPage />);
    const notice = await screen.findByText(/previous built-in Workspaces were saved/);
    expect(notice.closest(".notice")).toHaveClass("info");
    await user.click(button("Dismiss"));
    expect(screen.queryByText(/previous built-in Workspaces/)).toBeNull();
    expect(screen.getByRole("heading", { name: "Displays", level: 1 })).toHaveFocus();
    expect(localStorage.getItem("nimble.workspaces.upgradeNoticeDismissed")).toBe("true");
    unmount();
    render(<WorkspacesPage />);
    await entry("Code");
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
    expect(button("New Workspace")).toBeEnabled();
    await user.click(button("Dismiss"));
    expect(screen.queryByText(/undid a Workspace edit/)).toBeNull();
    expect(screen.getByRole("heading", { name: "Displays", level: 1 })).toHaveFocus();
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
    await waitFor(() => expect(within(enterSec).getByLabelText(/Run a command, action 1 of 3/)).toHaveFocus());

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
    expect(urlInput).toHaveAttribute("spellcheck", "false");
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
    await user.click(await within(enterSec).findByRole("option", { name: /Spotify/ }));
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

  it("returns focus to Add action after an action is added or the adder closes", async () => {
    const user = userEvent.setup();
    backend([first]);
    render(<WorkspacesPage />);
    await openWorkspace(user, "Code");
    const enter = within(await screen.findByRole("region", { name: "When you switch to Code" }));
    await user.click(enter.getByRole("button", { name: "Add action" }));
    await user.click(enter.getByRole("menuitem", { name: "Run a command" }));
    await user.keyboard("{Escape}");
    expect(enter.getByRole("button", { name: "Add action" })).toHaveFocus();
    await user.click(enter.getByRole("button", { name: "Add action" }));
    await user.click(enter.getByRole("menuitem", { name: "Open a URL" }));
    await user.click(enter.getByRole("button", { name: "Cancel" }));
    expect(enter.getByRole("button", { name: "Add action" })).toHaveFocus();
    await user.click(enter.getByRole("button", { name: "Add action" }));
    await user.click(enter.getByRole("menuitem", { name: "Run a command" }));
    await user.keyboard("echo hi{Enter}");
    expect(enter.getByRole("button", { name: "Add action" })).toHaveFocus();
  });

  it("suggests a command this system can run", async () => {
    const user = userEvent.setup();
    backend([first]);
    render(<HostContext.Provider value={{ platform: "windows", wayland: false }}><WorkspacesPage /></HostContext.Provider>);
    await openWorkspace(user, "Code");
    const enter = within(await screen.findByRole("region", { name: "When you switch to Code" }));
    await user.click(enter.getByRole("button", { name: "Add action" }));
    await user.click(enter.getByRole("menuitem", { name: "Run a command" }));
    expect(enter.getByRole("textbox", { name: "Command" })).toHaveAttribute("placeholder", "start ms-settings:quiethours");
  });

  it("keeps focus in the list after removing an action", async () => {
    const user = userEvent.setup();
    backend([{ ...first, enter: [{ command: "echo one" }, { url: "https://example.com" }] }]);
    render(<ToastProvider><WorkspacesPage /></ToastProvider>);
    await openWorkspace(user, "Code");
    const enter = within(await screen.findByRole("region", { name: "When you switch to Code" }));
    await user.click(enter.getByRole("button", { name: "Remove Run a command" }));
    await waitFor(() => expect(enter.getByRole("listitem", { name: "Open a URL, action 1 of 1" })).toHaveFocus());
    await user.click(enter.getByRole("button", { name: "Remove Open a URL" }));
    await waitFor(() => expect(enter.getByRole("button", { name: "Add action" })).toHaveFocus());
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
    expect(await screen.findByText(unavailable)).toBeVisible();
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

describe("leaving the Label field with a click", () => {
  it("saves the label and still does what was clicked", async () => {
    const user = userEvent.setup();
    const { edits } = backend([first, second]);
    render(<WorkspacesPage />);
    await openWorkspace(user, "Code");
    await user.type(screen.getByRole("textbox", { name: "Label" }), "t");
    await user.click(screen.getByRole("button", { name: "Blue" }));
    await waitFor(() => expect(edits.mock.calls.map(([edit]) => edit.kind)).toEqual(["label", "color"]));
  });

  it("keeps what you type while the last label saves", async () => {
    const user = userEvent.setup();
    let finish = () => {};
    const { edits } = backend([first, second], {}, new Promise<void>((resolve) => { finish = resolve; }));
    render(<WorkspacesPage />);
    await openWorkspace(user, "Code");
    const label = screen.getByRole("textbox", { name: "Label" });
    await user.type(label, "t{Enter}");
    await user.clear(label);
    await user.type(label, "x");
    finish();
    await waitFor(() => expect(edits).toHaveBeenCalledWith({ kind: "label", name: "Code", label: "T" }));
    await act(async () => { await new Promise((done) => setTimeout(done, 0)); });
    expect(label).toHaveValue("x");
  });

  it("keeps a dialog the click opened, and lets it save", async () => {
    const user = userEvent.setup();
    const { edits } = backend([first, second]);
    render(<WorkspacesPage />);
    await openWorkspace(user, "Code");
    await user.type(screen.getByRole("textbox", { name: "Label" }), "t");
    await user.click(screen.getAllByRole("button", { name: "New Workspace" })[0]);
    await waitFor(() => expect(edits).toHaveBeenCalledWith({ kind: "label", name: "Code", label: "T" }));
    await user.type(await screen.findByRole("textbox", { name: "Name" }), "Design{Enter}");
    await waitFor(() => expect(edits.mock.calls.map(([edit]) => edit.kind)).toEqual(["label", "create"]));
  });
});

it("keeps a new action's text when it could not be saved", async () => {
  const user = userEvent.setup();
  const { reject } = backend([first]);
  render(<WorkspacesPage />);
  await openWorkspace(user, "Code");
  const enter = within(await screen.findByRole("region", { name: "When you switch to Code" }));
  await user.click(enter.getByRole("button", { name: "Add action" }));
  await user.click(enter.getByRole("menuitem", { name: "Run a command" }));
  reject("disk is full");
  await user.keyboard("echo a long command{Enter}");
  expect(await screen.findByText(/disk is full/)).toBeVisible();
  const command = enter.getByRole("textbox", { name: "Command" });
  expect(command).toHaveAttribute("spellcheck", "false");
  expect(command).toHaveValue("echo a long command");
  expect(command).toHaveFocus();
});

it("moves focus to the next preferred display once a slow removal is saved", async () => {
  const user = userEvent.setup();
  let done = () => {};
  const { edits } = backend([{ ...first, displays: ["HISENSE", "DELL"] }], {}, new Promise<void>((resolve) => { done = resolve; }));
  render(<WorkspacesPage />);
  await openWorkspace(user, "Code");
  await user.click(screen.getByRole("button", { name: "Remove HISENSE" }));
  await new Promise((resolve) => setTimeout(resolve, 40));
  done();
  await waitFor(() => expect(edits).toHaveBeenCalled());
  await waitFor(() => expect(screen.getByRole("button", { name: "Remove DELL" })).toHaveFocus());
});
