import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { choose } from "../test/choose";
import userEvent, { type UserEvent } from "@testing-library/user-event";
import { replaceText } from "../test/replaceText";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { OLD_HYPRLAND, SWAY } from "../test/compositors";
import { HostContext } from "../app/platform";
import { ToastProvider } from "../app/toasts";
import type { Platform } from "../runtime/types";
import { mockCommands } from "../test/mockCommands";
import type { HyperConfig } from "../leader/types";
import { tileLater, tilesLater } from "../onboarding/dismissed";
import { planStyle, applyStyle, NO_LAYOUT, type StyleChoice, type StyleContext } from "./keyStyles";
import WorkspacesPage from "./WorkspacesPage";
import type { HookResult, ManagementStatus, NamedWorkspace, WorkspaceSnapshot } from "./api";
import type { TilingSettings } from "./tiling";
import { SAVE_AFTER_MS } from "./SetupControls";

const row = (name: string): NamedWorkspace => ({ name, color: null, displays: [], keys: [], benches: [], commands: [], enter: [], leave: [] });
const hisense = { id: "H-1", name: "HISENSE", primary: true, workArea: { x: 0, y: 0, width: 3840, height: 2160 } };
const builtIn = { id: "B-1", name: "Built-in", primary: false, builtIn: true, workArea: { x: 0, y: 0, width: 1512, height: 945 } };

function backend({ tiling = null, status = {}, problem = null, saveError = null, reorderWait, saveWait, hookWait, manageError }: {
  tiling?: TilingSettings | null;
  status?: Partial<ManagementStatus>;
  problem?: string | null;
  saveError?: string | null;
  reorderWait?: Promise<void>;
  saveWait?: Promise<void>;
  hookWait?: Promise<void>;
  manageError?: string;
} = {}) {
  let value: WorkspaceSnapshot = {
    folder: "/test/nimble", revision: "r1", upgraded: false, upgradeError: null, problem, notice: null, benches: [],
    workspaces: [row("Code"), row("Web"), row("Mail")], overlay: "OpenWhispr", tiling,
    leaderKeys: [{ name: "Main", key: "Control+Alt+Space" }],
    status: { ownership: "manager", enabled: true, permission: true, workspaceMode: "focus", displays: [hisense, builtIn], ...status },
  };
  let revision = 1;
  const saves: TilingSettings[] = [];
  const hypers: HyperConfig[] = [];
  let hyper: HyperConfig = { enabled: false, key: "rightOption", quickPress: "escape", includeShift: false, secureInput: true };
  const manages: string[] = [];
  const hookRuns = vi.fn((): HookResult => ({ at: Date.now(), ok: false, code: 127, message: "sh: statusbr: command not found" }));
  const calls = mockCommands({
    live_workspace_request: async ({ request }) => {
      switch (request.kind) {
        case "load": return value;
        case "status": return value.status;
        case "edit": {
          expect(request.basedOn).toBe(value.revision);
          const { edit } = request;
          if (edit.kind === "overlay") value = { ...value, overlay: edit.app };
          if (edit.kind === "reorder") {
            await reorderWait;
            const workspaces = [...value.workspaces];
            const from = workspaces.findIndex((workspace) => workspace.name === edit.name);
            workspaces.splice(edit.position, 0, workspaces.splice(from, 1)[0]);
            value = { ...value, workspaces };
          }
          value = { ...value, revision: `r${++revision}` };
          return value;
        }
        case "manage":
          if (manageError) throw manageError;
          value = { ...value, status: { ...value.status, paused: request.action === "pause",
            ...(request.action === "enable" && { enabled: true, ownership: "manager" as const }), ...(request.action === "disable" && { enabled: false, ownership: "disabled" as const }) } };
          manages.push(JSON.stringify(request.action));
          return value;
        case "runHook": {
          const result = hookRuns();
          await hookWait;
          return result;
        }
        case "recordKeys": return null;
      }
    },
    leader_request: ({ request }) => {
      if (request.kind === "status") return { error: null, suggestions: [], nativeInput: true, portal: { state: "notUsed" }, hyper: { supported: true, active: false, error: null, ...hyper } };
      if (request.kind !== "setHyper") throw new Error(`Unexpected ${request.kind}`);
      const { enabled, key, quickPress, includeShift, secureInput } = request;
      hyper = { enabled, key, quickPress, includeShift, secureInput };
      hypers.push(hyper);
      return { supported: true, active: enabled, error: null, ...hyper };
    },
    runtime_request: async ({ request }) => {
      if (request.kind === "permissions") return { accessibility: "allowed", inputMonitoring: "allowed" };
      if (request.kind === "keyLayout") return { ...NO_LAYOUT, recorded: { KeyY: "KeyZ", Semicolon: null } };
      if (request.kind !== "saveNamespace") throw new Error(`Unexpected ${request.kind}`);
      if (saveError) throw saveError;
      expect(request.basedOn).toBe(value.revision);
      saves.push(request.value as TilingSettings);
      await saveWait;
      value = { ...value, tiling: request.value as TilingSettings, revision: `r${++revision}` };
      return { revision: value.revision };
    },
  });
  return { calls, saves, manages, hypers, hookRuns, snapshot: () => value };
}

function page(platform: Platform = "macos", wayland = false) {
  return render(<HostContext.Provider value={{ platform, wayland }}><WorkspacesPage /></HostContext.Provider>);
}

const menu = async () => within(await screen.findByRole("navigation", { name: "Workspaces page" }));

async function open(user: UserEvent, setup: RegExp) {
  await user.click((await menu()).getByRole("button", { name: setup }));
}

const key = (name: string) => screen.getByLabelText(new RegExp(`^${name}:`), { selector: "button" });

const STYLE_CONTEXT: StyleContext = { platform: "macos", layout: NO_LAYOUT, portal: false, workspaces: ["Code", "Web", "Mail"], leaderKeys: [] };
const styled = (choice: StyleChoice, layout?: TilingSettings["layout"]): TilingSettings => ({ ...applyStyle(null, planStyle(choice, STYLE_CONTEXT)), ...(layout && { layout }) });
const VIM: StyleChoice = { style: "vim", modifier: "Alt" };

async function changeStyle(user: UserEvent) {
  render(<HostContext.Provider value={{ platform: "macos", wayland: false }}><ToastProvider><WorkspacesPage /></ToastProvider></HostContext.Provider>);
  await open(user, /^Keys/);
  await user.click(screen.getByText("Change key style…", { selector: "button" }));
  return within(await screen.findByRole("dialog", { name: "Change key style" }));
}

describe("changing key style on Keys", () => {
  beforeEach(() => localStorage.clear());

  it("turns tiling off for Snap keys, keeps the Workspaces, and turns it back on with Undo", async () => {
    const user = userEvent.setup();
    const before = styled(VIM);
    const { saves, manages, snapshot } = backend({ tiling: before });
    tileLater(true);
    const dialog = await changeStyle(user);
    await user.click(dialog.getByRole("radio", { name: /^Snap keys/ }));
    expect(dialog.getByText("This style turns off tiling. Your Workspaces are kept for later.")).toBeVisible();
    expect(dialog.getByText(/^Tiles → Off/)).toBeVisible();
    await user.click(dialog.getByText("Apply key style", { selector: "button" }));
    await waitFor(() => expect(manages).toEqual(['"disable"']));
    expect(tilesLater()).toBe(false);
    expect(saves[0].shortcuts?.direct).toMatchObject({ "Control+Alt+ArrowLeft": "snap left" });
    expect(Object.values(saves[0].shortcuts?.direct ?? {})).not.toContain("focus left");
    expect(snapshot().workspaces.map(({ name }) => name)).toEqual(["Code", "Web", "Mail"]);
    expect(await screen.findByText(/^Snap keys · .* · Tiling off$/, {}, { timeout: 4000 })).toBeVisible();
    await user.click(await screen.findByText("Undo", { selector: "button" }));
    await waitFor(() => expect(manages).toEqual(['"disable"', '"enable"']));
    expect(saves[1].shortcuts?.direct).toEqual(before.shortcuts?.direct);
    expect(await screen.findByText("Vim · Option ⌥ · Tiles layout", {}, { timeout: 4000 })).toBeVisible();
  });

  it("changes the layout to Scrolling with its keys, and puts both back with Undo", async () => {
    const user = userEvent.setup();
    const { saves, manages } = backend({ tiling: styled(VIM, "accordion") });
    const dialog = await changeStyle(user);
    await user.click(dialog.getByRole("radio", { name: /^Scrolling/ }));
    expect(dialog.getByText(/^Accordion → Scrolling/)).toBeVisible();
    await user.click(dialog.getByText("Apply key style", { selector: "button" }));
    await waitFor(() => expect(saves).toHaveLength(1));
    expect(saves[0].layout).toBe("scrolling");
    expect(saves[0].shortcuts?.direct).toMatchObject({ "Alt+BracketLeft": "column take-in" });
    await user.click(await screen.findByText("Undo", { selector: "button" }));
    await waitFor(() => expect(saves).toHaveLength(2));
    expect(saves[1].layout).toBe("accordion");
    expect(manages).toEqual([]);
  });

  it.each([["split", "Split"], ["main-and-stack", "Main and stack"], ["float", "Float"]] as const)("names the %s layout it changes from", async (layout, name) => {
    const user = userEvent.setup();
    backend({ tiling: styled(VIM, layout) });
    const dialog = await changeStyle(user);
    await user.click(dialog.getByRole("radio", { name: /^Scrolling/ }));
    expect(dialog.getByText(new RegExp(`^${name} → Scrolling`))).toBeVisible();
  });

  it("leaves the Scrolling layout when another style is chosen", async () => {
    const user = userEvent.setup();
    const { saves } = backend({ tiling: styled({ style: "scrolling", modifier: "Alt" }, "scrolling") });
    const dialog = await changeStyle(user);
    await user.click(dialog.getByRole("radio", { name: /^Vim/ }));
    expect(dialog.getByText(/^Scrolling → Tiles/)).toBeVisible();
    await user.click(dialog.getByText("Apply key style", { selector: "button" }));
    await waitFor(() => expect(saves).toHaveLength(1));
    expect(saves[0].layout).toBe("tiles");
  });

  it("turns Hyper on with the key already chosen and puts it back with Undo", async () => {
    const user = userEvent.setup();
    const { saves, hypers } = backend({ tiling: styled(VIM) });
    const dialog = await changeStyle(user);
    await choose(user, dialog.getByRole("combobox", { name: "Modifier" }), "Hyper");
    await user.click(dialog.getByText("Apply key style", { selector: "button" }));
    await waitFor(() => expect(hypers).toEqual([{ enabled: true, key: "rightOption", quickPress: "escape", includeShift: false, secureInput: true }]));
    await user.click(await screen.findByText("Undo", { selector: "button" }));
    await waitFor(() => expect(hypers).toHaveLength(2));
    expect(hypers[1]).toEqual({ enabled: false, key: "rightOption", quickPress: "escape", includeShift: false, secureInput: true });
    expect(saves).toHaveLength(2);
  });

  it("asks about a clash in service mode and shows where the user's key moves once the new one is chosen", async () => {
    const user = userEvent.setup();
    const tiling = styled(VIM);
    const { saves } = backend({ tiling: { ...tiling, shortcuts: { ...tiling.shortcuts, service: { ...tiling.shortcuts?.service, H: "toggle-float", X: "toggle-fullscreen" } } } });
    const dialog = await changeStyle(user);
    await user.click(dialog.getByRole("radio", { name: /^Vim/ }));
    const who = within(dialog.getByRole("radiogroup", { name: "Who gets service mode H" }));
    expect(who.getByRole("radio", { name: "Keep mine" })).toBeChecked();
    expect(dialog.queryByText(/moves to/)).not.toBeInTheDocument();
    await user.click(who.getByRole("radio", { name: "Use Join group left" }));
    expect(dialog.getByText(/moves to/)).toBeVisible();
    await user.click(dialog.getByText("Apply key style", { selector: "button" }));
    await waitFor(() => expect(saves).toHaveLength(1));
    const service = saves[0].shortcuts?.service ?? {};
    expect(service).toMatchObject({ H: "join left", X: "toggle-fullscreen" });
    expect(Object.values(service)).toContain("toggle-float");
  });

  it("forgets the wish to tile later when window management is turned off by hand", async () => {
    const user = userEvent.setup();
    const { manages } = backend();
    tileLater(true);
    page();
    await menu();
    await user.click(screen.getByRole("button", { name: "More window management actions" }));
    await user.click(await screen.findByRole("menuitem", { name: "Turn off" }));
    await waitFor(() => expect(manages).toEqual(['"disable"']));
    await waitFor(() => expect(tilesLater()).toBe(false));
  });
});

describe("resetting keys on Keys", () => {
  beforeEach(() => localStorage.clear());

  const changed = (): TilingSettings => {
    const tiling = styled(VIM);
    return { ...tiling, layout: "accordion", shortcuts: { ...tiling.shortcuts, direct: { ...tiling.shortcuts?.direct, "Alt+H": { run: "echo hi" }, "Alt+G": "flatten" } } };
  };
  const openReset = async (user: UserEvent) => {
    render(<HostContext.Provider value={{ platform: "macos", wayland: false }}><ToastProvider><WorkspacesPage /></ToastProvider></HostContext.Provider>);
    await open(user, /^Keys/);
    await user.click(screen.getByText("Reset keys…", { selector: "button" }));
    return within(await screen.findByRole("dialog", { name: "Reset keys?" }));
  };

  it("shows what moves, puts the defaults back, and undoes it", async () => {
    const user = userEvent.setup();
    const before = changed();
    const { saves } = backend({ tiling: before });
    const dialog = await openReset(user);
    expect(dialog.getByText("Vim · Option ⌥")).toBeVisible();
    expect(dialog.getByRole("list", { name: "Keys that move" })).toHaveTextContent("Run echo hi");
    await user.click(dialog.getByRole("button", { name: "Reset keys" }));
    await waitFor(() => expect(saves).toHaveLength(1));
    const direct = saves[0].shortcuts?.direct ?? {};
    expect(direct["Alt+H"]).toBe("focus left");
    expect(direct).not.toHaveProperty("Alt+G");
    expect(Object.values(direct)).toContainEqual({ run: "echo hi" });
    expect(saves[0].layout).toBe("accordion");
    expect(screen.queryByRole("dialog", { name: "Reset keys?" })).not.toBeInTheDocument();
    await user.click(await screen.findByText("Undo", { selector: "button" }));
    await waitFor(() => expect(saves).toHaveLength(2));
    expect(saves[1].shortcuts?.direct).toEqual(before.shortcuts?.direct);
  });

  it("changes nothing when cancelled, and says why a reset could not be saved", async () => {
    const user = userEvent.setup();
    const { saves } = backend({ tiling: changed(), saveError: "disk is full" });
    const dialog = await openReset(user);
    await user.click(dialog.getByRole("button", { name: "Reset keys" }));
    expect(await dialog.findByRole("alert")).toHaveTextContent("disk is full");
    await user.click(dialog.getByRole("button", { name: "Cancel" }));
    expect(screen.queryByRole("dialog", { name: "Reset keys?" })).not.toBeInTheDocument();
    expect(saves).toHaveLength(0);
  });
});

describe("Keys", () => {
  beforeEach(() => localStorage.clear());

  it("offers a key for every layout action", async () => {
    const user = userEvent.setup();
    backend();
    page();
    await open(user, /^Keys/);
    for (const name of ["Split", "Main and stack", "Rotate split", "Make main", "More in main", "Fewer in main", "Close window"]) {
      expect(screen.getByLabelText(new RegExp(`^${name}:`), { selector: "button" })).toBeInTheDocument();
    }
  });

  it("changes the key style, keeps the user's own key on a clash, and undoes it", async () => {
    const user = userEvent.setup();
    const before: TilingSettings = { shortcuts: { direct: { "Alt+J": "toggle-float" } } };
    const { saves } = backend({ tiling: before });
    render(<HostContext.Provider value={{ platform: "macos", wayland: false }}><ToastProvider><WorkspacesPage /></ToastProvider></HostContext.Provider>);
    await open(user, /^Keys/);
    await user.click(screen.getByText("Change key style…", { selector: "button" }));
    const dialog = within(await screen.findByRole("dialog", { name: "Change key style" }));
    expect(dialog.getByRole("radio", { name: "Keep mine" })).toBeChecked();
    await user.click(dialog.getByText("Apply key style", { selector: "button" }));
    await waitFor(() => expect(saves).toHaveLength(1));
    expect(saves[0].shortcuts?.direct).toMatchObject({ "Alt+J": "toggle-float", "Alt+L": "focus right" });
    await user.click(await screen.findByText("Undo", { selector: "button" }));
    await waitFor(() => expect(saves).toHaveLength(2));
    expect(saves[1].shortcuts?.direct).toEqual(before.shortcuts?.direct);
  });

  it.each([
    ["key style", async (user: UserEvent) => {
      await user.click(screen.getByText("Change key style…", { selector: "button" }));
      await user.click(within(await screen.findByRole("dialog", { name: "Change key style" })).getByText("Apply key style", { selector: "button" }));
    }],
    ["key reset", async (user: UserEvent) => {
      await user.click(screen.getByText("Reset keys…", { selector: "button" }));
      await user.click(within(await screen.findByRole("dialog")).getByText("Reset keys", { selector: "button" }));
    }],
  ])("keeps the keys changed after a %s when it is undone", async (_, apply) => {
    const user = userEvent.setup();
    const { saves } = backend({ tiling: { shortcuts: { direct: { "Alt+J": "toggle-float", "Alt+Shift+Y": "close-others" } } } });
    render(<HostContext.Provider value={{ platform: "macos", wayland: false }}><ToastProvider><WorkspacesPage /></ToastProvider></HostContext.Provider>);
    await open(user, /^Keys/);
    await apply(user);
    await waitFor(() => expect(saves).toHaveLength(1));
    await waitFor(() => expect(key("Flatten the layout")).toBeEnabled());
    await user.click(key("Flatten the layout"));
    fireEvent.keyDown(key("Flatten the layout"), { key: "F9", code: "F9", ctrlKey: true, altKey: true });
    await waitFor(() => expect(saves).toHaveLength(2));
    await user.click(key("Focus right"));
    fireEvent.keyDown(key("Focus right"), { key: "F8", code: "F8", ctrlKey: true, altKey: true });
    await waitFor(() => expect(saves).toHaveLength(3));
    await user.click(await screen.findByText("Undo", { selector: "button" }));
    await waitFor(() => expect(saves).toHaveLength(4));
    expect(saves[3].shortcuts?.direct).toEqual({ "Alt+J": "toggle-float", "Alt+Shift+Y": "close-others", "Control+Alt+F9": "flatten", "Control+Alt+F8": "focus right" });
    expect(saves[3].shortcuts?.service).toEqual({});
  });

  it("gives a clashing key to the style and moves the user's action to a free key", async () => {
    const user = userEvent.setup();
    const { saves } = backend({ tiling: { shortcuts: { direct: { "Alt+J": "close-others" } } } });
    page();
    await open(user, /^Keys/);
    await user.click(screen.getByText("Change key style…", { selector: "button" }));
    const dialog = within(await screen.findByRole("dialog", { name: "Change key style" }));
    await user.click(dialog.getByRole("radio", { name: /^Use / }));
    await user.click(dialog.getByText("Apply key style", { selector: "button" }));
    await waitFor(() => expect(saves).toHaveLength(1));
    const direct = saves[0].shortcuts?.direct ?? {};
    expect(direct["Alt+J"]).toBe("focus down");
    expect(Object.values(direct)).toContain("close-others");
  });

  it("asks before clearing a single Workspace key, naming only Workspace keys", async () => {
    const user = userEvent.setup();
    const { saves } = backend({ tiling: { shortcuts: { direct: { "Alt+1": "workspace-switch Code", "Alt+H": "focus left" } } } });
    page();
    await open(user, /^Keys/);
    await user.click(screen.getByRole("button", { name: "Clear Workspace keys…" }));
    expect(screen.getByText("Remove 1 Workspace key? Window keys stay.")).toBeVisible();
    expect(screen.getByRole("button", { name: "Keep" })).toHaveFocus();
    await user.click(screen.getByRole("button", { name: "Keep" }));
    expect(screen.getByRole("button", { name: "Clear Workspace keys…" })).toHaveFocus();
    await user.click(screen.getByRole("button", { name: "Clear Workspace keys…" }));
    expect(screen.queryByRole("button", { name: "Clear all keys" })).toBeNull();
    await user.click(screen.getByRole("button", { name: "Clear 1 key" }));
    await waitFor(() => expect(saves).toHaveLength(1));
    expect(saves[0].shortcuts?.direct).toEqual({ "Alt+H": "focus left" });
  });

  it("counts and clears every Workspace key, with Bring here and the send keys", async () => {
    const user = userEvent.setup();
    const { saves } = backend({ tiling: { shortcuts: { direct: {
      "Alt+1": "workspace-switch Code", "Alt+Control+1": "workspace-move-to-display here Code",
      "Alt+Shift+N": "workspace-send-next", "Alt+Shift+P": "workspace-send-previous", "Alt+H": "focus left",
    } } } });
    page();
    expect((await menu()).getByRole("button", { name: /^Keys/ })).toHaveTextContent("5 set");
    await open(user, /^Keys/);
    await user.click(screen.getByRole("button", { name: "Clear Workspace keys…" }));
    expect(screen.getByText("Remove all 4 Workspace keys? Window keys stay.")).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Clear 4 keys" }));
    await waitFor(() => expect(saves).toHaveLength(1));
    expect(saves[0].shortcuts?.direct).toEqual({ "Alt+H": "focus left" });
  });

  it.each(["workspace-send-next", "workspace-move-to-display here Code"])("can clear Workspace keys when only %s is set", async (command) => {
    const user = userEvent.setup();
    backend({ tiling: { shortcuts: { direct: { "Alt+Shift+N": command } } } });
    page();
    await open(user, /^Keys/);
    expect(screen.getByRole("button", { name: "Clear Workspace keys…" })).toBeEnabled();
  });

  it.each([["Windows", "windows", false], ["Linux with X11", "linux", false], ["Linux with Wayland", "linux", true]] as const)("sets keys that work on %s where the backend manages windows", async (_, platform, wayland) => {
    const user = userEvent.setup();
    backend({ status: { capabilities: { management: true, automation: true } } });
    page(platform, wayland);
    await open(user, /^Keys/);
    expect(screen.getByText(/These work anywhere while Nimble manages windows/)).toHaveTextContent("Esc cancels; Backspace clears.");
    expect(screen.getAllByText("Works with management off")).toHaveLength(2);
    expect(screen.queryByText(/Built in on macOS/)).toBeNull();
    expect(screen.queryByText(/If it has no shortcuts portal/) !== null).toBe(wayland);
    for (const name of ["Focus the Workspace bar", "Choose Workspace layout"]) {
      expect(screen.queryByText(name) !== null).toBe(platform === "linux" && !wayland);
    }
    expect(screen.getByText("Cycle Workspace layout")).toBeVisible();
  });

  it("keeps a Workspace bar key already set on Windows, so it can be cleared", async () => {
    const user = userEvent.setup();
    backend({ tiling: { shortcuts: { direct: { "Alt+B": "bar-focus" } } } });
    page("windows");
    await open(user, /^Keys/);
    expect(screen.getByText("Focus the Workspace bar")).toBeVisible();
    expect(screen.queryByText("Choose Workspace layout")).toBeNull();
  });

  it("keeps an old Alt+T Choose Workspace layout key on Windows, so it can be cleared", async () => {
    const user = userEvent.setup();
    backend({ tiling: { shortcuts: { direct: { "Alt+T": "choose-layout" } } } });
    page("windows");
    await open(user, /^Keys/);
    expect(key("Choose Workspace layout")).toHaveAccessibleName("Choose Workspace layout: Alt+T. Press to record a new key.");
  });

  it.each(["windows", "linux"] as const)("keeps an old Alt+T Tiles or Accordion key as it works on %s", async (platform) => {
    const user = userEvent.setup();
    const { saves } = backend({ tiling: { shortcuts: { direct: { "Alt+T": "toggle-layout" } } }, status: { capabilities: { management: true, automation: true } } });
    page(platform, false);
    await open(user, /^Keys/);
    expect(key("Tiles or Accordion")).toHaveAccessibleName("Tiles or Accordion: Alt+T. Press to record a new key.");
    expect(key("Cycle Workspace layout")).toHaveAccessibleName("Cycle Workspace layout: No key. Press to record a new key.");
    await user.click(key("Focus left"));
    fireEvent.keyDown(key("Focus left"), { key: "h", code: "KeyH", altKey: true });
    await waitFor(() => expect(saves).toHaveLength(1));
    expect(saves[0].shortcuts?.direct).toEqual({ "Alt+T": "toggle-layout", "Alt+H": "focus left" });
  });

  it.each(["windows", "linux"] as const)("keeps an old Alt+T Tiles or Accordion key when a Workspace gets number keys on %s", async (platform) => {
    const user = userEvent.setup();
    const { saves } = backend({ tiling: { shortcuts: { direct: { "Alt+T": "toggle-layout" } } }, status: { capabilities: { management: true, automation: true } } });
    page(platform, false);
    await user.click((await menu()).getByRole("button", { name: /^Code, Workspace/ }));
    await choose(user, screen.getByRole("combobox", { name: "Keys" }), /^Alt\+3 switches/);
    await waitFor(() => expect(saves).toHaveLength(1));
    expect(saves[0].shortcuts?.direct).toEqual({ "Alt+T": "toggle-layout", "Alt+3": "workspace-switch Code", "Alt+Shift+3": "workspace-send-and-follow Code" });
    await choose(user, screen.getByRole("combobox", { name: "Keys" }), "No number keys");
    await waitFor(() => expect(saves).toHaveLength(2));
    expect(saves[1].shortcuts?.direct).toEqual({ "Alt+T": "toggle-layout" });
  });

  it.each([["Tiles or Accordion", "toggle-layout"], ["Choose Workspace layout", "choose-layout"]])("gives ⌥T to %s on macOS when it is moved there", async (name, command) => {
    const user = userEvent.setup();
    const { saves } = backend();
    page();
    await open(user, /^Keys/);
    expect(key("Cycle Workspace layout")).toHaveAccessibleName("Cycle Workspace layout: ⌥T. Press to record a new key.");
    await user.click(key(name));
    fireEvent.keyDown(key(name), { key: "†", code: "KeyT", altKey: true });
    await user.click(await screen.findByRole("button", { name: "Use it here" }));
    await waitFor(() => expect(saves[0]?.shortcuts?.direct).toEqual({ "Alt+T": command }));
    await waitFor(() => expect(key(name)).toHaveAccessibleName(`${name}: ⌥T. Press to record a new key.`));
    expect(key("Cycle Workspace layout")).toHaveAccessibleName("Cycle Workspace layout: No key. Press to record a new key.");
  });

  it("refuses a Shift key that would stop a capital letter from typing", async () => {
    const user = userEvent.setup();
    const { saves } = backend();
    page();
    await open(user, /^Keys/);
    await user.click(key("Focus left"));
    fireEvent.keyDown(key("Focus left"), { key: "H", code: "KeyH", shiftKey: true });
    expect(await screen.findByRole("alert")).toHaveTextContent("Keys need a modifier, such as ⌥ or ⌃.");
    expect(saves).toHaveLength(0);
  });

  it("records, saves and reloads every Workspace's key pair", async () => {
    const user = userEvent.setup();
    const { saves, snapshot } = backend();
    const { unmount } = page();
    await open(user, /^Keys/);
    expect(screen.getByRole("heading", { name: "Keys" })).toBeVisible();
    expect(screen.getByText(/Esc cancels; Delete clears\./)).toBeVisible();
    await user.click(screen.getByText("Use the suggested keys…", { selector: "button" }));
    const dialog = screen.getByRole("dialog", { name: "Suggested keys" });
    expect(within(within(dialog).getByRole("region", { name: "Workspaces" })).getAllByRole("row")).toHaveLength(9);
    const windows = within(within(dialog).getByRole("region", { name: "Windows" }));
    expect(windows.getByRole("rowheader", { name: "Focus left" })).toBeVisible();
    expect(windows.getByRole("row", { name: /Keep the display awake/ })).toHaveTextContent("⌥C");
    await user.click(within(dialog).getByRole("button", { name: "Add 30 keys" }));
    await waitFor(() => expect(saves).toHaveLength(1));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(saves[0].shortcuts?.direct).toMatchObject({
      "Alt+1": "workspace-switch Code", "Alt+Shift+1": "workspace-send-and-follow Code",
      "Alt+2": "workspace-switch Web", "Alt+Shift+2": "workspace-send-and-follow Web",
      "Alt+3": "workspace-switch Mail", "Alt+Shift+3": "workspace-send-and-follow Mail",
      "Alt+Comma": "workspace-previous --no-wrap", "Alt+Period": "workspace-next --no-wrap", "Alt+Tab": "workspace-back",
      "Alt+H": "focus left", "Alt+Shift+L": "move right", "Alt+Slash": "toggle-layout", "Alt+Minus": "resize shrink",
      "Alt+C": "toggle-display-awake",
    });
    expect(Object.keys(saves[0].shortcuts?.direct ?? {})).toHaveLength(30);
    expect(await screen.findByLabelText("Keep the display awake: ⌥C. Press to record a new key.", { selector: "button" })).toBeVisible();
    expect(screen.getByLabelText(/^Show or hide Nimble: ⌥`\. Press/, { selector: "button" })).toBeVisible();
    expect(await screen.findByLabelText("Switch to Mail: ⌥3. Press to record a new key.", { selector: "button" })).toBeVisible();

    await user.click(key("Switch to Web"));
    fireEvent.keyDown(key("Switch to Web"), { key: "Alt", code: "AltLeft", altKey: true });
    expect(key("Switch to Web")).toHaveTextContent("⌥…");
    fireEvent.keyDown(key("Switch to Web"), { key: "w", code: "KeyW", altKey: true });
    await waitFor(() => expect(saves).toHaveLength(2));
    expect(saves[1].shortcuts?.direct?.["Alt+W"]).toBe("workspace-switch Web");
    expect(saves[1].shortcuts?.direct).not.toHaveProperty("Alt+2");
    unmount();
    expect(snapshot().tiling?.shortcuts?.direct?.["Alt+W"]).toBe("workspace-switch Web");
    page();
    await open(user, /^Keys/);
    expect(key("Switch to Web")).toHaveTextContent("⌥W");
    expect(key("Send window to Mail and follow")).toHaveTextContent("⌥⇧3");
    expect(key("Next Workspace")).toHaveTextContent("⌥.");
  });

  it("names a clash, moves the key only when asked and refuses reserved keys", async () => {
    const user = userEvent.setup();
    const { saves, calls } = backend({ tiling: { shortcuts: { direct: { "Alt+J": "focus left", "Alt+4": "workspace-switch Code" } } } });
    page();
    await open(user, /^Keys/);
    const code = key("Switch to Code");
    const recordKeys = () => calls.filter((call) => JSON.stringify(call.payload).includes("recordKeys")).map((call) => JSON.stringify(call.payload).includes('"recording":true'));
    await user.click(code);
    expect(recordKeys()).toEqual([true]);
    fireEvent.keyDown(code, { key: "j", code: "KeyJ", altKey: true });
    expect(screen.getByText("⌥J already focuses the window to the left.")).toBeVisible();
    await user.click(screen.getByText("Keep ⌥4", { selector: "button" }));
    expect(key("Switch to Code")).toHaveFocus();
    expect(saves).toHaveLength(0);
    expect(recordKeys().slice(-1)).toEqual([false]);

    await user.click(code);
    fireEvent.keyDown(code, { key: "j", code: "KeyJ", altKey: true });
    await user.click(screen.getByText("Use it here", { selector: "button" }));
    expect(key("Switch to Code")).toHaveFocus();
    await waitFor(() => expect(saves).toHaveLength(1));
    expect(saves[0].shortcuts?.direct).toEqual({ "Alt+J": "workspace-switch Code" });

    const web = key("Switch to Web");
    await user.click(web);
    fireEvent.keyDown(web, { key: "Tab", code: "Tab", metaKey: true });
    expect(screen.getByRole("alert")).toHaveTextContent("macOS keeps ⌘ Tab. Pick another.");
    await user.click(web);
    fireEvent.keyDown(web, { key: " ", code: "Space", ctrlKey: true, altKey: true });
    expect(screen.getByText(/The Main Leader Cut opens with this key/)).toBeVisible();
    await user.click(web);
    fireEvent.keyDown(web, { key: "Escape", code: "Escape" });
    expect(saves).toHaveLength(1);
    fireEvent.keyDown(await screen.findByLabelText(/^Switch to Code: ⌥J/, { selector: "button" }), { key: "Backspace", code: "Backspace" });
    await waitFor(() => expect(saves).toHaveLength(2));
    expect(saves[1].shortcuts?.direct).toEqual({});
  });

  it("stops listening before the manager takes its keys back, and lets go when it closes", async () => {
    const user = userEvent.setup();
    const { calls } = backend();
    const { unmount } = page();
    await open(user, /^Keys/);
    const recordKeys = () => calls.filter((call) => JSON.stringify(call.payload).includes("recordKeys")).map((call) => JSON.stringify(call.payload).includes('"recording":true'));
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      const timedUser = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
      const web = key("Switch to Web");
      await timedUser.click(web);
      act(() => vi.advanceTimersByTime(10_000));
      fireEvent.keyDown(web, { key: "Alt", code: "AltLeft", altKey: true });
      expect(recordKeys()).toEqual([true, true]);
      act(() => vi.advanceTimersByTime(10_000));
      expect(key("Switch to Web")).toHaveTextContent("⌥…");
      act(() => vi.advanceTimersByTime(4_000));
      expect(recordKeys()).toEqual([true, true, false]);
      expect(screen.getByText(/Stopped listening/)).toBeVisible();
      await timedUser.click(key("Switch to Web"));
      expect(recordKeys()).toEqual([true, true, false, true]);
    } finally {
      vi.useRealTimers();
    }
    unmount();
    expect(recordKeys()).toEqual([true, true, false, true, false]);
  });

  it("enables At the ends once Previous or Next has a key", async () => {
    const user = userEvent.setup();
    const { saves } = backend({ tiling: { shortcuts: { direct: { "Alt+B": "workspace-back" } } } });
    page();
    await open(user, /^Keys/);
    const wrap = screen.getByRole("radio", { name: "Wrap around" });
    expect(wrap).toBeDisabled();
    expect(screen.getByRole("radio", { name: "Stop" })).toBeDisabled();
    expect(screen.getByText("Set a Previous or Next key first. Leader Cuts keep their own setting.")).toBeVisible();
    await user.click(wrap);
    expect(saves).toHaveLength(0);

    const previous = key("Previous Workspace");
    await user.click(previous);
    fireEvent.keyDown(previous, { key: "p", code: "KeyP", altKey: true });
    await waitFor(() => expect(wrap).toBeEnabled());
    expect(saves[0].shortcuts?.direct?.["Alt+P"]).toBe("workspace-previous --no-wrap");
  });

  it("switches previous and next between stopping and wrapping, and shows an OS refusal", async () => {
    const user = userEvent.setup();
    const { saves } = backend({
      tiling: { shortcuts: { direct: { "Alt+Period": "workspace-next --no-wrap", "Alt+7": "workspace-switch Mail" } } },
      status: { shortcutError: "Cannot register alt+Digit7: HotKey already registered" },
    });
    page();
    await open(user, /^Keys/);
    expect(screen.getByText("Another app holds this key")).toBeVisible();
    expect(screen.getByText(/^Stop · ⌥\. on Mail does nothing/)).toBeVisible();
    await user.click(screen.getByRole("radio", { name: "Wrap around" }));
    await waitFor(() => expect(saves).toHaveLength(1));
    expect(saves[0].shortcuts?.direct?.["Alt+Period"]).toBe("workspace-next");
    expect(await screen.findByText(/^Wrap around · ⌥\. on Mail goes to Code/)).toBeVisible();
  });

  it("sets Same key again on every Switch to it key and binds Bring here", async () => {
    const user = userEvent.setup();
    const { saves } = backend({ tiling: { shortcuts: { direct: { "Alt+7": "workspace-switch Mail", "Alt+O": "workspace-swap-displays up" } } } });
    page();
    await open(user, /^Keys/);
    expect(screen.getByText(/^Stay · pressing the key/)).toBeVisible();
    await user.click(screen.getByRole("radio", { name: "Go back" }));
    await waitFor(() => expect(saves).toHaveLength(1));
    expect(saves[0].shortcuts?.direct?.["Alt+7"]).toBe("workspace-switch --toggle Mail");
    expect(await screen.findByText(/^Go back · pressing the key/)).toBeVisible();
    expect(key("Swap Workspaces with display above")).toHaveTextContent("⌥O");

    const bring = key("Bring Mail to the focused display");
    await user.click(bring);
    fireEvent.keyDown(bring, { key: "m", code: "KeyM", altKey: true });
    await waitFor(() => expect(saves).toHaveLength(2));
    expect(saves[1].shortcuts?.direct?.["Alt+M"]).toBe("workspace-move-to-display here Mail");
  });

  it("renumbers digit keys to the list order", async () => {
    const user = userEvent.setup();
    const { saves } = backend({ tiling: { shortcuts: { direct: { "Alt+3": "workspace-switch Code", "Alt+1": "workspace-switch Mail" } } } });
    page();
    await open(user, /^Keys/);
    await user.click(screen.getByRole("button", { name: "Match digit keys to the order" }));
    await waitFor(() => expect(saves).toHaveLength(1));
    expect(saves[0].shortcuts?.direct).toEqual({ "Alt+1": "workspace-switch Code", "Alt+3": "workspace-switch Mail" });
    await waitFor(() => expect(screen.queryByRole("button", { name: "Match digit keys to the order" })).toBeNull());
    expect(screen.getByRole("heading", { name: "Keys", level: 1 })).toHaveFocus();
  });

  it("records a key from anywhere in the window, as WebKit doesn't focus a clicked button", async () => {
    const user = userEvent.setup();
    const { saves } = backend();
    page();
    await open(user, /^Keys/);
    await user.click(key("Focus left"));
    expect(key("Focus left")).toHaveTextContent("Press keys…");
    fireEvent.keyDown(window, { key: "y", code: "KeyY", altKey: true });
    await waitFor(() => expect(saves).toHaveLength(1));
    expect(saves[0].shortcuts?.direct).toEqual({ "Alt+Y": "focus left" });
    expect(await screen.findByLabelText("Focus left: ⌥Y. Press to record a new key.", { selector: "button" })).toBeVisible();

    await user.click(key("Tiles or Accordion"));
    fireEvent.pointerDown(document.body);
    expect(key("Tiles or Accordion")).toHaveTextContent("—");
    fireEvent.keyDown(window, { key: "t", code: "KeyT", altKey: true });
    expect(saves).toHaveLength(1);
  });

  it("records the letter a German keyboard types on Linux, and says when a key can't be used", async () => {
    const user = userEvent.setup();
    const { calls, saves } = backend();
    page("linux");
    await open(user, /^Keys/);
    await user.click(key("Focus left"));
    await waitFor(() => expect(JSON.stringify(calls)).toContain('"keyLayout"'));
    fireEvent.keyDown(window, { key: "ö", code: "Semicolon", altKey: true });
    expect(await screen.findByText("Nimble can't use the ö key in a shortcut. Press another key.")).toBeVisible();
    expect(saves).toHaveLength(0);

    await user.click(key("Focus left"));
    fireEvent.keyDown(window, { key: "z", code: "KeyY", altKey: true });
    await waitFor(() => expect(saves).toHaveLength(1));
    expect(saves[0].shortcuts?.direct).toEqual({ "Alt+Z": "focus left" });
  });

  it("ignores the key held on Linux since recording started, and takes a fresh press that WebKit marks as a repeat", async () => {
    const user = userEvent.setup();
    const { saves } = backend();
    page("linux");
    await open(user, /^Keys/);
    key("Focus left").focus();
    await user.keyboard("{Enter>}");
    expect(key("Focus left")).toHaveTextContent("Press keys…");
    fireEvent.keyDown(window, { key: "Enter", code: "Enter" });
    expect(key("Focus left")).toHaveTextContent("Press keys…");
    expect(saves).toHaveLength(0);
    fireEvent.keyDown(window, { key: "j", code: "KeyJ", altKey: true, repeat: true });
    await waitFor(() => expect(saves).toHaveLength(1));
    expect(saves[0].shortcuts?.direct).toEqual({ "Alt+J": "focus left" });
  });

  it("says keys are kept for the computers that manage windows elsewhere", async () => {
    const user = userEvent.setup();
    backend({ status: { ownership: "unsupported" } });
    page("windows");
    await open(user, /^Keys/);
    expect(screen.getByText(/Saved here and used where Nimble manages windows/)).toBeVisible();
    expect(screen.getByText("Window management isn’t available here")).toBeVisible();
    expect(screen.getByText("Workspaces, keys, spacing and events set here are kept for computers where Nimble manages windows.")).toBeVisible();
    expect(screen.queryByText(/your Mac/)).toBeNull();
  });
});

describe("Spacing", () => {
  it("edits one default gap at a time with the same diagram as a display's gaps", async () => {
    const user = userEvent.setup();
    const { saves } = backend({ tiling: { inner: 8, outer: 10 } });
    page();
    await open(user, /^Layout and spacing/);
    const spacing = within(screen.getByRole("region", { name: "Spacing" }));
    expect(spacing.getByRole("group", { name: "Default gaps, in points" })).toBeVisible();
    const stacked = spacing.getByRole("spinbutton", { name: "Default Stacked" });
    expect(stacked).toHaveValue(8);
    await replaceText(user, stacked, "12");
    await user.keyboard("{Enter}");
    await waitFor(() => expect(saves).toHaveLength(1));
    expect(saves[0].inner).toEqual({ horizontal: 8, vertical: 12 });
    const top = spacing.getByRole("spinbutton", { name: "Default Top" });
    await replaceText(user, top, "");
    await user.tab();
    await waitFor(() => expect(saves).toHaveLength(2));
    expect(saves[1].outer).toBeUndefined();
    expect(top).toHaveAttribute("placeholder", "10");
  });

  it("configures Main and stack with a live preview of Auto on an ultrawide display", async () => {
    const user = userEvent.setup();
    const { saves } = backend({ tiling: { layout: "main-and-stack" } });
    page();
    await open(user, /^Layout and spacing/);
    await user.click(screen.getByRole("button", { name: "Configure Main and stack" }));
    const dialog = within(screen.getByRole("dialog", { name: "Main and stack" }));
    expect(dialog.getByRole("img", { name: /^HISENSE: Auto puts the main window on the left at 60%/ })).toBeVisible();
    await user.click(dialog.getByRole("radio", { name: "Ultrawide" }));
    expect(dialog.getByRole("img", { name: /^An ultrawide display: Auto puts the main window in the centre at 60%, with 3 windows in Tiles stack/ })).toBeVisible();
    expect(saves).toHaveLength(0);

    await user.click(within(dialog.getByRole("radiogroup", { name: "Main side" })).getByRole("radio", { name: "Right" }));
    await waitFor(() => expect(saves).toHaveLength(1));
    expect(saves[0].mainAndStack).toEqual({ side: "right" });
    expect(dialog.getByRole("img", { name: /The main window is on the right/ })).toBeVisible();
    await replaceText(user, dialog.getByRole("spinbutton", { name: "Main size" }), "95");
    await user.tab();
    await waitFor(() => expect(saves).toHaveLength(2));
    expect(saves[1].mainAndStack).toEqual({ side: "right", size: 80 });
    await user.click(within(dialog.getByRole("radiogroup", { name: "Stack" })).getByRole("radio", { name: "Accordion" }));
    await user.click(within(dialog.getByRole("radiogroup", { name: "New window" })).getByRole("radio", { name: "Main area" }));
    await waitFor(() => expect(saves).toHaveLength(4));
    expect(saves[3].mainAndStack).toEqual({ side: "right", size: 80, stack: "accordion", newWindow: "main" });
    expect(dialog.getByRole("img", { name: /in an Accordion stack/ })).toBeVisible();
  });

  it("previews Auto from the whole display when the Dock and menu bar leave a wide space", async () => {
    const user = userEvent.setup();
    const desktop = { ...hisense, workArea: { x: 0, y: 25, width: 1920, height: 955 }, bounds: { x: 0, y: 0, width: 1920, height: 1080 } };
    backend({ tiling: { layout: "main-and-stack" }, status: { displays: [desktop] } });
    page();
    await open(user, /^Layout and spacing/);
    await user.click(screen.getByRole("button", { name: "Configure Main and stack" }));
    expect(screen.getByRole("img", { name: /^HISENSE: Auto puts the main window on the left at 60%/ })).toBeVisible();
  });

  it("puts the saved main size back when a size out of range changes nothing", async () => {
    const user = userEvent.setup();
    const { saves } = backend({ tiling: { layout: "main-and-stack", mainAndStack: { size: 80 } } });
    page();
    await open(user, /^Layout and spacing/);
    await user.click(screen.getByRole("button", { name: "Configure Main and stack" }));
    const size = screen.getByRole("spinbutton", { name: "Main size" });
    await replaceText(user, size, "95");
    await user.tab();
    expect(size).toHaveValue(80);
    expect(saves).toHaveLength(0);
  });

  it("gives a display its own main side and size and takes them away", async () => {
    const user = userEvent.setup();
    const { saves } = backend({ tiling: { mainAndStack: { size: 70 }, displays: [{ id: hisense.id, layout: "main-and-stack" }] } });
    page();
    expect(await screen.findByRole("heading", { name: "HISENSE", level: 2 })).toBeVisible();
    const side = screen.getByRole("combobox", { name: "Main side on HISENSE" });
    expect(within(side).getByRole("option", { name: "Default (Auto)" })).toBeVisible();
    await user.selectOptions(side, "Top");
    await waitFor(() => expect(saves).toHaveLength(1));
    expect(saves[0].displays).toEqual([{ id: hisense.id, layout: "main-and-stack", mainAndStack: { side: "top" } }]);
    const size = screen.getByRole("spinbutton", { name: "Main size on HISENSE, percent" });
    expect(size).toHaveAttribute("placeholder", "70");
    await replaceText(user, size, "40");
    await user.tab();
    await waitFor(() => expect(saves).toHaveLength(2));
    expect(saves[1].displays).toEqual([{ id: hisense.id, layout: "main-and-stack", mainAndStack: { side: "top", size: 40 } }]);
    await user.selectOptions(side, "Default (Auto)");
    await replaceText(user, size, "");
    await user.tab();
    await waitFor(() => expect(saves).toHaveLength(4));
    expect(saves[3].displays).toEqual([{ id: hisense.id, layout: "main-and-stack" }]);
  });

  it("gives a display its own gaps and takes them away without touching its layout", async () => {
    const user = userEvent.setup();
    const { saves } = backend({ tiling: { inner: 11, displays: [{ id: hisense.id, layout: "accordion" }] } });
    page();
    expect(await screen.findByRole("heading", { name: "HISENSE", level: 2 })).toBeVisible();
    const toggle = screen.getByRole("switch", { name: "Own gaps for HISENSE" });
    expect(toggle).not.toBeChecked();
    const top = screen.getByRole("spinbutton", { name: "HISENSE Top" });
    expect(top).toHaveAttribute("placeholder", "10");
    await replaceText(user, top, "50");
    await user.tab();
    await waitFor(() => expect(saves).toHaveLength(1));
    expect(saves[0].displays).toEqual([{ id: hisense.id, layout: "accordion", outer: { top: 50 } }]);
    expect(toggle).toBeChecked();
    expect(screen.getByText("In points. The default is 11 between · 10 around the edge.")).toBeVisible();
    await replaceText(user, top, "");
    await user.tab();
    await waitFor(() => expect(saves).toHaveLength(2));
    expect(saves[1].displays).toEqual([{ id: hisense.id, layout: "accordion" }]);
    await user.click(toggle);
    await waitFor(() => expect(saves).toHaveLength(3));
    expect(saves[2].displays).toEqual([{ id: hisense.id, layout: "accordion", inner: { horizontal: 11 } }]);
    await user.click(toggle);
    await waitFor(() => expect(saves).toHaveLength(4));
    expect(saves[3].displays).toEqual([{ id: hisense.id, layout: "accordion" }]);
  });

  it("previews the bar reservation and macOS bottom space in Accordion, apart from the gaps", async () => {
    const user = userEvent.setup();
    const { saves } = backend({
      tiling: { outer: { top: 10, bottom: 8, left: 10, right: 10 } },
      status: { displays: [{ ...hisense, primary: false }, { ...builtIn, primary: true, systemBottomInset: 63,
        workArea: { x: -1512, y: 24, width: 1512, height: 945 },
        availableArea: { x: -1464, y: 32, width: 1464, height: 937 },
      }] },
    });
    page();
    await open(user, /^Layout and spacing/);
    expect(screen.getByText(/macOS reserves 63 pt below the usable area on Built-in/)).toBeVisible();
    expect(screen.getByText("Automatically hide and show the Dock")).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Configure Accordion" }));
    const preview = within(screen.getByRole("dialog", { name: "Accordion" })).getByRole("img", { name: /Built-in with gaps: Accordion.*Workspace bar space reserved\. macOS reserves 63 pt at the bottom/ });
    expect(within(preview).getByText("10 left")).toBeVisible();
    expect(within(preview).getByText("8 bottom")).toBeVisible();
    expect(preview.querySelector("svg")).toHaveAttribute("viewBox", "0 0 1512 1008");
    expect(saves).toHaveLength(0);
  });

  it("saves a value the stepper changed without leaving the field", async () => {
    const user = userEvent.setup();
    const { saves } = backend({ tiling: { outer: { top: 40, bottom: 16, left: 16, right: 16 } } });
    page();
    await open(user, /^Layout and spacing/);
    vi.useFakeTimers();
    try {
      const left = screen.getByLabelText("Left");
      fireEvent.change(left, { target: { value: "17" } });
      fireEvent.change(left, { target: { value: "18" } });
      act(() => vi.advanceTimersByTime(SAVE_AFTER_MS - 1));
      expect(saves).toHaveLength(0);
      act(() => vi.advanceTimersByTime(1));
    } finally {
      vi.useRealTimers();
    }
    await waitFor(() => expect(saves).toHaveLength(1));
    expect(saves[0].outer).toEqual({ top: 40, bottom: 16, left: 18, right: 16 });
    fireEvent.blur(screen.getByLabelText("Left"));
    expect(saves).toHaveLength(1);
  });

  it("brings Accordion's sample windows forward without saving", async () => {
    const user = userEvent.setup();
    const { saves } = backend({ tiling: { accordionPadding: 30, outer: 16 } });
    page();
    await open(user, /^Layout and spacing/);
    await user.click(screen.getByRole("button", { name: "Configure Accordion" }));
    const accordion = within(screen.getByRole("dialog", { name: "Accordion" }));
    expect(accordion.getByRole("img", { name: /Accordion, 30 offset, 16 top.*Window 2 in front/ })).toBeVisible();
    const samples = within(accordion.getByRole("radiogroup", { name: "Front sample window" }));
    await user.click(samples.getByRole("radio", { name: "Window 3" }));
    expect(samples.getByRole("radio", { name: "Window 3" })).toBeChecked();
    expect(accordion.getByRole("img", { name: /Window 3 in front/ })).toBeVisible();
    await user.click(accordion.getByRole("button", { name: "Done" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(saves).toHaveLength(0);
  });

  it("explains rejected numbers and clears the error when corrected", async () => {
    const user = userEvent.setup();
    const { saves } = backend();
    page();
    await open(user, /^Layout and spacing/);
    await user.click(screen.getByRole("button", { name: "Configure Accordion" }));
    const offset = screen.getByRole("spinbutton", { name: "Accordion offset" });
    await replaceText(user, offset, "12.5");
    await user.keyboard("{Enter}");
    expect(offset).toHaveAttribute("aria-invalid", "true");
    expect(offset).toHaveAccessibleDescription("Enter a whole number from 0 to 5000.");
    expect(saves).toHaveLength(0);

    await replaceText(user, offset, "5001");
    await user.tab();
    expect(screen.getByText("Enter a whole number from 0 to 5000.")).toBeVisible();
    expect(saves).toHaveLength(0);

    await replaceText(user, offset, "12");
    await user.tab();
    await waitFor(() => expect(saves[0]).toMatchObject({ accordionPadding: 12 }));
    expect(offset).not.toHaveAttribute("aria-invalid");
    expect(screen.queryByText("Enter a whole number from 0 to 5000.")).toBeNull();
  });

  it("edits each edge and is read-only while tiling.toml has a problem", async () => {
    const user = userEvent.setup();
    const { saves } = backend({ tiling: { outer: { top: 50, bottom: 10, left: 10, right: 10 } } });
    const { unmount } = page();
    await open(user, /^Layout and spacing/);
    const left = screen.getByRole("spinbutton", { name: "Default Left" });
    await replaceText(user, left, "4");
    await user.keyboard("{Enter}");
    await waitFor(() => expect(saves).toHaveLength(1));
    expect(saves[0].outer).toEqual({ top: 50, bottom: 10, left: 4, right: 10 });
    unmount();

    backend({ problem: "tiling.toml line 3 isn't valid." });
    page();
    await open(user, /^Layout and spacing/);
    expect(screen.getByRole("spinbutton", { name: "Default Top" })).toBeDisabled();
  });
});

describe("Events", () => {
  it("shows a different example for each empty Event command", async () => {
    const user = userEvent.setup();
    backend();
    page();
    await open(user, /^Events/);
    const workspace = within(screen.getByRole("region", { name: "When the focused Workspace changes" }));
    const focus = within(screen.getByRole("region", { name: "When another window takes focus" }));
    expect(workspace.getByRole("textbox", { name: "Command" })).toHaveAttribute("placeholder", "echo \"$NIMBLE_FOCUSED_WORKSPACE\" > /tmp/nimble-workspace");
    expect(focus.getByRole("textbox", { name: "Command" })).toHaveAttribute("placeholder", "echo \"$NIMBLE_FOCUSED_APP\" > /tmp/nimble-app");
  });

  it("saves a hook on Enter, inserts variables, runs it now and shows a failure", async () => {
    const user = userEvent.setup();
    const { saves, hookRuns, calls } = backend({
      tiling: { hooks: { focusChanged: "statusbr --trigger front_app_switched" } },
      status: { hooks: { focusChanged: { at: Date.now() - 2000, ok: false, code: 127, message: "sh: statusbr: command not found" } } },
    });
    page();
    await open(user, /^Events/);
    const focus = within(screen.getByRole("region", { name: "When another window takes focus" }));
    expect(focus.getByText(/Failed · exit 127/, { selector: ".ws-warn" })).toBeVisible();
    const output = focus.getByText("sh: statusbr: command not found");
    expect(output).toBeVisible();
    expect(output.closest(".notice")).toHaveClass("bad");

    const workspace = within(screen.getByRole("region", { name: "When the focused Workspace changes" }));
    expect(workspace.getByText("Not run yet")).toBeVisible();
    const command = workspace.getByRole("textbox", { name: "Command" });
    await replaceText(user, command, "statusbar --trigger nimble FOCUSED=");
    await user.click(workspace.getByRole("button", { name: "Insert $NIMBLE_FOCUSED_WORKSPACE" }));
    await act(() => new Promise<void>((resolve) => { requestAnimationFrame(() => resolve()); }));
    expect(command).toHaveValue("statusbar --trigger nimble FOCUSED=\"$NIMBLE_FOCUSED_WORKSPACE\"");
    command.focus();
    await user.keyboard("{Enter}");
    await waitFor(() => expect(saves).toHaveLength(1));
    expect(saves[0].hooks).toEqual({
      focusChanged: "statusbr --trigger front_app_switched",
      deskChanged: "statusbar --trigger nimble FOCUSED=\"$NIMBLE_FOCUSED_WORKSPACE\"",
    });

    const focused = within(screen.getByRole("region", { name: "When another window takes focus" }));
    const fix = focused.getByRole("textbox", { name: "Command" });
    await replaceText(user, fix, "statusbar --trigger front_app_switched");
    await user.click(focused.getByRole("button", { name: "Run now" }));
    await waitFor(() => expect(hookRuns).toHaveBeenCalledTimes(1));
    expect(saves).toHaveLength(2);
    expect(calls.find((call) => JSON.stringify(call.payload).includes("runHook"))?.payload).toMatchObject({ request: { hook: "focusChanged", saved: true } });
    expect(saves[1].hooks?.focusChanged).toBe("statusbar --trigger front_app_switched");

    await user.click(workspace.getByRole("button", { name: "Clear" }));
    await waitFor(() => expect(saves).toHaveLength(3));
    expect(saves[2].hooks).toEqual({ focusChanged: "statusbar --trigger front_app_switched" });

    expect(within(screen.getByRole("region", { name: "Workspace actions" })).getByText(/No Workspace runs actions yet/)).toBeVisible();
  });

  it("keeps Run now focusable while its command runs, and runs it once", async () => {
    const user = userEvent.setup();
    let finish = () => {};
    const { hookRuns } = backend({ tiling: { hooks: { focusChanged: "sleep 5" } }, hookWait: new Promise<void>((resolve) => { finish = resolve; }) });
    page();
    await open(user, /^Events/);
    const focus = within(screen.getByRole("region", { name: "When another window takes focus" }));
    await user.click(focus.getByRole("button", { name: "Run now" }));
    const running = await focus.findByRole("button", { name: "Running…" });
    expect(running).toBeEnabled();
    expect(running).toHaveAttribute("aria-disabled", "true");
    expect(running).toHaveFocus();
    await user.keyboard("{Enter}");
    finish();
    expect(await focus.findByRole("button", { name: "Run now" })).toHaveFocus();
    expect(hookRuns).toHaveBeenCalledTimes(1);
  });

  it("forgets a failure once its command is cleared", async () => {
    const user = userEvent.setup();
    backend({
      tiling: { hooks: { focusChanged: "statusbr" } },
      status: { hooks: { focusChanged: { at: Date.now() - 2000, ok: false, code: 127, message: "sh: statusbr: command not found" } } },
    });
    page();
    expect(await (await menu()).findByRole("button", { name: "Events, 1 failed" })).toBeVisible();
    await open(user, /^Events/);
    const focus = within(screen.getByRole("region", { name: "When another window takes focus" }));
    await user.click(focus.getByRole("button", { name: "Clear" }));
    await waitFor(() => expect(focus.queryByText("sh: statusbr: command not found")).toBeNull());
    expect((await menu()).queryByRole("button", { name: "Events, 1 failed" })).toBeNull();
  });

  it("keeps what is typed into a command while its last save finishes", async () => {
    const user = userEvent.setup();
    let finish = () => {};
    const { saves } = backend({ tiling: {}, saveWait: new Promise<void>((resolve) => { finish = resolve; }) });
    page();
    await open(user, /^Events/);
    const workspace = within(screen.getByRole("region", { name: "When the focused Workspace changes" }));
    const command = workspace.getByRole("textbox", { name: "Command" });
    await user.type(command, "echo one{Enter} && echo two");
    await waitFor(() => expect(saves).toHaveLength(1));
    await act(async () => { finish(); });
    expect(await screen.findByText("Configuration saved.")).toBeInTheDocument();
    expect(command).toHaveValue("echo one && echo two");
    await user.keyboard("{Enter}");
    await waitFor(() => expect(saves[1]?.hooks).toEqual({ deskChanged: "echo one && echo two" }));
  });

  it("clears a half-typed command without saving it first", async () => {
    const user = userEvent.setup();
    const { saves } = backend({ tiling: { hooks: { focusChanged: "echo hi" } } });
    page();
    await open(user, /^Events/);
    const focus = within(screen.getByRole("region", { name: "When another window takes focus" }));
    const command = focus.getByRole("textbox", { name: "Command" });
    await replaceText(user, command, "rm -r ");
    await user.click(focus.getByRole("button", { name: "Clear" }));
    await waitFor(() => expect(saves).toHaveLength(1));
    expect(saves[0].hooks).toEqual({});
    expect(command).toHaveValue("");
  });

  it("announces a new event result without reading out the time as it ticks", async () => {
    const user = userEvent.setup();
    backend({ tiling: { hooks: { focusChanged: "echo hi" } }, status: { hooks: { focusChanged: { at: Date.now() - 2000, ok: true, code: 0, message: "" } } } });
    page();
    await open(user, /^Events/);
    const focus = within(screen.getByRole("region", { name: "When another window takes focus" }));
    expect(focus.getByText(/Ran \d+ s ago · exit 0/)).toBeVisible();
    expect(focus.getByRole("status")).toHaveTextContent("Ran · exit 0");
    expect(focus.getByRole("status")).not.toHaveTextContent(/ago/);
  });

  it("runs only where Nimble manages windows", async () => {
    const user = userEvent.setup();
    backend({ tiling: { hooks: { focusChanged: "echo hi" } } });
    page("linux");
    await open(user, /^Events/);
    expect(screen.getByText(/Events run where Nimble manages windows/)).toBeVisible();
    expect(screen.getAllByRole("button", { name: "Run now" })[1]).toBeDisabled();
  });

  it.each(["windows", "linux"] as const)("runs events on %s where the backend manages windows", async (platform) => {
    const user = userEvent.setup();
    backend({ tiling: { hooks: { focusChanged: "echo hi" } }, status: { capabilities: { management: true, automation: true } } });
    page(platform);
    await open(user, /^Events/);
    expect(screen.getByText(/Run your own command when something changes/)).toBeVisible();
    expect(screen.getAllByRole("button", { name: "Run now" })[1]).toBeEnabled();
        const shell = platform === "windows" ? "cmd /C" : "sh -c";
    expect(screen.getByText(shell, { selector: "code" })).toBeVisible();
    expect(screen.getByText(platform === "windows" ? /the executable or AUMID of the focused app/ : /the desktop ID of the focused app/)).toBeVisible();
    const workspace = within(screen.getByRole("region", { name: "When the focused Workspace changes" }));
    const command = workspace.getByRole("textbox", { name: "Command" });
    await replaceText(user, command, "echo ");
    const variable = platform === "windows" ? "%NIMBLE_FOCUSED_WORKSPACE%" : "$NIMBLE_FOCUSED_WORKSPACE";
    await user.click(workspace.getByRole("button", { name: `Insert ${variable}` }));
    expect(command).toHaveValue(platform === "windows" ? "echo %NIMBLE_FOCUSED_WORKSPACE%" : "echo \"$NIMBLE_FOCUSED_WORKSPACE\"");
  });

  it("can't run hooks on Windows and shows a save that lost a race", async () => {
    const user = userEvent.setup();
    backend({ saveError: "tiling.toml changed on disk. Reload before saving." });
    page("windows");
    await open(user, /^Events/);
    expect(screen.getByText(/Commands saved here are kept for the computers that do/)).toBeVisible();
    const command = screen.getAllByRole("textbox", { name: "Command" })[0];
    await replaceText(user, command, "echo hi");
    const run = screen.getAllByRole("button", { name: "Run now" })[0];
    expect(run).toBeDisabled();
    expect(run).toHaveAccessibleDescription("Events run while Nimble manages windows");
    expect(screen.getAllByText("Events run while Nimble manages windows")[0]).toHaveClass("visually-hidden");
    await user.keyboard("{Enter}");
    expect(await screen.findByText(/changed on disk/)).toBeVisible();
    expect(screen.getByText("Changes not saved.")).toBeVisible();
  });
});

describe("Layout", () => {
  it("saves the default layout and the accordion offset", async () => {
    const user = userEvent.setup();
    const { saves } = backend();
    page();
    await open(user, /^Layout/);
    expect(screen.getByRole("heading", { name: "Default layout" })).toBeVisible();
    expect(screen.queryByRole("heading", { name: "Using layouts" })).toBeNull();
    expect(screen.queryByRole("heading", { name: "Floating windows" })).toBeNull();
    expect(screen.getByRole("radio", { name: "Zones" })).toBeEnabled();
    await user.click(screen.getByRole("radio", { name: /Accordion/ }));
    await waitFor(() => expect(saves).toHaveLength(1));
    expect(saves[0].layout).toBe("accordion");
    await user.click(screen.getByRole("radio", { name: "Scrolling" }));
    await waitFor(() => expect(saves).toHaveLength(2));
    expect(saves[1].layout).toBe("scrolling");
    await user.click(screen.getByRole("button", { name: "Configure Accordion" }));
    const offset = screen.getByRole("spinbutton", { name: "Accordion offset" });
    await replaceText(user, offset, "40");
    await user.tab();
    await waitFor(() => expect(saves).toHaveLength(3));
    expect(saves[2]).toMatchObject({ layout: "scrolling", accordionPadding: 40 });
  });

  it("moves past Zones with the arrow keys and opens the zone editor only when Zones is chosen", async () => {
    const user = userEvent.setup();
    const { saves } = backend({ tiling: { layout: "scrolling" } });
    page();
    await open(user, /^Layout/);
    act(() => screen.getByRole("radio", { name: "Scrolling" }).focus());
    await user.keyboard("{ArrowRight}");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.getByRole("radio", { name: "Zones" })).toHaveFocus();
    expect(screen.getByRole("radio", { name: "Scrolling" })).toBeChecked();
    await user.keyboard("{ArrowRight}");
    await waitFor(() => expect(saves.map(({ layout }) => layout)).toEqual(["float"]));
    await waitFor(() => expect(screen.getByRole("radio", { name: "Float" })).toBeChecked());
    act(() => screen.getByRole("radio", { name: "Float" }).focus());
    await user.keyboard("{ArrowLeft}");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.getByRole("radio", { name: "Zones" })).toHaveFocus();
  });

  it.each(["{Enter}", " ", "click"])("opens the zone editor from Zones with %j", async (how) => {
    const user = userEvent.setup();
    backend({ tiling: { layout: "scrolling" } });
    page();
    await open(user, /^Layout/);
    act(() => screen.getByRole("radio", { name: "Scrolling" }).focus());
    await user.keyboard("{ArrowRight}");
    if (how === "click") await user.click(screen.getByRole("radio", { name: "Zones" }));
    else await user.keyboard(how);
    expect(await screen.findByRole("dialog")).toBeVisible();
  });

  it("adds only the suggested window shortcuts", async () => {
    const user = userEvent.setup();
    const { saves, calls } = backend({ tiling: { shortcuts: { direct: { "Alt+1": "workspace-switch Code", "Alt+T": "toggle-layout" } } } });
    page();
    await open(user, /^Keys/);
    await user.click(screen.getByRole("button", { name: "Use the suggested window keys…" }));
    const dialog = within(screen.getByRole("dialog", { name: "Suggested window keys" }));
    expect(dialog.queryByRole("region", { name: "Workspaces" })).not.toBeInTheDocument();
    expect(dialog.getByRole("rowheader", { name: "Previous window" })).toBeVisible();
    expect(dialog.getByRole("rowheader", { name: "Next window" })).toBeVisible();
    await user.click(dialog.getByRole("button", { name: /^Add / }));
    await waitFor(() => expect(saves).toHaveLength(1));
    const direct = saves[0].shortcuts?.direct ?? {};
    expect(Object.values(direct).filter((command) => typeof command === "string" && command.startsWith("workspace-"))).toEqual(["workspace-switch Code"]);
    expect(direct).toMatchObject({ "Alt+1": "workspace-switch Code", "Alt+T": "toggle-layout", "Alt+BracketLeft": "previous", "Alt+BracketRight": "next" });
    expect(direct).not.toHaveProperty("Alt+Slash");
    expect(calls).toContainEqual({ cmd: "runtime_request", payload: { request: { kind: "saveNamespace", namespace: "tiling", value: saves[0], basedOn: "r1", checkLeaderRevision: true } } });
  });

  it("uses and deletes saved zone layouts in the zone editor, applying them only with Apply", async () => {
    const user = userEvent.setup();
    const halves = [{ id: "a", x: 0, y: 0, width: 5000, height: 10000 }, { id: "b", x: 5000, y: 0, width: 5000, height: 10000 }];
    const desk = { id: "desk", name: "Desk", zones: halves };
    const focus = { id: "focus", name: "Focus", zones: halves.slice(0, 1).map((zone) => ({ ...zone, width: 10000 })) };
    const spare = { id: "spare", name: "Spare", zones: halves };
    const { calls } = backend({ tiling: { zoneLayout: "desk", zoneLayouts: [desk, focus, spare] } });
    page();
    await open(user, /^Layout and spacing/);
    const zoneEdits = () => calls.flatMap((call) => {
      const request = (call.payload as { request?: { kind: string; edit?: { kind: string; update?: unknown } } }).request;
      return request?.kind === "edit" && request.edit?.kind === "zones" ? [request.edit.update] : [];
    });
    await user.click(screen.getByRole("button", { name: "Configure Zones" }));
    const editor = within(screen.getByRole("dialog"));
    expect(editor.getByRole("heading", { name: "Your layouts" })).toBeVisible();
    expect(editor.getByRole("button", { name: "Delete Desk" })).toBeDisabled();
    expect(editor.getByRole("button", { name: "Delete Desk" })).toHaveAccessibleDescription("Shown here");
    expect(editor.getByRole("button", { name: "Use Desk here" })).toBeDisabled();
    await user.click(editor.getByRole("button", { name: "Delete Spare" }));
    expect(editor.getByText("Deleted when you apply")).toBeVisible();
    await user.click(editor.getByRole("button", { name: "Keep Spare" }));
    expect(editor.getByRole("button", { name: "Delete Spare" })).toBeEnabled();
    await user.click(editor.getByRole("button", { name: "Delete Spare" }));
    await user.click(editor.getByRole("button", { name: "Use Focus here" }));
    expect(editor.getByRole("button", { name: "Delete Focus" })).toHaveAccessibleDescription("Shown here");
    expect(zoneEdits()).toEqual([]);
    await user.click(editor.getByRole("button", { name: "Apply" }));
    await waitFor(() => expect(zoneEdits()).toHaveLength(1));
    expect(zoneEdits()[0]).toMatchObject({
      layouts: [{ id: "spare", value: null }],
      levels: [{ workspace: null, display: null, settings: { zoneLayout: "focus" } }],
    });
  });

  it("deletes a saved zone layout with a toast that can undo it", async () => {
    const user = userEvent.setup();
    const focus = { id: "focus", name: "Focus", zones: [{ id: "a", x: 0, y: 0, width: 10000, height: 10000 }] };
    const { calls } = backend({ tiling: { zoneLayouts: [focus] } });
    render(<ToastProvider><WorkspacesPage /></ToastProvider>);
    await open(user, /^Layout and spacing/);
    await user.click(screen.getByRole("button", { name: "Configure Zones" }));
    await user.click(screen.getByRole("button", { name: "Delete Focus" }));
    await user.click(screen.getByRole("button", { name: "Apply" }));
    expect(await screen.findByText("Deleted Focus")).toBeVisible();
    expect(screen.queryByRole("dialog")).toBeNull();
    await user.click(screen.getAllByRole("button", { name: "Undo" }).slice(-1)[0]);
    expect(await screen.findByText("Zone changes undone")).toBeVisible();
    const zoneEdits = calls.filter((call) => JSON.stringify(call.payload).includes('"kind":"zones"'));
    expect(zoneEdits).toHaveLength(2);
  });

  it("discards zone editor changes on Cancel", async () => {
    const user = userEvent.setup();
    const focus = { id: "focus", name: "Focus", zones: [{ id: "a", x: 0, y: 0, width: 10000, height: 10000 }] };
    const { calls, saves } = backend({ tiling: { zoneLayouts: [focus] } });
    page();
    await open(user, /^Layout and spacing/);
    await user.click(screen.getByRole("button", { name: "Configure Zones" }));
    await user.click(screen.getByRole("button", { name: "Delete Focus" }));
    await choose(user, screen.getByRole("combobox", { name: "Hold while dragging" }), "Shift");
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(calls.filter((call) => JSON.stringify(call.payload).includes('"kind":"zones"'))).toEqual([]);
    expect(saves).toEqual([]);
  });

  it("saves the retile animation from Configure on Tiles", async () => {
    const user = userEvent.setup();
    const { saves } = backend({});
    page();
    await open(user, /^Layout and spacing/);
    expect(screen.queryByRole("switch", { name: "Animate retiling" })).toBeNull();
    await user.click(screen.getByRole("button", { name: "Configure Tiles" }));
    const tiles = within(screen.getByRole("dialog", { name: "Tiles" }));
    expect(tiles.queryByRole("spinbutton", { name: "Duration" })).toBeNull();
    await user.click(tiles.getByRole("switch", { name: "Animate retiling" }));
    await waitFor(() => expect(saves).toHaveLength(1));
    expect(saves[0].animation).toEqual({ retile: true });
    const duration = await tiles.findByRole("spinbutton", { name: "Duration" });
    expect(duration).toHaveValue(180);
    await replaceText(user, duration, "300");
    await user.tab();
    await waitFor(() => expect(saves).toHaveLength(2));
    expect(saves[1].animation).toEqual({ retile: true, duration: 300 });
    await replaceText(user, duration, "501");
    await user.tab();
    expect(await tiles.findByText("Enter a whole number from 0 to 500.")).toBeVisible();
    await user.click(tiles.getByRole("radio", { name: /Linear/ }));
    await waitFor(() => expect(saves).toHaveLength(3));
    expect(saves[2].animation).toEqual({ retile: true, duration: 300, easing: "linear" });
    expect(tiles.getByText(/while macOS is set to Reduce motion/)).toBeVisible();
    await user.click(tiles.getByRole("button", { name: "Done" }));
    await user.click(screen.getByRole("button", { name: "Configure Accordion" }));
    expect(within(screen.getByRole("dialog", { name: "Accordion" })).getByRole("switch", { name: "Animate retiling" })).toBeChecked();
  });

  it("animates scrolling with its own duration from Configure on Scrolling", async () => {
    const user = userEvent.setup();
    const { saves } = backend({});
    page();
    await open(user, /^Layout and spacing/);
    expect(screen.queryByRole("switch", { name: "Animate scrolling" })).toBeNull();
    await user.click(screen.getByRole("button", { name: "Configure Scrolling" }));
    const dialog = within(screen.getByRole("dialog", { name: "Edit scrolling" }));
    const scrolling = dialog.getByRole("switch", { name: "Animate scrolling" });
    expect(scrolling).toBeChecked();
    expect(dialog.getByRole("radiogroup", { name: "Easing" })).toBeVisible();
    const duration = dialog.getByRole("spinbutton", { name: "Scrolling duration" });
    expect(duration).toHaveValue(220);
    await replaceText(user, duration, "350");
    await user.tab();
    await waitFor(() => expect(saves).toEqual([{ scrolling: { duration: 350 } }]));
    await user.click(scrolling);
    await waitFor(() => expect(saves[1].scrolling).toEqual({ duration: 350, animate: false }));
    expect(dialog.queryByRole("spinbutton", { name: "Scrolling duration" })).toBeNull();
    expect(dialog.queryByRole("radiogroup", { name: "Easing" })).toBeNull();
  });

  it("leaves layouts out of the cycle and always keeps the last one", async () => {
    const user = userEvent.setup();
    const { saves } = backend({});
    page();
    await open(user, /^Layout and spacing/);
    const card = within(screen.getByRole("region", { name: "Cycle layouts" }));
    expect(card.getByText("⌥T")).toBeVisible();
    expect(within(screen.getByRole("region", { name: "Default layout" })).queryByRole("switch")).toBeNull();
    const cycle = within(card.getByRole("group", { name: "Cycle layouts" }));
    expect(cycle.getAllByRole("switch").map((control) => control.parentElement?.textContent)).toEqual(["Tiles", "Split", "Main and stack", "Accordion", "Scrolling", "Zones", "Float"]);
    expect(cycle.getByRole("switch", { name: "Float" })).not.toBeChecked();
    await user.click(cycle.getByRole("switch", { name: "Tiles" }));
    await waitFor(() => expect(saves[0]).toEqual({ cycleLayouts: ["accordion", "scrolling", "zones"] }));
    await user.click(cycle.getByRole("switch", { name: "Accordion" }));
    await waitFor(() => expect(saves[1]).toEqual({ cycleLayouts: ["scrolling", "zones"] }));
    expect(cycle.queryByText("One layout always stays in.")).toBeNull();
    await user.click(cycle.getByRole("switch", { name: "Zones" }));
    await waitFor(() => expect(saves[2]).toEqual({ cycleLayouts: ["scrolling"] }));
    const last = cycle.getByRole("switch", { name: "Scrolling" });
    expect(last).toBeChecked();
    expect(last).toBeDisabled();
    expect(last).toHaveAccessibleDescription("One layout always stays in.");
    for (const name of ["Zones", "Accordion", "Tiles"]) await user.click(cycle.getByRole("switch", { name }));
    await waitFor(() => expect(saves[5]).toEqual({}));
    expect(last).toBeEnabled();
  });

  it.each<{ name: string; platform: Platform; wayland: boolean }>([
    { name: "Windows", platform: "windows", wayland: false },
    { name: "X11", platform: "linux", wayland: false },
    { name: "Wayland", platform: "linux", wayland: true },
  ])("replaces layout, spacing, drag and animation controls with one note when $name cannot manage windows", async ({ platform, wayland }) => {
    const user = userEvent.setup();
    backend({ tiling: { layout: "accordion", animation: { retile: true } }, status: { ownership: "unsupported" } });
    page(platform, wayland);
    const entry = (await menu()).getByRole("button", { name: /^Layout and spacing/ });
    expect(entry).toHaveTextContent("Available with window management");
    expect(entry).not.toHaveTextContent("Animated");
    await user.click(entry);
    expect(screen.getByRole("heading", { name: "Layout and spacing" })).toBeVisible();
    expect(screen.getByRole("heading", { name: "Window management isn’t available here" })).toBeVisible();
    expect(screen.getByText(/Layout, spacing, dragging and animation work only where Nimble manages windows\. Layout settings are kept for computers where it does\./)).toBeVisible();
    expect(screen.queryByRole("heading", { name: "Default layout" })).toBeNull();
    expect(screen.queryByRole("heading", { name: "Spacing" })).toBeNull();
    expect(screen.queryByRole("combobox", { name: "Hold while dragging" })).toBeNull();
    expect(screen.queryByRole("switch", { name: "Animate retiling" })).toBeNull();
    expect(screen.queryByRole("spinbutton", { name: "Accordion offset" })).toBeNull();
    expect(screen.queryByText(/Reduce motion/)).toBeNull();
    expect(screen.queryByText(/drag a tiled window/)).toBeNull();
  });

  it.each<{ name: string; platform: Platform }>([
    { name: "Windows", platform: "windows" },
    { name: "X11", platform: "linux" },
  ])("shows layout and spacing controls when $name manages windows, with one note where it cannot drag or animate them", async ({ platform }) => {
    const user = userEvent.setup();
    const { saves } = backend({
      tiling: { layout: "tiles", animation: { retile: true } },
      status: { ownership: "manager", displays: [hisense, { ...builtIn, systemBottomInset: 63 }] },
    });
    page(platform);
    const entry = (await menu()).getByRole("button", { name: /^Layout and spacing/ });
    expect(entry).toHaveTextContent("Tiles");
    expect(entry).not.toHaveTextContent("Animated");
    await user.click(entry);
    expect(screen.getByRole("heading", { name: "Default layout" })).toBeVisible();
    expect(screen.getByRole("heading", { name: "Spacing" })).toBeVisible();
    expect(screen.getByRole("heading", { name: "Dragging and animation" })).toBeVisible();
    expect(screen.getByText(/Dragging tiled windows, dropping into zones and animation don’t work on this desktop\. Layout settings are kept for computers where they do\./)).toBeVisible();
    expect(screen.queryByLabelText("Hold while dragging")).toBeNull();
    expect(screen.queryByRole("switch", { name: "Animate retiling" })).toBeNull();
    expect(screen.queryByText(/Reduce motion/)).toBeNull();
    expect(screen.queryByRole("button", { name: "Configure Tiles" })).toBeNull();
    expect(screen.queryByText(/macOS reserves/)).toBeNull();
    expect(screen.queryByText(/Automatically hide and show the Dock/)).toBeNull();
    await user.click(screen.getByRole("radio", { name: /Accordion/ }));
    await waitFor(() => expect(saves).toHaveLength(1));
    expect(saves[0].layout).toBe("accordion");
    await user.click(screen.getByRole("button", { name: "Configure Zones" }));
    expect(screen.getByRole("dialog")).toBeVisible();
    expect(screen.queryByRole("combobox", { name: "Hold while dragging" })).toBeNull();
  });

  it.each<{ name: string; platform: Platform; still: RegExp }>([
    { name: "Windows", platform: "windows", still: /while Animation effects is off in Windows/ },
    { name: "X11", platform: "linux", still: /while animations are off in your desktop’s settings/ },
  ])("sets the zone key and animation where $name drags and animates windows", async ({ platform, still }) => {
    const user = userEvent.setup();
    const { saves } = backend({
      tiling: { zoneDragModifier: "command", animation: { retile: true } },
      status: { ownership: "manager", displays: [hisense], capabilities: { management: true, drag: true, animation: true } },
    });
    page(platform);
    expect((await menu()).getByRole("button", { name: /^Layout and spacing/ })).toHaveTextContent("Animated");
    await open(user, /^Layout and spacing/);
    await user.click(screen.getByRole("button", { name: "Configure Tiles" }));
    expect(screen.getByText(still)).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Done" }));
    await user.click(screen.getByRole("button", { name: "Configure Zones" }));
    const key = screen.getByRole("combobox", { name: "Hold while dragging" });
    expect(key).toHaveTextContent("Ctrl");
    expect(screen.queryByText(/Reduce motion/)).toBeNull();
    expect(screen.queryByRole("heading", { name: "Dragging and animation" })).toBeNull();
    await user.click(key);
    const keys = within(screen.getByRole("listbox", { name: "Hold while dragging" }));
    expect(keys.getAllByRole("option").map((option) => option.textContent)).toEqual(["Ctrl", "Shift", "Off"]);
    await user.click(screen.getByRole("option", { name: "Shift" }));
    await choose(user, key, "Off");
    expect(saves).toHaveLength(0);
    await user.click(screen.getByRole("button", { name: "Apply" }));
    await waitFor(() => expect(saves).toHaveLength(1));
    expect(saves[0]).toMatchObject({ zoneDragModifier: "command", desktopZoneDragModifier: "off" });
    expect(screen.queryByRole("dialog")).toBeNull();
    await user.click(screen.getByRole("button", { name: "Configure Tiles" }));
    await user.click(screen.getByRole("switch", { name: "Animate retiling" }));
    await waitFor(() => expect(saves).toHaveLength(2));
    expect(saves[1].animation).toEqual({ retile: false });
    await user.click(screen.getByRole("button", { name: "Done" }));
    await user.click(screen.getByRole("button", { name: "Configure Scrolling" }));
    const scrolling = within(await screen.findByRole("dialog"));
    expect(scrolling.getByText("Gaps are on Layout and spacing.")).toBeVisible();
    await user.click(scrolling.getByRole("switch", { name: "Animate scrolling" }));
    await waitFor(() => expect(saves).toHaveLength(3));
    expect(saves[2].scrolling).toEqual({ animate: false });
  });

  it("keeps the zone editor open when the key to hold can't be saved", async () => {
    const user = userEvent.setup();
    backend({ saveError: "The disk is full", tiling: { desktopZoneDragModifier: "control" }, status: { ownership: "manager", displays: [hisense], capabilities: { management: true, drag: true } } });
    page("linux");
    await open(user, /^Layout and spacing/);
    await user.click(screen.getByRole("button", { name: "Configure Zones" }));
    await choose(user, screen.getByRole("combobox", { name: "Hold while dragging" }), "Shift");
    await user.click(screen.getByRole("button", { name: "Apply" }));
    const dialog = within(await screen.findByRole("dialog"));
    expect(await dialog.findByRole("alert")).toHaveTextContent("couldn’t save the key to hold while dragging");
    expect(dialog.getByRole("combobox", { name: "Hold while dragging" })).toHaveTextContent("Shift");
    expect(dialog.getByRole("button", { name: "Apply" })).toBeEnabled();
  });

  it("keeps Alt as the zone key where a saved file already uses it", async () => {
    const user = userEvent.setup();
    const { saves } = backend({
      tiling: { desktopZoneDragModifier: "alt" },
      status: { ownership: "manager", displays: [hisense], capabilities: { management: true, drag: true } },
    });
    page("linux");
    await open(user, /^Layout and spacing/);
    await user.click(screen.getByRole("button", { name: "Configure Zones" }));
    const key = screen.getByRole("combobox", { name: "Hold while dragging" });
    expect(key).toHaveTextContent("Alt");
    await choose(user, key, "Ctrl");
    await user.click(screen.getByRole("button", { name: "Apply" }));
    await waitFor(() => expect(saves).toHaveLength(1));
    expect(saves[0]).toMatchObject({ desktopZoneDragModifier: "control" });
  });

  it("changes only the Mac's zone key on macOS", async () => {
    const user = userEvent.setup();
    const { saves } = backend({ tiling: { desktopZoneDragModifier: "control" } });
    page();
    await open(user, /^Layout and spacing/);
    await user.click(screen.getByRole("button", { name: "Configure Zones" }));
    const key = screen.getByRole("combobox", { name: "Hold while dragging" });
    expect(key).toHaveTextContent("Command");
    await choose(user, key, "Shift");
    await user.click(screen.getByRole("button", { name: "Apply" }));
    await waitFor(() => expect(saves).toHaveLength(1));
    expect(saves[0]).toMatchObject({ zoneDragModifier: "shift", desktopZoneDragModifier: "control" });
  });

  it("applies queued overlay changes after a Workspace reorder", async () => {
    const user = userEvent.setup();
    let finishReorder = () => {};
    const reorderWait = new Promise<void>((resolve) => { finishReorder = resolve; });
    const { calls, snapshot } = backend({ reorderWait });
    page();
    const code = (await menu()).getByRole("button", { name: /^Code, Workspace/ });
    const edits = () => calls.filter((call) => JSON.stringify(call.payload).includes('"kind":"edit"'));
    code.focus();
    await user.keyboard("{Alt>}{ArrowDown}{/Alt}");
    await waitFor(() => expect(edits()).toHaveLength(1));

    await open(user, /^App rules/);
    const overlay = within(screen.getByRole("region", { name: "Overlay app" }));
    await user.click(overlay.getByRole("button", { name: "Turn off" }));
    expect(edits()).toHaveLength(1);

    finishReorder();
    expect(await screen.findByText("No overlay app")).toBeInTheDocument();
    expect(snapshot()).toMatchObject({ overlay: "", revision: "r3" });
    expect((await menu()).getByRole("button", { name: /^App rules/ })).toHaveAttribute("aria-current", "page");
  });
});

describe("Management strip", () => {
  it.each(["switch", "recover", "pause"] as const)("does not report a failed %s as an unsaved change", async (action) => {
    const user = userEvent.setup();
    backend({ manageError: "Window action failed" });
    page();
    await open(user, /^Code, Workspace/);
    await screen.findByRole("button", { name: "Switch to" });
    if (action === "recover") {
      await user.click(screen.getByRole("button", { name: "More window management actions" }));
      await user.click(screen.getByRole("menuitem", { name: "Bring all windows back" }));
    } else {
      await user.click(screen.getByRole("button", { name: action === "switch" ? "Switch to" : "Pause" }));
    }
    expect(await screen.findByText("Window action failed")).toBeVisible();
    expect(screen.getByText("Saved")).toBeVisible();
    expect(screen.queryByText("Changes not saved.")).not.toBeInTheDocument();
  });

  it("keeps an earlier save failure after a management action", async () => {
    const user = userEvent.setup();
    const { manages } = backend({ saveError: "Could not save tiling.toml" });
    page();
    await open(user, /^Events/);
    const command = screen.getAllByRole("textbox", { name: "Command" })[0];
    await replaceText(user, command, "echo hi");
    await user.keyboard("{Enter}");
    expect(await screen.findByText("Changes not saved.")).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Pause" }));
    await waitFor(() => expect(manages).toEqual([JSON.stringify("pause")]));
    await waitFor(() => expect(screen.getByRole("button", { name: "Resume" })).toBeEnabled());
    expect(screen.getByText("Changes not saved.")).toBeVisible();
    expect(screen.getByText("Could not save tiling.toml")).toBeVisible();
  });

  it("names each state and offers one safe next step", async () => {
    const user = userEvent.setup();
    const { calls } = backend({ status: { workspaceMode: "recoveryPending", recoveryError: null } });
    const { unmount } = page();
    expect(await screen.findByText("Waiting for windows to come back")).toBeVisible();
    await user.click(within(screen.getByRole("region", { name: "Window management" })).getByRole("button", { name: "Bring all windows back" }));
    await waitFor(() => expect(calls.some((call) => JSON.stringify(call.payload).includes('"action":"recover"'))).toBe(true));
    unmount();

    backend({ status: { ownership: "permissionRequired", permission: false, enabled: false } });
    const permission = page();
    expect(await screen.findByText("Needs Accessibility access")).toBeVisible();
    expect(screen.getByRole("button", { name: "Open Permissions" })).toBeEnabled();
    expect(screen.getByRole("button", { name: "Turn on" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Turn on" })).toHaveAccessibleDescription(/macOS must allow Nimble to move windows/);
    permission.unmount();

    backend({ status: { ownership: "permissionRequired", permission: false, enabled: true, access: "gnomeExtension", workspaceMode: "recoveryPending", recoveryError: "Workspace recovery needs Nimble's GNOME extension, which is off.", displays: [] } });
    const gnome = page();
    expect(await screen.findByText("Nimble’s GNOME extension is off")).toBeVisible();
    expect(screen.getByText(/Turn it on in Settings or in GNOME’s Extensions app/)).toBeVisible();
    expect(screen.getByRole("button", { name: "Open Permissions" })).toBeEnabled();
    expect(screen.queryByText("Waiting for windows to come back")).not.toBeInTheDocument();
    expect(screen.getByText("Turn on Nimble’s GNOME extension to see your displays.")).toBeVisible();
    gnome.unmount();

    backend({ status: { ownership: "unsupported", permission: null, enabled: false, access: "gnomeExtension", displays: [] } });
    const setUp = page();
    expect(await screen.findByText("Window management needs Nimble’s GNOME extension")).toBeVisible();
    expect(screen.getByRole("button", { name: "Open Permissions" })).toBeEnabled();
    expect(screen.getByText("Turn on Nimble’s GNOME extension to see your displays.")).toBeVisible();
    expect(screen.queryByText("Window management isn’t available here")).not.toBeInTheDocument();
    setUp.unmount();

    backend({ status: { ownership: "permissionRequired", permission: false, enabled: true, access: "compositor", displays: [] } });
    const silent = render(<HostContext.Provider value={{ ...SWAY, compositor: { ...SWAY.compositor!, ready: false, reason: "Sway is not answering." } }}><ToastProvider><WorkspacesPage /></ToastProvider></HostContext.Provider>);
    expect(await screen.findByText("Sway isn’t answering Nimble")).toBeVisible();
    expect(screen.getByText(/Nimble tries again every few seconds/)).toBeVisible();
    expect(screen.getByText("Your displays appear here once your desktop answers Nimble.")).toBeVisible();
    expect(screen.queryByRole("button", { name: "Open Permissions" })).not.toBeInTheDocument();
    silent.unmount();

    backend({ status: { ownership: "unsupported", permission: null, enabled: false, access: "compositor", displays: [] } });
    const old = render(<HostContext.Provider value={OLD_HYPRLAND}><ToastProvider><WorkspacesPage /></ToastProvider></HostContext.Provider>);
    expect(await screen.findByText("Window management isn’t available on this Hyprland")).toBeVisible();
    expect(screen.getByText(/Nimble manages windows on Hyprland 0.55 or later with a Lua config/)).toBeVisible();
    expect(screen.queryByText("Window management isn’t available here")).not.toBeInTheDocument();
    old.unmount();

    backend({ status: { ownership: "disabled", enabled: false, permission: false } });
    const off = page();
    expect(await screen.findByText("Needs Accessibility access")).toBeVisible();
    expect(screen.getByRole("button", { name: "Turn on" })).toBeDisabled();
    off.unmount();

    const stillRunning = backend({ status: { ownership: "disabled", enabled: false, conflict: "AeroSpace" }, manageError: "conflict" });
    const conflict = render(<HostContext.Provider value={{ platform: "macos", wayland: false }}><ToastProvider><WorkspacesPage /></ToastProvider></HostContext.Provider>);
    expect(await screen.findByText("AeroSpace is running")).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Turn on" }));
    expect(await screen.findByText("Window management is off because AeroSpace is running.")).toBeVisible();
    expect(screen.queryByText("conflict")).toBeNull();
    expect(stillRunning.calls.some((call) => JSON.stringify(call.payload).includes('"action":"enable"'))).toBe(true);
    conflict.unmount();

    for (const [code, sentence] of [
      ["permissionRequired", "Window management needs Accessibility permission. Allow Nimble in Settings → Permissions."],
      ["unsupported", "Window management isn’t available on this system."],
      ["quitting", "Nimble is quitting."],
    ]) {
      backend({ status: { ownership: "disabled", enabled: false }, manageError: code });
      const refused = render(<HostContext.Provider value={{ platform: "macos", wayland: false }}><ToastProvider><WorkspacesPage /></ToastProvider></HostContext.Provider>);
      await user.click(await screen.findByRole("button", { name: "Turn on" }));
      expect(await screen.findByText(sentence)).toBeVisible();
      expect(screen.queryByText(code)).toBeNull();
      refused.unmount();
    }

    backend({ status: { workspaceMode: "focus", workspaceFallbackReason: "A window on an inactive Workspace came back into view." } });
    const fallback = page();
    expect(await screen.findByText("A window on an inactive Workspace came back into view.")).toBeVisible();
    fallback.unmount();

    backend({ status: { shortcutError: "Cannot register alt+Digit7: taken" } });
    page();
    expect(await screen.findByText(/Another app holds some keys. Nimble’s other keys still work./)).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Keys" }));
    expect(await screen.findByRole("heading", { name: "Keys" })).toBeVisible();
  });

  it("says only the service keys are off when one of them has a mistake", async () => {
    const user = userEvent.setup();
    backend({ status: { serviceKeyError: "Unknown window command: nonsense" } });
    page();
    expect(await screen.findByText(/Your service keys are off until this is fixed\. Nimble’s other keys still work\. Unknown window command: nonsense/)).toBeVisible();
    expect(screen.queryByText(/Nimble’s keys are off/)).toBeNull();
    await user.click(screen.getByRole("button", { name: "Keys" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Your service keys are off until this is fixed. Unknown window command: nonsense");
  });

  it("says why the nimble command is unavailable while windows are managed", async () => {
    backend({ status: { commandError: "Unrelated file at Nimble socket path" } });
    page();
    expect(await screen.findByText(/command isn’t available\. Unrelated file at Nimble socket path/)).toBeVisible();
    expect(screen.getByText("Managing windows")).toBeVisible();
  });

  it("shows the failed key action without a registration warning", async () => {
    backend({ status: { keyActionError: "Unknown Workspace." } });
    page();
    expect(await screen.findByRole("alert")).toHaveTextContent("Key action failed. Unknown Workspace.");
    expect(screen.queryByText(/Nimble’s keys are off/)).not.toBeInTheDocument();
  });

  it("asks before restoring positions", async () => {
    const user = userEvent.setup();
    const { calls } = backend();
    page();
    await screen.findByText("Managing windows");
    await user.click(screen.getByRole("button", { name: "More window management actions" }));
    await user.click(screen.getByRole("menuitem", { name: "Restore positions…" }));
    expect(screen.getByRole("dialog", { name: "Restore positions?" })).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Restore and turn off" }));
    expect(calls.some((call) => JSON.stringify(call.payload).includes('"action":"restore"'))).toBe(true);
  });
});

it("opens Change key style without an earlier save's error", async () => {
  const user = userEvent.setup();
  backend({ tiling: styled(VIM), saveError: "disk is full" });
  page();
  await open(user, /^Events/);
  await replaceText(user, screen.getAllByRole("textbox", { name: "Command" })[0], "echo hi");
  await user.keyboard("{Enter}");
  expect(await screen.findByText("disk is full")).toBeVisible();
  await open(user, /^Keys/);
  await user.click(screen.getByText("Change key style…", { selector: "button" }));
  expect(within(await screen.findByRole("dialog", { name: "Change key style" })).queryByRole("alert")).toBeNull();
});

it("says in the dialog why a key style could not be saved", async () => {
  const user = userEvent.setup();
  backend({ tiling: styled(VIM), saveError: "disk is full" });
  const dialog = await changeStyle(user);
  await user.click(dialog.getByRole("radio", { name: /^Scrolling/ }));
  await user.click(dialog.getByText("Apply key style", { selector: "button" }));
  expect(await dialog.findByRole("alert")).toHaveTextContent("disk is full");
});
