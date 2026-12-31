import { act, fireEvent, render, renderHook, screen, waitFor, within } from "@testing-library/react";
import userEvent, { type UserEvent } from "@testing-library/user-event";
import { leaveClickedButtonsUnfocused } from "../test/webkitFocus";
import { replaceText } from "../test/replaceText";
import { useState } from "react";
import { afterEach, beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { HostContext, useHost } from "../app/platform";
import type { ManagementStatus, WorkspaceSnapshot } from "../live-workspaces/api";
import { NO_LAYOUT } from "../live-workspaces/keyStyles";
import type { TilingSettings } from "../live-workspaces/tiling";
import type { Platform } from "../runtime/types";
import { choose } from "../test/choose";
import { mockCommands } from "../test/mockCommands";
import { useWorkspaceSnapshot } from "../live-workspaces/useWorkspaceSnapshot";
import { ToastProvider } from "../app/toasts";
import { resetSettings } from "../runtime/settingStore";
import { useKeyClipboard } from "./clipboard";
import { useWorkspaceLayerEditor, type WorkspaceLayerDraft } from "./useWorkspaceLayerEditor";
import { itemsAt } from "./navigation";
import type { Snippet } from "../snippets/api";
import type { MenuItem } from "./types";
import { SHIFT_HOLD_MS } from "./useHeldShift";
import WorkspaceKeyDialog from "./WorkspaceKeyDialog";
import { WorkspaceInspector, WorkspaceMap, WorkspaceTree } from "./WorkspaceLayerPage";

function backend(saveError?: string, capabilities?: ManagementStatus["capabilities"], recordFails = false, changes: Partial<WorkspaceSnapshot> = {}, snippets: Snippet[] = []) {
  const snapshot: WorkspaceSnapshot = {
    folder: "/test/nimble", revision: "r1", upgraded: false, upgradeError: null, problem: null, notice: null, benches: [],
    workspaces: [{ name: "Mail", color: null, displays: [], keys: [], benches: [], commands: [], enter: [], leave: [] }], overlay: "",
    tiling: { shortcuts: { direct: { "Alt+4": "workspace-switch Mail", "Alt+Shift+4": "workspace-send-and-follow Mail", "Super+8": "workspace-back" } } },
    leaderKeys: [{ name: "Launcher", key: "Alt+L" }], status: { ownership: "manager", displays: [], capabilities }, ...changes,
  };
  const saves: TilingSettings[] = [];
  const recording: string[] = [];
  const calls = mockCommands({
    snippets_request: () => ({ snippets, recoveredFrom: null }),
    live_workspace_request: ({ request }) => {
      if (request.kind === "recordKeys") {
        recording.push(`workspace:${request.recording}`);
        if (recordFails && request.recording) throw new Error("busy");
        return null;
      }
      return request.kind === "status" ? snapshot.status : snapshot;
    },
    leader_request: ({ request }) => {
      if (request.kind === "recordTrigger") recording.push(`leader:${request.enabled}`);
      return null;
    },
    runtime_request: ({ request }) => {
      if (request.kind === "keyLayout") return { ...NO_LAYOUT, recorded: { KeyY: "KeyZ", Semicolon: null } };
      if (request.kind !== "saveNamespace") throw new Error(`Unexpected ${request.kind}`);
      expect(request).toMatchObject({ namespace: "tiling", basedOn: "r1", checkLeaderRevision: true });
      if (saveError) throw saveError;
      saves.push(request.value as TilingSettings);
      return { revision: "r2" };
    },
  });
  return { saves, calls, recording };
}

function Parts() {
  const draft = useState<WorkspaceLayerDraft | null>(null);
  const { platform } = useHost();
  const editor = useWorkspaceLayerEditor(useWorkspaceSnapshot(), draft);
  const [editing, setEditing] = useState(false);
  const manages = platform === "macos" || !!editor.snapshot?.status.capabilities?.management;
  return <>
    <WorkspaceMap editor={editor} leaders={[]} onEditKey={() => setEditing(true)} />
    {editor.snapshot && manages && <>
      <WorkspaceTree editor={editor} onEditKey={() => setEditing(true)} />
      <aside aria-label="Inspector"><WorkspaceInspector editor={editor} /></aside>
    </>}
    {editing && <WorkspaceKeyDialog editor={editor} onApplied={() => {}} onClose={() => setEditing(false)} />}
  </>;
}

function Editor({ platform }: { platform: Platform }) {
  return <HostContext.Provider value={{ platform, wayland: platform === "linux" }}><Parts /></HostContext.Provider>;
}

async function open(platform: Platform = "macos") {
  const view = render(<Editor platform={platform} />);
  await screen.findByRole("heading", { name: "Keyboard map" });
  return view;
}

const button = (name: string | RegExp) => screen.getByRole("button", { name });
const key = (name: RegExp) => within(screen.getByRole("group", { name: "Keys in this menu" })).getByLabelText(name, { selector: "button" });
const inspector = () => within(screen.getByRole("complementary", { name: "Inspector" }));
const save = (user: UserEvent) => user.click(button("Save Workspace shortcuts"));
const menuItem = (user: UserEvent, name: string | RegExp) => user.click(screen.getByRole("menuitem", { name }));
const does = async (user: UserEvent, group: string, action: string) => {
  await user.click(inspector().getByRole("button", { name: "Does" }));
  const picker = within(screen.getByRole("dialog", { name: "Choose an action" }));
  await user.click(picker.getByRole("tab", { name: group }));
  await user.click(picker.getByRole("button", { name: action }));
};

describe("Workspace shortcuts in Leader Cuts", () => {
  beforeEach(() => resetSettings({ autosave: false }));
  afterEach(() => {
    resetSettings();
    localStorage.clear();
  });

  it("records and saves an existing Workspace binding", async () => {
    const user = userEvent.setup();
    const { recording, saves } = backend();
    await open();
    expect(button("Last Workspace")).toBeVisible();
    expect(key(/^4, Switch to Mail/)).toHaveClass("ty-workspace");
    await user.click(key(/^4, Switch to Mail/));
    await user.click(inspector().getByRole("button", { name: /^Change shortcut/ }));
    fireEvent.keyDown(inspector().getByRole("button", { name: "Press keys…" }), { code: "Digit2", key: "™", altKey: true });
    await waitFor(() => expect(recording).toEqual(["workspace:true", "leader:true", "workspace:false", "leader:false"]));
    expect(key(/^2, Switch to Mail/)).toBeVisible();
    await waitFor(() => expect(inspector().getByRole("button", { name: /^Change shortcut/ })).toHaveFocus());
    await save(user);
    await waitFor(() => expect(saves[0]?.shortcuts?.direct).toEqual({
      "Alt+2": "workspace-switch Mail", "Alt+Shift+4": "workspace-send-and-follow Mail", "Super+8": "workspace-back",
    }));
  });

  it("records a shortcut after a mouse click where the web view leaves the button unfocused", async () => {
    onTestFinished(leaveClickedButtonsUnfocused());
    const user = userEvent.setup();
    const { recording } = backend();
    await open();
    await user.click(key(/^4, Switch to Mail/));
    await user.click(inspector().getByRole("button", { name: /^Change shortcut/ }));
    await waitFor(() => expect(recording).toEqual(["workspace:true", "leader:true"]));
    await user.keyboard("{Alt>}[Digit2]{/Alt}");
    expect(key(/^2, Switch to Mail/)).toBeVisible();
  });

  it("records the letter a German keyboard types on Linux, and says when a key can't be used", async () => {
    const user = userEvent.setup();
    const { saves } = backend(undefined, { management: true } as ManagementStatus["capabilities"]);
    await open("linux");
    await user.click(key(/^4, Switch to Mail/));
    await user.click(inspector().getByRole("button", { name: /^Change shortcut/ }));
    const listening = await inspector().findByRole("button", { name: "Press keys…" });
    fireEvent.keyDown(listening, { code: "Semicolon", key: "ö", altKey: true });
    expect(screen.getByText("Nimble can't use the ö key in a shortcut. Press another key.")).toBeVisible();
    fireEvent.keyDown(listening, { code: "KeyY", key: "z", altKey: true });
    expect(screen.queryByText(/^Nimble can't use/)).toBeNull();
    await save(user);
    await waitFor(() => expect(saves[0]?.shortcuts?.direct).toHaveProperty("Alt+Z", "workspace-switch Mail"));
  });

  it("takes a fresh press on Linux that WebKit marks as a repeat", async () => {
    const user = userEvent.setup();
    const { saves } = backend(undefined, { management: true } as ManagementStatus["capabilities"]);
    await open("linux");
    await user.click(key(/^4, Switch to Mail/));
    await user.click(inspector().getByRole("button", { name: /^Change shortcut/ }));
    fireEvent.keyDown(await inspector().findByRole("button", { name: "Press keys…" }), { code: "Digit2", key: "2", altKey: true, repeat: true });
    await save(user);
    await waitFor(() => expect(saves[0]?.shortcuts?.direct).toHaveProperty("Alt+2", "workspace-switch Mail"));
  });

  it("says when it couldn't pause shortcuts to record one", async () => {
    const user = userEvent.setup();
    backend(undefined, undefined, true);
    await open();
    await user.click(key(/^4, Switch to Mail/));
    await user.click(inspector().getByRole("button", { name: /^Change shortcut/ }));
    expect(await screen.findByText("Couldn't pause shortcuts for recording. Try again.")).toBeInTheDocument();
  });

  it("changes, turns off and resets the Workspace key", async () => {
    const user = userEvent.setup();
    const { saves } = backend();
    await open();
    const edit = async () => {
      await user.click(button("Workspace key"));
      return within(screen.getByRole("dialog", { name: "Edit Workspace key" }));
    };
    let dialog = await edit();
    await choose(user, dialog.getByRole("combobox", { name: "Workspace key" }), "Control (⌃)");
    await user.click(dialog.getByRole("button", { name: "Done" }));
    dialog = await edit();
    await choose(user, dialog.getByRole("combobox", { name: "Workspace key" }), "Disabled");
    await user.click(dialog.getByRole("button", { name: "Done" }));
    expect(screen.getByText(/The Workspace key is off/)).toBeVisible();
    await save(user);
    await waitFor(() => expect(saves[0]?.shortcuts).toMatchObject({
      direct: { "Control+4": "workspace-switch Mail", "Control+Shift+4": "workspace-send-and-follow Mail", "Super+8": "workspace-back" },
      workspaceLayer: { modifier: "Control", enabled: false },
    }));
    await user.click((await edit()).getByRole("button", { name: "Reset keys…" }));
    await user.click(within(screen.getByRole("dialog", { name: "Reset keys?" })).getByRole("button", { name: "Reset keys" }));
    expect(key(/^1, Switch to Mail/)).toBeVisible();
    expect(screen.queryByText(/The Workspace key is off/)).not.toBeInTheDocument();
  });

  it("resets keys, keeps added actions and undoes it", async () => {
    const user = userEvent.setup();
    const items = [{ type: "submenu" as const, key: "x", label: "Tools", items: [] }];
    const direct = { "Alt+4": "workspace-switch Mail", "Alt+G": "flatten" };
    const { saves } = backend(undefined, undefined, false, { tiling: { shortcuts: { direct, workspaceLayer: { enabled: true, modifier: "Alt", items } } } });
    render(<ToastProvider><Editor platform="macos" /></ToastProvider>);
    await user.click(await screen.findByRole("button", { name: "Workspace key" }));
    await user.click(button("Reset keys…"));
    const dialog = within(screen.getByRole("dialog", { name: "Reset keys?" }));
    expect(dialog.getByRole("list", { name: "Keys that move" })).toHaveTextContent("Tools");
    await user.click(dialog.getByRole("button", { name: "Reset keys" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(key(/^1, Switch to Mail/)).toBeVisible();
    expect(key(/^A, Menu, Tools/)).toBeVisible();
    expect(await screen.findByText("Keys reset. Save to keep them.")).toBeVisible();
    await user.click(screen.getByText("Undo", { selector: "button" }));
    expect(key(/^4, Switch to Mail/)).toBeVisible();
    await user.click(key(/^4, Switch to Mail/));
    await save(user);
    await waitFor(() => expect(saves).toHaveLength(1));
    expect(saves[0].shortcuts).toMatchObject({ direct, workspaceLayer: { modifier: "Alt", items } });
  });

  it("undoes a saved reset after leaving the page", async () => {
    resetSettings({ autosave: true });
    const user = userEvent.setup();
    const { saves } = backend();
    const Pages = () => {
      const [shown, setShown] = useState(true);
      return <ToastProvider><button type="button" onClick={() => setShown(false)}>Leave</button>{shown && <Editor platform="macos" />}</ToastProvider>;
    };
    render(<Pages />);
    await user.click(await screen.findByRole("button", { name: "Workspace key" }));
    await user.click(button("Reset keys…"));
    await user.click(within(screen.getByRole("dialog", { name: "Reset keys?" })).getByRole("button", { name: "Reset keys" }));
    await user.click(button("Leave"));
    await waitFor(() => expect(saves).toHaveLength(1));
    await user.click(await screen.findByText("Undo", { selector: "button" }));
    await waitFor(() => expect(saves).toHaveLength(2));
    expect(saves[1].shortcuts?.direct).toEqual({ "Alt+4": "workspace-switch Mail", "Alt+Shift+4": "workspace-send-and-follow Mail", "Super+8": "workspace-back" });
  });

  it("returns focus to Reset keys… after cancelling it", async () => {
    const user = userEvent.setup();
    backend();
    await open();
    await user.click(button("Workspace key"));
    await user.click(within(screen.getByRole("dialog", { name: "Edit Workspace key" })).getByRole("button", { name: "Reset keys…" }));
    await user.click(within(screen.getByRole("dialog", { name: "Reset keys?" })).getByRole("button", { name: "Cancel" }));
    expect(within(screen.getByRole("dialog", { name: "Edit Workspace key" })).getByRole("button", { name: "Reset keys…" })).toHaveFocus();
    await user.keyboard("{Enter}");
    await user.keyboard("{Escape}");
    expect(within(screen.getByRole("dialog", { name: "Edit Workspace key" })).getByRole("button", { name: "Reset keys…" })).toHaveFocus();
  });

  it("highlights the held keys on the map while the Workspace key is on", async () => {
    const user = userEvent.setup();
    backend();
    await open();
    const lit = () => [...document.querySelectorAll(".kk.leadk .kk-l")].map((cap) => cap.textContent);
    expect(lit()).toEqual(["⌥", "⌥"]);
    await user.click(screen.getByRole("radio", { name: /⇧/ }));
    expect(lit()).toEqual(["⇧", "⇧", "⌥", "⌥"]);
    await user.click(button("Workspace key"));
    await choose(user, screen.getByRole("combobox", { name: "Workspace key" }), "Disabled");
    await user.click(button("Done"));
    expect(lit()).toEqual([]);
  });

  it("changes what a Workspace key does, up to an ordinary action", async () => {
    const user = userEvent.setup();
    const { saves } = backend();
    await open();
    await user.click(key(/^4, Switch to Mail/));
    await does(user, "Workspaces", "Send window");
    expect(key(/^4, Send window to Mail$/)).toBeVisible();
    await choose(user, inspector().getByRole("combobox", { name: "Workspace" }), "Mail");
    await does(user, "Focus and move", "Focus left");
    expect(key(/^4, Focus left/)).toBeVisible();
    await does(user, "Benches", "Previous Bench");
    expect(key(/^4, Previous, Previous Bench/)).toBeVisible();
    await does(user, "Layout", "Even out sizes");
    expect(key(/^4, Even out sizes/)).toBeVisible();
    await does(user, "Benches", "Launch Bench");
    await does(user, "Benches", "Previous Bench");
    await save(user);
    await waitFor(() => expect(saves[0]?.shortcuts).toMatchObject({ workspaceLayer: { items: [{ key: "4", type: "bench" }] } }));
    expect(saves[0]?.shortcuts?.direct).not.toHaveProperty("Alt+4");
  });

  it("adds Workspace actions on free keys, including shifted ones that run a command", async () => {
    const user = userEvent.setup();
    const { saves } = backend();
    await open();
    await user.click(key(/^J, free/));
    await menuItem(user, "Workspace or window action");
    expect(key(/^J, Switch to Mail/)).toBeVisible();
    await user.click(screen.getByRole("radio", { name: /⇧/ }));
    await user.click(key(/^K, free/));
    expect(screen.queryByRole("menuitem", { name: "Open app" })).not.toBeInTheDocument();
    await menuItem(user, "Workspace or window action");
    await does(user, "Open or run", "Run shell command");
    expect(button("Save Workspace shortcuts")).toBeDisabled();
    expect(inspector().getByLabelText("Command")).toHaveAccessibleDescription("Enter a command to run.");
    await replaceText(user, inspector().getByLabelText("Command"), "date");
    expect(inspector().getByLabelText("Command")).not.toHaveAccessibleDescription();
    await save(user);
    await waitFor(() => expect(saves[0]?.shortcuts?.direct).toMatchObject({ "Alt+J": "workspace-switch Mail", "Alt+Shift+K": { run: "date" } }));
  });

  it("holds the warning while the snippet for a changed shortcut is being chosen", async () => {
    resetSettings({ autosave: true });
    const user = userEvent.setup();
    backend(undefined, undefined, false, {}, [{ name: "Email address", text: "me@example.com", apps: [] }]);
    await open();
    await user.click(key(/^4, Switch to Mail/));
    await does(user, "Open or run", "Paste a snippet");
    expect(await screen.findByRole("combobox", { name: "Find a snippet" })).toHaveFocus();
    expect(screen.queryByText(/^Not saved/)).toBeNull();
    await user.keyboard("{Escape}");
    expect(screen.getByText("Not saved. Choose a snippet for this key.")).toBeInTheDocument();
    await user.keyboard("{Enter}");
    await user.click(await screen.findByRole("option", { name: "Email address" }));
    expect(screen.queryByText(/^Not saved/)).toBeNull();
    expect(inspector().getByRole("textbox", { name: "Label" })).toHaveValue("Email address");
    expect(key(/^4, .*Email address/)).toBeVisible();
  });

  it("copies, pastes, cuts and deletes Workspace keys from the map", async () => {
    const user = userEvent.setup();
    backend();
    await open();
    await user.pointer({ keys: "[MouseRight]", target: key(/^4, Switch to Mail/) });
    await menuItem(user, /^Copy/);
    await user.pointer({ keys: "[MouseRight]", target: key(/^J, free/) });
    await menuItem(user, "Paste Switch to Mail");
    expect(key(/^J, Switch to Mail/)).toBeVisible();
    await user.pointer({ keys: "[MouseRight]", target: key(/^4, Switch to Mail/) });
    await menuItem(user, /^Delete/);
    expect(key(/^4, free/)).toBeVisible();
    await user.pointer({ keys: "[MouseRight]", target: key(/^J, Switch to Mail/) });
    await menuItem(user, /^Cut/);
    expect(key(/^J, free/)).toBeVisible();
    await user.keyboard("{Meta>}v{/Meta}");
    expect(key(/^A, Switch to Mail/)).toBeVisible();
    await user.click(button("Discard changes"));
    expect(key(/^4, Switch to Mail/)).toBeVisible();
  });

  it("pastes a key copied in a leader after a Workspace key was copied", async () => {
    const user = userEvent.setup();
    const { saves } = backend();
    const leader = renderHook(() => useKeyClipboard());
    await open();
    await user.pointer({ keys: "[MouseRight]", target: key(/^4, Switch to Mail/) });
    await menuItem(user, /^Copy/);
    act(() => leader.result.current[1]({ type: "bench", key: "p", label: "Last Bench", run: "back" }));
    await user.click(key(/^T, free/));
    await menuItem(user, "Paste Last Bench");
    await save(user);
    await waitFor(() => expect(saves[0]?.shortcuts?.workspaceLayer?.items).toMatchObject([{ key: "t", type: "bench", label: "Last Bench" }]));
    act(() => leader.result.current[1](null));
  });

  it("asks before deleting a Workspace shortcut in the inspector and puts focus on the freed key after any delete", async () => {
    const user = userEvent.setup();
    backend();
    await open();
    await user.click(key(/^4, Switch to Mail/));
    await user.click(inspector().getByRole("button", { name: "Delete…" }));
    expect(key(/^4, Switch to Mail/)).toBeVisible();
    expect(inspector().getByRole("button", { name: "Keep" })).toHaveFocus();
    await user.click(inspector().getByRole("button", { name: "Keep" }));
    expect(inspector().getByRole("button", { name: "Delete…" })).toHaveFocus();
    await user.click(inspector().getByRole("button", { name: "Delete…" }));
    await user.click(inspector().getByRole("button", { name: "Delete" }));
    expect(key(/^4, free/)).toHaveFocus();
    await user.click(key(/^T, free/));
    await menuItem(user, "Previous Bench");
    await user.click(inspector().getByRole("button", { name: "Delete…" }));
    await user.click(inspector().getByRole("button", { name: "Delete" }));
    expect(key(/^T, free/)).toHaveFocus();
  });

  it("follows the open menu when it moves into another menu, and adds the next action there", async () => {
    const menu = (key: string, items: MenuItem[] = []): MenuItem => ({ type: "submenu", key, label: `Menu ${key}`, items });
    backend(undefined, undefined, false, { tiling: { shortcuts: { workspaceLayer: { items: [menu("a", [menu("f")]), menu("b")] } } } });
    const { result } = renderHook(() => useWorkspaceLayerEditor(useWorkspaceSnapshot(), useState<WorkspaceLayerDraft | null>(null)), {
      wrapper: ({ children }) => <HostContext.Provider value={{ platform: "macos", wayland: false }}>{children}</HostContext.Provider>,
    });
    await waitFor(() => expect(result.current.snapshot).not.toBeNull());
    act(() => result.current.goTo(["a"]));
    act(() => result.current.moveItem(["a"], { menu: ["b"], index: 0 }));
    expect(result.current.path).toEqual(["b", "a"]);
    act(() => result.current.addItem("n", "folder"));
    expect(itemsAt(result.current.layer.items, ["b", "a"])?.map(({ key }) => key)).toEqual(["f", "n"]);
    act(() => result.current.moveItem(["b", "a"], { menu: [], index: 0 }));
    expect(result.current.path).toEqual(["a"]);
    expect(result.current.itemPath).toEqual(["a", "n"]);
    act(() => result.current.discard());
    act(() => result.current.goTo(["a", "f"]));
    act(() => result.current.removeItem(["a", "f"]));
    expect(result.current.path).toEqual(["a"]);
  });

  it("drags a Workspace key to another key and refuses a leader's key", async () => {
    backend();
    await open();
    const original = document.elementFromPoint;
    const drag = (from: RegExp, to: RegExp) => {
      const target = key(to);
      document.elementFromPoint = () => target;
      fireEvent.pointerDown(key(from), { isPrimary: true, pointerId: 1, button: 0, clientX: 0, clientY: 0 });
      fireEvent.pointerMove(window, { pointerId: 1, clientX: 40, clientY: 0 });
      fireEvent.pointerUp(window, { pointerId: 1, clientX: 40, clientY: 0 });
    };
    try {
      drag(/^4, Switch to Mail/, /^J, free/);
      expect(key(/^J, Switch to Mail/)).toBeVisible();
      drag(/^J, Switch to Mail/, /^L, free/);
      expect(screen.getByRole("alert")).toHaveTextContent("Launcher");
      expect(key(/^J, Switch to Mail/)).toBeVisible();
    } finally {
      document.elementFromPoint = original;
    }
  });

  it("adds ordinary Leader Cuts actions and menus, and refuses an occupied key", async () => {
    const user = userEvent.setup();
    const { saves } = backend();
    await open();
    await user.click(key(/^L, free/));
    await menuItem(user, "Open website");
    expect(screen.getByRole("alert")).toHaveTextContent("Launcher");
    await user.click(key(/^T, free/));
    await menuItem(user, "Previous Bench");
    await replaceText(user, inspector().getByLabelText("Label"), "Last Bench");
    expect(key(/^T,.*Last Bench/)).toBeVisible();
    await user.click(key(/^M, free/));
    await menuItem(user, "Open menu");
    await user.click(inspector().getByRole("button", { name: /Open menu/ }));
    await user.click(key(/^4, free/));
    expect(screen.queryByRole("menuitem", { name: "Workspace or window action" })).not.toBeInTheDocument();
    await menuItem(user, "Reapply Bench");
    await user.pointer({ keys: "[MouseRight]", target: key(/^4, .*Reapply Bench/) });
    await user.keyboard("{Backspace}");
    expect(key(/^4, .*Reapply Bench/)).toBeVisible();
    await user.keyboard("{Escape}");
    await user.keyboard("{Backspace}");
    expect(key(/^4, Switch to Mail/)).toBeVisible();
    await user.click(key(/^M, Menu/));
    await does(user, "Open or run", "Open website");
    expect(inspector().getByRole("alert")).toHaveTextContent("Changing what this menu does deletes everything in it.");
    await user.click(inspector().getByRole("button", { name: "Keep" }));
    expect(key(/^M, Menu/)).toBeVisible();
    await save(user);
    await waitFor(() => expect(saves[0]?.shortcuts?.workspaceLayer?.items).toMatchObject([
      { key: "t", type: "bench", label: "Last Bench", run: "back" }, { key: "m", type: "submenu", items: [{ key: "4", run: "reapply" }] },
    ]));
  });

  it("saves by itself with autosave on, and straight away when the page closes", async () => {
    const user = userEvent.setup();
    const { saves } = backend();
    resetSettings();
    const view = await open();
    await user.click(key(/^4, Switch to Mail/));
    await does(user, "Workspaces", "Last Workspace");
    expect(screen.queryByRole("button", { name: "Save Workspace shortcuts" })).not.toBeInTheDocument();
    expect(saves).toHaveLength(0);
    view.unmount();
    await waitFor(() => expect(saves[0]?.shortcuts?.direct).toMatchObject({ "Alt+4": "workspace-back" }));
  });

  it("saves after a pause and keeps a failed edit until it is discarded", async () => {
    const user = userEvent.setup();
    const { saves } = backend("The configuration changed outside Nimble.");
    resetSettings();
    await open();
    await user.click(key(/^4, Switch to Mail/));
    await does(user, "Workspaces", "Last Workspace");
    expect(await screen.findByRole("alert", {}, { timeout: 3000 })).toHaveTextContent("changed outside Nimble");
    expect(saves).toHaveLength(0);
    expect(key(/^4, Last Workspace/)).toBeVisible();
    await user.click(button("Discard changes"));
    expect(key(/^4, Switch to Mail/)).toBeVisible();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("does not offer live Workspace bindings on an unsupported desktop", async () => {
    const { calls } = backend();
    render(<Editor platform="linux" />);
    expect(await screen.findByText(/Workspace shortcuts work where Nimble manages windows/)).toBeVisible();
    expect(screen.queryByRole("heading", { name: "Keyboard map" })).not.toBeInTheDocument();
    expect(calls.every((call) => (call.payload as { request: { kind: string } }).request.kind === "load")).toBe(true);
  });

  it.each(["windows", "linux"] as const)("edits Workspace shortcuts on %s where Nimble manages windows", async (platform) => {
    const user = userEvent.setup();
    backend(undefined, { management: true, automation: true });
    render(<Editor platform={platform} />);
    expect(await screen.findByRole("heading", { name: "Keyboard map" })).toBeVisible();
    await user.click(key(/^4, Switch to Mail/));
    expect(inspector().getByRole("button", { name: "Does" })).toBeVisible();
  });

  it.each(["windows", "linux"] as const)("offers only the actions a Workspace shortcut runs on %s", async (platform) => {
    const user = userEvent.setup();
    backend(undefined, { management: true, automation: true });
    const leader = renderHook(() => useKeyClipboard());
    act(() => leader.result.current[1]({ type: "bench", key: "p", label: "Last Bench", run: "back" }));
    await open(platform);
    await user.click(key(/^T, free/));
    expect(screen.getAllByRole("menuitem").map((item) => item.textContent)).toEqual(["Workspace or window action", "Cancel"]);
    await menuItem(user, "Workspace or window action");
    await user.click(inspector().getByRole("button", { name: "Does" }));
    expect(screen.queryByRole("tab", { name: "Benches" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("tab", { name: "Open or run" }));
    expect(screen.getByRole("button", { name: "Run shell command" })).toBeVisible();
    expect(screen.queryByRole("button", { name: "Open website" })).not.toBeInTheDocument();
    act(() => leader.result.current[1](null));
  });

  it.each([["windows", "Win"], ["linux", "Super"]] as const)("names the Workspace keys as %s labels them", async (platform, meta) => {
    const user = userEvent.setup();
    backend(undefined, { management: true, automation: true });
    render(<Editor platform={platform} />);
    await user.click(await screen.findByRole("button", { name: "Workspace key" }));
    const dialog = within(screen.getByRole("dialog", { name: "Edit Workspace key" }));
    expect(dialog.getByText("Hold Alt and press a key to switch Workspaces or run an action. Hold Alt+Shift for a second set of keys.")).toBeVisible();
    expect(dialog.getByText(/^Puts window, Workspace, display/)).toBeVisible();
    await user.click(dialog.getByRole("combobox", { name: "Workspace key" }));
    expect(screen.getAllByRole("option").map((option) => option.textContent)).toEqual(["Disabled", "Alt", "Ctrl", meta]);
    await user.keyboard("{Escape}");
    await user.click(dialog.getByRole("button", { name: "Reset keys…" }));
    expect(within(screen.getByRole("dialog", { name: "Reset keys?" })).getByText("Vim · Alt")).toBeVisible();
  });
});

describe("Shift keys on the Workspace shortcuts map", () => {
  beforeEach(() => resetSettings({ autosave: false }));
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
    resetSettings();
    localStorage.clear();
  });

  const mapShift = (name: "Shift" | "Right Shift" = "Shift") => key(new RegExp(`^${name}, show the Shift keys`));
  const wait = (ms: number) => act(() => vi.advanceTimersByTime(ms));
  const expectSet = (set: "primary" | "shift") => {
    const shift = set === "shift";
    const [primaryOption, shiftOption] = within(screen.getByRole("radiogroup", { name: "Show Workspace shortcuts" })).getAllByRole("radio");
    expect(primaryOption).toHaveAttribute("aria-checked", String(!shift));
    expect(shiftOption).toHaveAttribute("aria-checked", String(shift));
    expect(mapShift()).toHaveAttribute("aria-pressed", String(shift));
    expect(mapShift("Right Shift")).toHaveAttribute("aria-pressed", String(shift));
    expect(key(shift ? /^4, Send window to Mail and follow/ : /^4, Switch to Mail/)).toBeVisible();
  };
  const stopClock = () => {
    vi.useFakeTimers();
    vi.stubGlobal("jest", { advanceTimersByTime: (ms: number) => vi.advanceTimersByTime(ms) });
  };
  const ready = async (changes?: Partial<WorkspaceSnapshot>) => {
    const { saves } = backend(undefined, undefined, false, changes);
    const view = await open();
    stopClock();
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
    const press = async (code = "ShiftLeft") => {
      await user.keyboard(`[${code}>]`);
      wait(SHIFT_HOLD_MS);
    };
    return { user, press, letGo: (code = "ShiftLeft") => user.keyboard(`[/${code}]`), saves, view };
  };

  it.each([
    ["macos", "Control (⌃)", ["⌥ Option", "⌥⇧ with Shift"], ["⌃ Control", "⌃⇧ with Shift"]],
    ["windows", "Ctrl", ["Alt", "Alt + Shift"], ["Ctrl", "Ctrl + Shift"]],
    ["linux", "Ctrl", ["Alt", "Alt + Shift"], ["Ctrl", "Ctrl + Shift"]],
  ] as const)("names both sets after the Workspace key on %s", async (platform, control, before, after) => {
    const user = userEvent.setup();
    backend(undefined, { management: true, automation: true });
    render(<Editor platform={platform} />);
    await screen.findByRole("heading", { name: "Keyboard map" });
    const names = () => within(screen.getByRole("radiogroup", { name: "Show Workspace shortcuts" })).getAllByRole("radio").map((option) => option.textContent);
    expect(names()).toEqual(before);
    await user.click(button("Workspace key"));
    await choose(user, screen.getByRole("combobox", { name: "Workspace key" }), control);
    await user.click(button("Done"));
    expect(names()).toEqual(after);
  });

  it.each(["Shift", "Right Shift"] as const)("changes the set and stays when %s on the map is clicked", async (name) => {
    const { user } = await ready();
    expect(screen.getByText(/Click Shift on the map, or hold Shift, to see the Shift keys/)).toBeVisible();
    await user.click(key(/^4, Switch to Mail/));
    await user.click(mapShift(name));
    expectSet("shift");
    expect(inspector().getByText("Pick a key")).toBeVisible();
    await user.click(mapShift(name));
    expectSet("primary");
  });

  it("works the on-screen Shift key with Enter and Space", async () => {
    const { user } = await ready();
    act(() => mapShift().focus());
    await user.keyboard("{Enter}");
    expectSet("shift");
    expect(mapShift()).toHaveFocus();
    await user.keyboard(" ");
    expectSet("primary");
  });

  it("stays on the set chosen with the switch", async () => {
    const { user, press, letGo } = await ready();
    await user.click(screen.getByRole("radio", { name: "⌥⇧ with Shift" }));
    expectSet("shift");
    await press();
    await letGo();
    expectSet("shift");
    await user.click(screen.getByRole("radio", { name: "⌥ Option" }));
    expectSet("primary");
    await press();
    await user.click(screen.getByRole("radio", { name: "⌥⇧ with Shift" }));
    await letGo();
    expectSet("shift");
  });

  it.each(["ShiftLeft", "ShiftRight"])("shows the Shift keys while %s is held, and keeps the picked key and unsaved changes", async (code) => {
    const { user, press, letGo } = await ready();
    await user.click(key(/^4, Switch to Mail/));
    await does(user, "Workspaces", "Last Workspace");
    act(() => key(/^4, Last Workspace/).focus());
    await press(code);
    expect(key(/^4, Send window to Mail and follow/)).not.toHaveAttribute("aria-pressed");
    expect(key(/^4, Send window to Mail and follow/)).toHaveFocus();
    expect(inspector().getByRole("button", { name: "Does" })).toHaveTextContent("Last Workspace");
    await letGo(code);
    expect(key(/^4, Last Workspace/)).toHaveAttribute("aria-pressed", "true");
    expect(key(/^4, Last Workspace/)).toHaveFocus();
    expect(inspector().getByRole("button", { name: "Does" })).toHaveTextContent("Last Workspace");
    expect(button("Save Workspace shortcuts")).toBeEnabled();
  });

  it("keeps focus and refuses new keys while the configuration has a problem", async () => {
    const { user, press, letGo } = await ready({ problem: "The configuration can't be read.", tiling: { shortcuts: { direct: { "Alt+4": "workspace-switch Mail" } } } });
    act(() => key(/^4, Switch to Mail/).focus());
    await press();
    expect(key(/^4, free/)).toHaveFocus();
    expect(key(/^4, free/)).toHaveAttribute("aria-disabled", "true");
    expect(key(/^4, free/)).not.toHaveProperty("disabled", true);
    await letGo();
    expect(key(/^4, Switch to Mail/)).toHaveFocus();
    await user.click(key(/^J, free/));
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    act(() => key(/^J, free/).focus());
    await user.keyboard("{Enter}");
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
  });

  it("adds to the Shift keys when Enter picks a free key while Shift is held", async () => {
    const { user, press, letGo, saves } = await ready();
    act(() => key(/^K, free/).focus());
    await press();
    await user.keyboard("{Enter}");
    await letGo();
    expectSet("shift");
    await menuItem(user, "Workspace or window action");
    await save(user);
    await waitFor(() => expect(saves[0]?.shortcuts?.direct).toHaveProperty("Alt+Shift+K", "workspace-switch Mail"));
    expect(saves[0]?.shortcuts?.direct).not.toHaveProperty("Alt+K");
  });

  it("stays on the Shift keys when Enter picks an assigned key while Shift is held", async () => {
    const { user, press, letGo } = await ready();
    act(() => key(/^4, Switch to Mail/).focus());
    await press();
    await user.keyboard("{Enter}");
    await letGo();
    expectSet("shift");
    expect(key(/^4, Send window to Mail and follow/)).toHaveAttribute("aria-pressed", "true");
  });

  it("waits before showing the Shift keys, and another key cancels it", async () => {
    backend();
    await open();
    vi.useFakeTimers();
    const shift = { key: "Shift", code: "ShiftLeft", shiftKey: true };
    const release = { ...shift, shiftKey: false };
    fireEvent.keyDown(document.body, shift);
    wait(SHIFT_HOLD_MS - 1);
    expectSet("primary");
    wait(1);
    expectSet("shift");
    fireEvent.keyUp(document.body, release);
    expectSet("primary");

    fireEvent.keyDown(document.body, shift);
    wait(SHIFT_HOLD_MS - 1);
    fireEvent.keyDown(document.body, { key: "Tab", code: "Tab", shiftKey: true });
    wait(1000);
    expectSet("primary");
    fireEvent.keyUp(document.body, release);

    fireEvent.keyDown(document.body, shift);
    fireEvent.keyUp(document.body, release);
    wait(1000);
    expectSet("primary");
  });

  it.each([["AltLeft", "ShiftLeft"], ["ShiftLeft", "AltLeft"]])("shows the Shift keys when the Workspace key is held too, pressing %s first", async (first, second) => {
    const { user, letGo } = await ready();
    await user.keyboard(`[${first}>][${second}>]`);
    wait(SHIFT_HOLD_MS);
    expectSet("shift");
    await letGo();
    expectSet("primary");
  });

  it("keeps showing the Shift keys until both Shift keys are let go", async () => {
    const { user, press, letGo } = await ready();
    await press("ShiftLeft");
    await user.keyboard("[ShiftRight>]");
    await letGo("ShiftLeft");
    expectSet("shift");
    await letGo("ShiftRight");
    expectSet("primary");
  });

  it("returns to the earlier set when the window loses focus", async () => {
    const { press, letGo } = await ready();
    await press();
    expectSet("shift");
    fireEvent.blur(window);
    expectSet("primary");
    await letGo();
    expectSet("primary");
  });

  it("drops a pending change when the window loses focus", async () => {
    backend();
    await open();
    vi.useFakeTimers();
    fireEvent.keyDown(document.body, { key: "Shift", code: "ShiftLeft", shiftKey: true });
    fireEvent.blur(window);
    wait(1000);
    expectSet("primary");
  });

  it("returns to the earlier set when the key was let go out of sight", async () => {
    const { press } = await ready();
    await press();
    expectSet("shift");
    fireEvent.pointerMove(window, { shiftKey: false });
    expectSet("primary");
  });

  it("moves focus backwards with Shift+Tab, also while the Shift keys show", async () => {
    const { user, press, letGo } = await ready();
    act(() => key(/^4, Switch to Mail/).focus());
    await user.keyboard("{Shift>}{Tab}{/Shift}");
    wait(1000);
    expect(key(/^3, free/)).toHaveFocus();
    expectSet("primary");
    await press();
    expectSet("shift");
    await user.keyboard("{Tab}");
    expect(key(/^2, free/)).toHaveFocus();
    await letGo();
    expectSet("primary");
    expect(key(/^2, free/)).toHaveFocus();
  });

  it("keeps focus on a key the chosen keyboard doesn't have", async () => {
    const { saves, user, press, letGo } = await ready();
    expect(saves).toHaveLength(0);
    await user.click(key(/^Page Down, free/));
    await menuItem(user, "Workspace or window action");
    await user.click(button(/^Keyboard/));
    await user.click(screen.getByRole("menuitemradio", { name: /^60%/ }));
    act(() => key(/^Page Down, Switch to Mail/).focus());
    await press();
    expect(key(/^Page Down, free/)).toHaveFocus();
    await letGo();
    expect(key(/^Page Down, Switch to Mail/)).toHaveFocus();
  });

  it("stays on the Shift keys when a key is clicked while Shift is held", async () => {
    const { user, press, letGo } = await ready();
    await press();
    await user.click(key(/^4, Send window to Mail and follow/));
    await letGo();
    expectSet("shift");
    expect(key(/^4, Send window to Mail and follow/)).toHaveAttribute("aria-pressed", "true");
    await user.click(mapShift());
    await press();
    await user.click(key(/^K, free/));
    await letGo();
    expectSet("shift");
    await menuItem(user, "Workspace or window action");
    expect(key(/^K, Switch to Mail/)).toBeVisible();
  });

  it("stays on the Shift keys when an on-screen Shift key is clicked while Shift is held", async () => {
    const { user, press, letGo } = await ready();
    await user.click(key(/^4, Switch to Mail/));
    await press();
    await user.click(mapShift());
    expectSet("shift");
    expect(inspector().getByText("Pick a key")).toBeVisible();
    await letGo();
    expectSet("shift");
  });

  it("changes the picked action, not the Shift key, from its details while Shift is held", async () => {
    const { user, press, letGo, saves } = await ready();
    await user.click(key(/^T, free/));
    await menuItem(user, "Previous Bench");
    await press();
    expectSet("shift");
    await user.click(inspector().getByRole("button", { name: "Does" }));
    expectSet("primary");
    const picker = within(screen.getByRole("dialog", { name: "Choose an action" }));
    await user.click(picker.getByRole("tab", { name: "Layout" }));
    await user.click(picker.getByRole("button", { name: "Even out sizes" }));
    await letGo();
    expect(key(/^T, Even out sizes/)).toBeVisible();
    await save(user);
    await waitFor(() => expect(saves[0]?.shortcuts?.direct).toHaveProperty("Alt+T", "balance"));
    expect(saves[0]?.shortcuts?.direct).not.toHaveProperty("Alt+Shift+T");
  });

  describe("ignores held Shift", () => {
    it("in a field", async () => {
      const { user, press } = await ready();
      await user.click(key(/^T, free/));
      await menuItem(user, "Previous Bench");
      await user.click(inspector().getByLabelText("Label"));
      await press();
      expectSet("primary");
    });

    it("while a shortcut is recorded, but not once recording stops", async () => {
      const { user, press, letGo } = await ready();
      await user.click(key(/^4, Switch to Mail/));
      await user.click(inspector().getByRole("button", { name: /^Change shortcut/ }));
      await press();
      expectSet("primary");
      await letGo();
      await user.keyboard("{Escape}");
      await press();
      expectSet("shift");
    });

    it("with a dialog open", async () => {
      const { user, press } = await ready();
      await user.click(button("Workspace key"));
      await press();
      expectSet("primary");
    });

    it("with a key's menu open", async () => {
      const { user, press, letGo } = await ready();
      await user.click(key(/^J, free/));
      await press();
      expectSet("primary");
      expect(screen.getByRole("menu", { name: "Add on j" })).toBeVisible();
      await letGo();
      await user.keyboard("{Escape}");
      await user.pointer({ keys: "[MouseRight]", target: key(/^4, Switch to Mail/) });
      await press();
      expectSet("primary");
      expect(screen.getByRole("menu", { name: "Key 4" })).toBeVisible();
    });

    it("inside a submenu, where the on-screen Shift keys are off", async () => {
      const { user, press } = await ready();
      await user.click(key(/^M, free/));
      await menuItem(user, "Open menu");
      await user.click(inspector().getByRole("button", { name: /Open menu/ }));
      await press();
      expect(screen.getByRole("radio", { name: "⌥ Option" })).toBeChecked();
      expect(key(/^Shift, not used in menus/)).toBeDisabled();
      expect(key(/^Right Shift, not used in menus/)).toBeDisabled();
      expect(screen.queryByText(/hold Shift, to see the Shift keys/)).not.toBeInTheDocument();
    });

    it("while a key is dragged", async () => {
      const { press } = await ready();
      fireEvent.pointerDown(key(/^4, Switch to Mail/), { isPrimary: true, pointerId: 1, button: 0, clientX: 0, clientY: 0 });
      fireEvent.pointerMove(window, { pointerId: 1, clientX: 40, clientY: 0 });
      await press();
      expectSet("primary");
      fireEvent.pointerUp(window, { pointerId: 1, clientX: 40, clientY: 0 });
    });
  });
});
