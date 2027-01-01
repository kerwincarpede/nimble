import { emit } from "@tauri-apps/api/event";
import { BAR_OPEN_BENCHES_EVENT, BAR_OPEN_PAGE_EVENT, BAR_OPEN_WORKSPACES_EVENT, type BarSettingsStatus } from "./bar/api";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent, { type UserEvent } from "@testing-library/user-event";
import { resetSettings } from "./runtime/settingStore";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { UpdateInfo } from "./app/updates";
import App from "./App";
import type { LeaderRequest } from "./leader/api";
import type { Leader, LeaderConfig } from "./leader/types";
import type { Host } from "./app/platform";
import { CONFIG_CHANGED_EVENT, MAIN_SHOWN_EVENT, RULE_FROM_WINDOW_EVENT, SHOW_KEYS_EVENT } from "./runtime/api";
import type { Platform } from "./runtime/types";
import { emitTo } from "./test/emitTo";
import { SWAY } from "./test/compositors";
import { barStatus, ownerSetup } from "./test/mockBarSettings";
import { mockCommands, type CommandCall } from "./test/mockCommands";
import { mockWorkspaceConfig } from "./test/mockWorkspaceConfig";
import { saveTiling, type LiveWorkspaceRequest, type WorkspaceSnapshot as LiveSnapshot } from "./live-workspaces/api";
import { NEW_SNIPPET_EVENT, type Snippet } from "./snippets/api";
import type { WorkspaceSnapshot } from "./workspace/api";

const MAIN: Leader = {
  id: "main",
  name: "Main",
  trigger: { key: "Control+Alt+Space", mode: "shortcut", holdMs: 300 },
  helpMode: "delayed",
  helpDelayMs: 2000,
  items: [],
};

const DEV: Leader = { ...MAIN, id: "dev", name: "Dev", trigger: { key: "F5", mode: "shortcut", holdMs: 300 } };

const WORKSPACES: WorkspaceSnapshot = { folder: "/home/me/.config/nimble", revision: "w1", recoveredFrom: null, config: { profiles: [] }, profileErrors: {} };

interface Backend {
  statisticsConfirmed?: boolean;
  snippets?: Snippet[];
  platform?: Platform;
  firstRun?: boolean;
  update?: string | null;
  leaders?: LeaderConfig;
  benches?: WorkspaceSnapshot;
  textScale?: number;
  savedScale?: () => number;
  textScaleFails?: boolean;
  saveFails?: boolean;
  excluded?: boolean;
  bar?: BarSettingsStatus;
  liveWorkspaces?: LiveSnapshot;
  host?: () => Host;
}

function offer(version: string): UpdateInfo {
  return { current: "0.4.0", version, date: "2026-11-12T09:00:00Z", changes: [{ version, items: ["Choose a text size"] }] };
}

const NOT_MANAGING: LiveSnapshot = {
  folder: WORKSPACES.folder, revision: "l1", upgraded: false, upgradeError: null, problem: null, notice: null, benches: [], workspaces: [], overlay: "", tiling: null, leaderKeys: [],
  status: { ownership: "disabled", enabled: false, permission: true, displays: [] },
};

const DEFAULT_LEADERS = { leaders: [MAIN, DEV] };

function backend({ platform = "linux", firstRun = false, update = null, leaders = DEFAULT_LEADERS, benches: initialBenches = WORKSPACES, textScale = 110, savedScale, textScaleFails = false, saveFails = false, excluded = false, bar, liveWorkspaces, host, statisticsConfirmed = true, snippets = [] }: Backend = {}): CommandCall[] {
  localStorage.setItem("nimble.view", "workspaces");
  if (!firstRun) localStorage.setItem("nimble.setupDismissed", "1");
  if (firstRun && leaders === DEFAULT_LEADERS) leaders = { leaders: [] };
  let revision = 1;
  let scale = textScale;
  const config = mockWorkspaceConfig({ benches: initialBenches, workspaces: liveWorkspaces });
  let confirmed = statisticsConfirmed;
  return mockCommands({
    statistics: () => ({ confirmed, share: true, doNotTrack: false, sends: true }),
    statistics_preview: () => "{}",
    set_main_window_standalone: () => null,
    confirm_statistics: () => {
      confirmed = true;
      return null;
    },
    ...(bar && { bar_settings: () => bar }),
    app_info: () => ({ name: "Nimble", version: "0.4.0" }),
    text_scale: () => savedScale?.() ?? scale,
    set_text_scale: (args) => (scale = args.scale),
    theme: () => "system",
    step_text_scale: ({ step }) => {
      if (textScaleFails) throw new Error("settings.toml is read-only");
      return (scale = step === "reset" ? 110 : Math.max(85, Math.min(130, scale + (step === "bigger" ? 5 : -5))));
    },
    fake_update: () => null,
    snippets_request: () => ({ snippets, recoveredFrom: null }),
    check_update: () => (update ? offer(update) : null),
    update_channel: () => "stable",
    set_update_channel: () => null,
    highlight_request: ({ request }) => {
      if (request.kind === "support") return { backend: platform === "linux" ? "x11" : platform, compositor: null, composited: true, autoRadius: platform === "windows" ? 8 : platform === "macos" ? 10 : 6 };
      throw new Error(`Unexpected highlight ${request.kind}`);
    },
    runtime_request: ({ request }) => {
      switch (request.kind) {
        case "platform":
          return platform;
        case "firstRun":
          return firstRun;
        case "permissions":
          return { accessibility: "notNeeded", inputMonitoring: "notNeeded" };
        case "startAtLogin":
          return false;
        case "background":
          return { tray: true, loginItemBlocked: false };
        case "revision":
          return `r${revision}`;
        case "saveNamespace":
          revision += 1;
          return request.namespace === "tiling" ? config.saveTiling(request.value as LiveSnapshot["tiling"]) : `l${revision}`;
        default:
          throw new Error(`Unexpected runtime ${request.kind}`);
      }
    },
    live_workspace_request: config.workspaces,
    workspace_request: config.benches(({ request }) => {
      switch (request.kind) {
        case "displays":
          return { platform, displays: [], unavailable: null, wayland: false, ...host?.() };
        case "checkApps":
          return request.apps.map(() => true);
        case "excludedApps":
          return request.apps.map(() => excluded);
        case "appRules":
          return { folder: WORKSPACES.folder, revision: "r1", problem: null, float: [], exclude: [], builtInExclusions: [], returnReopenedApps: true, unlisted: 0, pendingReleases: [], problems: [] };
        case "openWindows":
          return { available: false, reason: "Not here", displays: [], windows: [] };
        case "deskNames":
          return null;
        case "deskColors":
          return {} as Record<string, string>;
        case "activation":
          return null;
        default:
          throw new Error(`Unexpected workspace ${request.kind}`);
      }
    }),
    leader_request: ({ request }) => {
      switch (request.kind) {
        case "load":
          return { config: leaders, revision: `r${revision}`, recoveredFrom: null };
        case "status":
          return { error: null, suggestions: [], nativeInput: true, portal: { state: "notUsed" } };
        case "saveConfig":
          if (saveFails) throw new Error("The disk is full");
          revision += 1;
          return { revision: `r${revision}` };
        case "recordTrigger":
          return null;
        default:
          throw new Error(`Unexpected leader ${request.kind}`);
      }
    },
  });
}

function leaderRequests(calls: CommandCall[], kind: LeaderRequest["kind"]): LeaderRequest[] {
  return calls
    .filter((call) => call.cmd === "leader_request")
    .map((call) => (call.payload as { request: LeaderRequest }).request)
    .filter((request) => request.kind === kind);
}

function keyHolds(calls: CommandCall[]): boolean[] {
  return calls
    .filter((call) => call.cmd === "live_workspace_request")
    .map((call) => (call.payload as { request: LiveWorkspaceRequest }).request)
    .flatMap((request) => request.kind === "recordKeys" ? [request.recording] : []);
}

function standalone(calls: CommandCall[]): boolean | undefined {
  const last = calls.filter(({ cmd }) => cmd === "set_main_window_standalone").pop();
  return (last?.payload as { standalone: boolean } | undefined)?.standalone;
}

function sections() {
  return screen.getByRole("navigation", { name: "Sections" });
}

async function continueFromStatistics(user: UserEvent) {
  await screen.findByRole("heading", { name: "Help improve Nimble" });
  await user.click(screen.getByRole("button", { name: /^Continue/ }));
}

async function ready(shortcut: string) {
  await waitFor(() => expect(screen.getByRole("button", { name: "Settings" })).toHaveAttribute("title", `Settings (${shortcut})`));
}

it("opens Workspaces when the bar's overflow button reopens Nimble", async () => {
  backend({ platform: "macos" });
  render(<App />);
  expect(within(sections()).getByRole("button", { name: "Benches" })).toHaveAttribute("aria-current", "page");

  await act(() => emit(BAR_OPEN_WORKSPACES_EVENT));
  expect(within(sections()).getByRole("button", { name: "Workspaces" })).toHaveAttribute("aria-current", "page");
});

it("gives a snippet a key in Leader Cuts and keeps the draft you left", async () => {
  const user = userEvent.setup();
  backend({ snippets: [{ name: "Address", text: "1 Main Road", apps: [] }] });
  render(<App />);
  await user.click(within(sections()).getByRole("button", { name: "Snippets" }));
  await user.click(await screen.findByRole("button", { name: "Address" }));
  await user.type(screen.getByLabelText("Text"), "!");
  await user.click(await screen.findByRole("button", { name: "Give it a key" }));
  expect(await screen.findByRole("heading", { name: "Leader Cuts" })).toBeInTheDocument();
  expect(within(screen.getByRole("complementary", { name: "Inspector" })).getByText("Address")).toBeInTheDocument();
  await user.click(within(sections()).getByRole("button", { name: "Snippets" }));
  expect(await screen.findByLabelText("Text")).toHaveValue("1 Main Road!");
});

it("keeps unsaved Workspace shortcuts in step when a snippet is renamed on another page", async () => {
  const user = userEvent.setup();
  resetSettings({ autosave: false });
  const items = [{ type: "snippet" as const, key: "e", snippet: "Email", label: "Email" }, { type: "snippets" as const, key: "s", label: "Snippets" }];
  backend({
    platform: "macos",
    liveWorkspaces: { ...NOT_MANAGING, status: { ...NOT_MANAGING.status, ownership: "manager", enabled: true }, tiling: { shortcuts: { workspaceLayer: { enabled: true, modifier: "Alt", items } } } },
  });
  render(<App />);
  await user.click(within(sections()).getByRole("button", { name: "Leader Cuts" }));
  await user.click(await screen.findByRole("button", { name: /Workspace shortcuts/ }));
  const map = () => within(screen.getByRole("group", { name: "Keys in this menu" }));
  await user.click(await waitFor(() => map().getByLabelText(/^S, /, { selector: "button" })));
  const inspector = within(screen.getByRole("complementary", { name: "Inspector" }));
  await user.click(inspector.getByRole("button", { name: "Delete…" }));
  await user.click(inspector.getByRole("button", { name: "Delete" }));
  expect(map().queryByLabelText(/^S, Snippets/, { selector: "button" })).toBeNull();
  await user.click(within(sections()).getByRole("button", { name: "Snippets" }));
  const renamed = [{ ...items[0], snippet: "Address", label: "Address" }, items[1]];
  await saveTiling({ shortcuts: { workspaceLayer: { enabled: true, modifier: "Alt", items: renamed } } }, NOT_MANAGING.revision, true);
  await act(() => emit(CONFIG_CHANGED_EVENT, { revision: "r2", snippet: { kind: "renamed", from: "Email", to: "Address" } }));
  await user.click(within(sections()).getByRole("button", { name: "Leader Cuts" }));
  await user.click(await screen.findByRole("button", { name: /Workspace shortcuts/ }));
  expect(await screen.findByLabelText(/^E, .*Address/, { selector: "button" })).toBeInTheDocument();
  expect(map().queryByLabelText(/^S, Snippets/, { selector: "button" })).toBeNull();
  resetSettings();
});

it("goes from a cut with nothing to paste to the Snippets page", async () => {
  const user = userEvent.setup();
  backend();
  render(<App />);
  await user.click(within(sections()).getByRole("button", { name: "Leader Cuts" }));
  await user.click(await screen.findByRole("button", { name: "Add" }));
  await user.click(await screen.findByRole("menuitem", { name: /Paste a snippet/ }));
  await user.click(await screen.findByRole("button", { name: "Open Snippets" }));
  expect(await screen.findByRole("button", { name: "Start with Email address" })).toBeInTheDocument();
  expect(within(sections()).getByRole("button", { name: "Snippets" })).toHaveAttribute("aria-current", "page");
});

it("opens a new snippet of the name you looked for in the menu", async () => {
  const user = userEvent.setup();
  backend({ snippets: [{ name: "Address", text: "1 Main Road", apps: [] }] });
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Settings" }));
  await act(() => emit(NEW_SNIPPET_EVENT, { name: "Sign-off" }));
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  expect(await screen.findByLabelText("Name")).toHaveValue("Sign-off");
  await user.type(screen.getByLabelText("Text"), "Cheers");
  await user.click(within(sections()).getByRole("button", { name: "Benches" }));
  await act(() => emit(NEW_SNIPPET_EVENT, { name: "Greeting" }));
  expect(await screen.findByText("You haven't saved this snippet.")).toBeInTheDocument();
  expect(screen.getByLabelText("Text")).toHaveValue("Cheers");
  await user.click(screen.getByRole("button", { name: "Discard changes" }));
  expect(screen.getByLabelText("Name")).toHaveValue("Greeting");
});

it("selects the requested Bench on bar-open-benches and clears the handoff when leaving the page", async () => {
  const user = userEvent.setup();
  const twoBenches: WorkspaceSnapshot = {
    ...WORKSPACES,
    config: {
      profiles: [
        { id: "work", name: "Client work", items: [] },
        { id: "writing", name: "Writing", items: [] },
      ],
    },
  };
  backend({ platform: "macos", benches: twoBenches });
  render(<App />);
  await ready("⌘ ,");
  expect(await screen.findByRole("button", { name: /^Client work,/ })).toHaveAttribute("aria-current", "true");

  await act(() => emit(BAR_OPEN_BENCHES_EVENT, "writing"));
  expect(screen.getByRole("button", { name: /^Writing,/ })).toHaveAttribute("aria-current", "true");

  await user.click(within(sections()).getByRole("button", { name: "Leader Cuts" }));
  expect(await screen.findByRole("heading", { name: "Leader Cuts" })).toBeInTheDocument();

  await user.click(within(sections()).getByRole("button", { name: "Benches" }));
  expect(await screen.findByRole("button", { name: /^Client work,/ })).toHaveAttribute("aria-current", "true");

  await act(() => emit(BAR_OPEN_BENCHES_EVENT, "writing"));
  expect(screen.getByRole("button", { name: /^Writing,/ })).toHaveAttribute("aria-current", "true");
});

it("has no Focus or Bar tab, and opens AI usage's settings on the Widgets page each time a bar asks", async () => {
  const user = userEvent.setup();
  localStorage.clear();
  backend({ platform: "macos", bar: barStatus(ownerSetup()) });
  render(<App />);
  await ready("⌘ ,");
  const names = within(sections()).getAllByRole("button").map((button) => button.textContent);
  expect(names).toEqual(["Workspaces", "Benches", "Leader Cuts", "Snippets"]);

  await act(() => emit(BAR_OPEN_PAGE_EVENT));
  expect(within(sections()).getByRole("button", { name: "Workspaces" })).toHaveAttribute("aria-current", "page");
  expect(await screen.findByRole("heading", { name: "Widgets", level: 1 })).toBeInTheDocument();
  expect(await screen.findByRole("dialog", { name: "AI usage" })).toBeInTheDocument();
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(within(screen.getByRole("region", { name: /^Widgets on / })).getByRole("button", { name: "Configure AI usage" })).toHaveFocus();

  await user.click(within(sections()).getByRole("button", { name: "Benches" }));
  await user.click(within(sections()).getByRole("button", { name: "Workspaces" }));
  expect(await screen.findByRole("region", { name: /^Widgets on / })).toBeInTheDocument();
  expect(screen.queryByRole("dialog")).toBeNull();

  await act(() => emit(BAR_OPEN_PAGE_EVENT));
  expect(await screen.findByRole("dialog", { name: "AI usage" })).toBeInTheDocument();
});

describe("started out of view at login", () => {
  const startHidden = async () => {
    let visibility: DocumentVisibilityState = "hidden";
    vi.spyOn(document, "visibilityState", "get").mockImplementation(() => visibility);
    const calls = backend({ platform: "macos", bar: barStatus(ownerSetup()) });
    localStorage.setItem("nimble.view", "live-workspaces");
    render(<App />);
    await ready("⌘ ,");
    expect(screen.queryByRole("heading", { level: 1 })).toBeNull();
    return { calls, show: () => { visibility = "visible"; } };
  };

  it("draws its page the first time the window comes into view", async () => {
    const { calls, show } = await startHidden();
    expect(calls.some(({ cmd }) => cmd === "check_update")).toBe(true);

    show();
    await act(async () => { document.dispatchEvent(new Event("visibilitychange")); });
    expect(await screen.findByRole("heading", { name: "Displays", level: 1 })).toBeInTheDocument();
  });

  it.each([
    ["Nimble shows the window", () => emit(MAIN_SHOWN_EVENT)],
    ["the window gets focus", async () => { window.dispatchEvent(new Event("focus")); }],
    ["the pointer moves over it", async () => { window.dispatchEvent(new Event("pointermove")); }],
  ])("draws its page when %s, even if the webview never says it is in view", async (_, open) => {
    await startHidden();
    await act(open);
    expect(await screen.findByRole("heading", { name: "Displays", level: 1 })).toBeInTheDocument();
  });

  it("opens the page a bar asked for", async () => {
    await startHidden();
    await act(async () => {
      await emit(MAIN_SHOWN_EVENT);
      await emit(BAR_OPEN_PAGE_EVENT);
    });
    expect(await screen.findByRole("heading", { name: "Widgets", level: 1 })).toBeInTheDocument();
  });
});

it("ignores saved Focus and Bar views and older page selections, and starts on Displays", async () => {
  localStorage.clear();
  backend({ platform: "macos" });
  localStorage.setItem("nimble.view", "focus");
  localStorage.setItem("nimble.workspaces.selection", JSON.stringify({ kind: "setup", page: "events" }));
  render(<App />);
  await ready("⌘ ,");
  expect(within(sections()).getByRole("button", { name: "Workspaces" })).toHaveAttribute("aria-current", "page");
  expect(await screen.findByRole("heading", { name: "Displays", level: 1 })).toBeInTheDocument();
});

it("keeps the open page while you visit Benches, and starts on Displays when the window comes back", async () => {
  const user = userEvent.setup();
  localStorage.clear();
  backend({ platform: "macos" });
  localStorage.setItem("nimble.view", "live-workspaces");
  render(<App />);
  await ready("⌘ ,");
  const entry = async (name: RegExp) => within(await screen.findByRole("navigation", { name: "Workspaces page" })).getByRole("button", { name });
  await user.click(await entry(/^Events/));
  await user.click(within(sections()).getByRole("button", { name: "Benches" }));
  await user.click(within(sections()).getByRole("button", { name: "Workspaces" }));
  expect(await screen.findByRole("heading", { name: "Events", level: 1 })).toBeVisible();
  await act(() => emitTo("main", "main-window://shown"));
  expect(await screen.findByRole("heading", { name: "Displays", level: 1 })).toBeVisible();
});

it("saves text that was still being typed when the window went away", async () => {
  const user = userEvent.setup();
  localStorage.clear();
  const calls = backend({ platform: "macos" });
  localStorage.setItem("nimble.view", "live-workspaces");
  render(<App />);
  await ready("⌘ ,");
  await user.click(await screen.findByRole("button", { name: /^Events/ }));
  await user.type((await screen.findAllByRole("textbox", { name: "Command" }))[0], "echo hi");
  await act(() => emitTo("main", "main-window://shown"));
  expect(await screen.findByRole("heading", { name: "Displays", level: 1 })).toBeVisible();
  await waitFor(() => expect(calls).toContainEqual(expect.objectContaining({
    cmd: "runtime_request", payload: { request: expect.objectContaining({ kind: "saveNamespace", namespace: "tiling", value: { hooks: { deskChanged: "echo hi" } } }) },
  })));
});

it("saves a command still being typed when the bar opens Benches", async () => {
  const user = userEvent.setup();
  localStorage.clear();
  const calls = backend({ platform: "macos" });
  localStorage.setItem("nimble.view", "live-workspaces");
  render(<App />);
  await ready("⌘ ,");
  await user.click(await screen.findByRole("button", { name: /^Events/ }));
  await user.type((await screen.findAllByRole("textbox", { name: "Command" }))[0], "echo hi");
  await act(() => emit(BAR_OPEN_BENCHES_EVENT, null));
  expect(within(sections()).getByRole("button", { name: "Benches" })).toHaveAttribute("aria-current", "page");
  await waitFor(() => expect(calls).toContainEqual(expect.objectContaining({
    cmd: "runtime_request", payload: { request: expect.objectContaining({ kind: "saveNamespace", namespace: "tiling", value: { hooks: { deskChanged: "echo hi" } } }) },
  })));
});

it("keeps a Bench's new name when the bar opens another Bench or page before it is saved", async () => {
  const user = userEvent.setup();
  backend({ platform: "macos", benches: { ...WORKSPACES, config: { profiles: [{ id: "work", name: "Client work", items: [] }, { id: "writing", name: "Writing", items: [] }] } } });
  render(<App />);
  await ready("⌘ ,");
  const rename = async (from: string, to: string) => {
    await user.click(await screen.findByRole("button", { name: `${from}. Rename` }));
    await user.clear(screen.getByRole("textbox", { name: "Bench name" }));
    await user.type(screen.getByRole("textbox", { name: "Bench name" }), to);
  };
  await rename("Client work", "Accounts");
  await act(() => emit(BAR_OPEN_BENCHES_EVENT, "writing"));
  expect(await screen.findByRole("button", { name: /^Accounts,/ })).toBeInTheDocument();
  await rename("Writing", "Novel");
  await act(() => emit(BAR_OPEN_PAGE_EVENT));
  await user.click(within(sections()).getByRole("button", { name: "Benches" }));
  expect(await screen.findByRole("button", { name: /^Novel,/ })).toBeInTheDocument();
});

it("keeps an unfinished New Bench open when the bar or a window asks for another page", async () => {
  const user = userEvent.setup();
  backend({ platform: "macos", benches: { ...WORKSPACES, config: { profiles: [{ id: "work", name: "Client work", items: [] }] } } });
  render(<App />);
  await ready("⌘ ,");
  await user.click(await screen.findByRole("button", { name: "New" }));
  await user.click(screen.getByRole("button", { name: /^Blank/ }));
  await user.type(screen.getByRole("textbox", { name: "Name" }), "Quarterly accounts");
  await act(() => emit(BAR_OPEN_BENCHES_EVENT, "work"));
  await act(() => emit(BAR_OPEN_WORKSPACES_EVENT));
  await act(() => emit(BAR_OPEN_PAGE_EVENT));
  await act(() => emit(RULE_FROM_WINDOW_EVENT, { appName: "Rider", title: "Settings", kind: "dialog", placedBy: [] }));
  expect(screen.getByRole("textbox", { name: "Name" })).toHaveValue("Quarterly accounts");

  await user.click(screen.getByRole("button", { name: "Close" }));
  await act(() => emit(BAR_OPEN_WORKSPACES_EVENT));
  expect(within(sections()).getByRole("button", { name: "Workspaces" })).toHaveAttribute("aria-current", "page");
});

describe("when the window comes back", () => {
  const comeBack = () => act(() => emitTo("main", "main-window://shown"));
  const start = async (options: Backend = {}) => {
    localStorage.clear();
    const calls = backend({ platform: "macos", ...options });
    localStorage.setItem("nimble.view", "live-workspaces");
    render(<App />);
    await ready("⌘ ,");
    return calls;
  };
  const entry = async (name: RegExp) => within(await screen.findByRole("navigation", { name: "Workspaces page" })).getByRole("button", { name });

  it("keeps focus in Settings, and starts on Displays behind it", async () => {
    const user = userEvent.setup();
    await start();
    await user.click(await entry(/^Events/));
    await user.click((await screen.findAllByRole("textbox", { name: "Command" }))[0]);
    await user.keyboard("{Meta>},{/Meta}");
    const settings = await screen.findByRole("dialog", { name: "Settings" });
    const focused = document.activeElement;
    expect(settings).toContainElement(focused as HTMLElement);
    await comeBack();
    expect(focused).toHaveFocus();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.getByRole("heading", { name: "Displays", level: 1 })).toHaveFocus();
  });

  it("keeps the caret in a field on another page", async () => {
    const user = userEvent.setup();
    await start({ benches: { ...WORKSPACES, config: { profiles: [{ id: "work", name: "Client work", items: [] }] } } });
    await user.click(within(sections()).getByRole("button", { name: "Benches" }));
    await user.click(await screen.findByRole("button", { name: "Client work. Rename" }));
    const field = screen.getByRole("textbox");
    await user.type(field, " two");
    await comeBack();
    expect(field).toHaveFocus();
    expect(field).toHaveValue("Client work two");
  });

  it("moves focus to the title when the field you were in has gone", async () => {
    const user = userEvent.setup();
    await start();
    await user.click(await entry(/^Events/));
    await user.click((await screen.findAllByRole("textbox", { name: "Command" }))[0]);
    await comeBack();
    expect(screen.getByRole("heading", { name: "Displays", level: 1 })).toHaveFocus();
  });

  it("keeps a Workspace action you haven't added yet", async () => {
    const user = userEvent.setup();
    await start();
    await user.click(await screen.findByRole("button", { name: "New Workspace" }));
    const dialog = within(screen.getByRole("dialog", { name: "New Workspace" }));
    await user.type(dialog.getByRole("textbox", { name: "Name" }), "Research");
    await comeBack();
    expect(dialog.getByRole("textbox", { name: "Name" })).toHaveValue("Research");
    expect(dialog.getByRole("textbox", { name: "Name" })).toHaveFocus();
    await user.click(dialog.getByRole("button", { name: "Create" }));
    const enter = within(await screen.findByRole("region", { name: "When you switch to Research" }));
    await user.click(enter.getByRole("button", { name: "Add action" }));
    await user.click(enter.getByRole("menuitem", { name: "Run a command" }));
    const command = enter.getByRole("textbox", { name: "Command" });
    await user.type(command, "echo half");
    await comeBack();
    expect(command).toHaveValue("echo half");
    expect(command).toHaveFocus();
    await user.click(enter.getByRole("button", { name: "Cancel" }));
    await comeBack();
    expect(await screen.findByRole("heading", { name: "Displays", level: 1 })).toBeVisible();
  });
});

it("goes from a Bench straight to App rules", async () => {
  const width = vi.spyOn(window, "innerWidth", "get").mockReturnValue(1400);
  const user = userEvent.setup();
  localStorage.clear();
  const none = { type: "unavailable" } as const;
  const code = { id: "code", label: "Code", targets: { macos: { type: "app", app: { kind: "bundleId", id: "com.example.code" } }, windows: none, linux: none } } as const;
  backend({ platform: "macos", excluded: true, benches: { ...WORKSPACES, config: { profiles: [{ id: "work", name: "Client work", items: [code] }] } } });
  render(<App />);
  await ready("⌘ ,");
  await user.click(await screen.findByRole("button", { name: /^1\. Code,/ }));
  await user.click((await screen.findAllByRole("button", { name: "Open App rules" }))[0]);
  expect(await screen.findByRole("heading", { name: "App rules", level: 1 })).toBeVisible();
  width.mockRestore();
  expect(within(sections()).getByRole("button", { name: "Workspaces" })).toHaveAttribute("aria-current", "page");
});

it("opens a saved Bar view as Workspaces off macOS without the bar", async () => {
  localStorage.clear();
  backend({ platform: "linux" });
  localStorage.setItem("nimble.view", "bar");
  render(<App />);
  await ready("Ctrl+,");
  expect(within(sections()).queryByRole("button", { name: "Bar" })).not.toBeInTheDocument();
  expect(within(sections()).getByRole("button", { name: "Workspaces" })).toHaveAttribute("aria-current", "page");
});

describe("App", () => {
  beforeEach(() => localStorage.clear());

  it("opens on Benches and moves between the two places", async () => {
    const user = userEvent.setup();
    backend();
    render(<App />);
    expect(await screen.findByRole("heading", { name: "Open a whole project in one go" })).toBeInTheDocument();
    expect(within(sections()).getByRole("button", { name: "Benches" })).toHaveAttribute("aria-current", "page");

    await user.click(within(sections()).getByRole("button", { name: "Leader Cuts" }));
    expect(await screen.findByRole("heading", { name: "Leader Cuts" })).toBeInTheDocument();
    expect(within(sections()).getByRole("button", { name: "Leader Cuts" })).toHaveAttribute("aria-current", "page");

    await user.click(within(sections()).getByRole("button", { name: "Benches" }));
    expect(await screen.findByRole("heading", { name: "Open a whole project in one go" })).toBeInTheDocument();
  });

  it("keeps the window focus settings under Themes on the Workspaces page", async () => {
    const user = userEvent.setup();
    backend({ bar: barStatus(ownerSetup()) });
    localStorage.setItem("nimble.view", "live-workspaces");
    render(<App />);
    await user.click(await screen.findByRole("button", { name: /^Themes/ }));
    expect(await screen.findByRole("heading", { name: "Themes", level: 1 })).toBeInTheDocument();
    expect(await screen.findByRole("switch", { name: "Window focus" })).not.toBeChecked();
    await user.click(screen.getByRole("button", { name: "Change window focus" }));
    expect(screen.getByRole("dialog", { name: "Monolith window focus" })).toBeInTheDocument();
  });

  it("shows each saved leader's key in the toolbar and opens that leader in Leader Cuts", async () => {
    const user = userEvent.setup();
    backend();
    render(<App />);
    const group = await screen.findByRole("group", { name: "Your leaders" });
    expect(within(group).getByRole("button", { name: "Main leader, Ctrl+Alt+Space" })).toHaveTextContent("Ctrl+Alt+Space");
    await user.click(within(group).getByRole("button", { name: "Dev leader, F5" }));
    const list = await screen.findByRole("list", { name: "Leaders" });
    expect(within(list).getByRole("button", { name: /^(?!Edit ).*Dev/ })).toHaveAttribute("aria-current", "true");
    expect(within(list).getByRole("button", { name: /^(?!Edit ).*Main/ })).toHaveAttribute("aria-current", "false");
  });

  it("marks the window while Leader Cuts has unsaved changes", async () => {
    const user = userEvent.setup();
    resetSettings({ autosave: false });
    backend();
    const { container } = render(<App />);
    await user.click(within(sections()).getByRole("button", { name: "Leader Cuts" }));
    await user.click(await screen.findByRole("button", { name: "Add leader" }));
    await user.click(within(screen.getByRole("dialog", { name: "Add leader" })).getByRole("button", { name: "Add leader" }));
    expect(container.querySelector(".app")).toHaveClass("dirty");
    expect(screen.getByRole("region", { name: "Unsaved changes" })).toHaveAttribute("aria-hidden", "false");
    resetSettings();
  });

  it("looks again for a compositor that was not answering when its window comes forward", async () => {
    const user = userEvent.setup();
    const starting = { ...SWAY, wayland: true, compositor: { code: "sway" as const, name: "Sway", ready: false, reason: "Sway is not answering." } };
    let host: Host = starting;
    backend({ host: () => host });
    render(<App />);
    await user.click(await screen.findByRole("button", { name: "Settings" }));
    await user.click(await screen.findByRole("button", { name: "Permissions" }));
    expect(await screen.findByText("Sway is not answering.")).toBeInTheDocument();
    host = SWAY;
    act(() => window.dispatchEvent(new Event("focus")));
    expect(await screen.findByText(/Nimble asks Sway to move and focus windows/)).toBeInTheDocument();
  });

  it("opens Settings from the gear and closes it", async () => {
    const user = userEvent.setup();
    backend();
    render(<App />);
    await user.click(screen.getByRole("button", { name: "Settings" }));
    const dialog = screen.getByRole("dialog", { name: "Settings" });
    expect(within(dialog).getByRole("heading", { name: "General" })).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Close" }));
    expect(screen.queryByRole("dialog", { name: "Settings" })).not.toBeInTheDocument();
  });

  it("opens Settings with Ctrl , on Linux", async () => {
    const user = userEvent.setup();
    backend({ platform: "linux" });
    render(<App />);
    await ready("Ctrl+,");
    await user.keyboard("{Meta>},{/Meta}");
    expect(screen.queryByRole("dialog", { name: "Settings" })).not.toBeInTheDocument();
    await user.keyboard("{Control>}k{/Control}");
    expect(screen.queryByRole("dialog", { name: "Settings" })).not.toBeInTheDocument();
    await user.keyboard("{Control>},{/Control}");
    expect(screen.getByRole("dialog", { name: "Settings" })).toBeInTheDocument();
  });

  it("opens Settings with the comma key in another script", async () => {
    backend({ platform: "linux" });
    render(<App />);
    await ready("Ctrl+,");
    fireEvent.keyDown(window, { key: "б", code: "Comma", ctrlKey: true });
    expect(await screen.findByRole("dialog", { name: "Settings" })).toBeInTheDocument();
  });

  it("leaves Ctrl , to a key being recorded instead of opening Settings", async () => {
    const user = userEvent.setup();
    backend({ firstRun: true });
    render(<App />);
    await ready("Ctrl+,");
    await user.click(await screen.findByRole("button", { name: /^Set it up my way/ }));
    await user.click(await screen.findByRole("button", { name: "Shortcut…" }));
    await screen.findByRole("button", { name: /^Press keys/ });
    await user.keyboard("{Control>},{/Control}");
    expect(screen.queryByRole("dialog", { name: "Settings" })).not.toBeInTheDocument();
  });

  it("opens Settings with ⌘ , on macOS, keeping the section already open", async () => {
    const user = userEvent.setup();
    backend({ platform: "macos" });
    render(<App />);
    await ready("⌘ ,");
    await user.keyboard("{Control>},{/Control}");
    expect(screen.queryByRole("dialog", { name: "Settings" })).not.toBeInTheDocument();
    await user.keyboard("{Meta>},{/Meta}");
    const dialog = screen.getByRole("dialog", { name: "Settings" });
    await user.click(within(dialog).getByRole("button", { name: "Updates" }));
    await user.keyboard("{Meta>},{/Meta}");
    expect(within(screen.getByRole("dialog", { name: "Settings" })).getByRole("heading", { name: "Updates" })).toBeInTheDocument();
  });

  it("opens Workspaces after skipping setup, saves the leaders and remembers dismissal", async () => {
    const user = userEvent.setup();
    const calls = backend({ firstRun: true });
    const { unmount } = render(<App />);
    const setup = await screen.findByRole("dialog", { name: "Set up Nimble" });
    expect(within(setup).getByRole("heading", { name: "Welcome to Nimble" })).toBeInTheDocument();
    expect(screen.getByRole("navigation", { name: "Sections" })).toBeInTheDocument();
    await waitFor(() => expect(leaderRequests(calls, "load")).toHaveLength(1));
    await waitFor(() => expect(leaderRequests(calls, "status")).toHaveLength(1));
    await user.click(within(setup).getByRole("button", { name: "Skip setup" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Set up Nimble" })).not.toBeInTheDocument());
    expect(await screen.findByRole("heading", { name: "Keys" })).toBeVisible();
    expect(screen.getByText("You skipped setup. Nothing changed.")).toBeVisible();
    expect(screen.getByRole("button", { name: "Turn on with Quick start" })).toBeVisible();
    expect(within(sections()).getByRole("button", { name: "Workspaces" })).toHaveAttribute("aria-current", "page");
    expect(leaderRequests(calls, "saveConfig").length).toBeGreaterThan(0);

    unmount();
    backend({ firstRun: true });
    render(<App />);
    await ready("Ctrl+,");
    expect(await screen.findByRole("heading", { name: "Open a whole project in one go" })).toBeInTheDocument();
    expect(screen.queryByRole("dialog", { name: "Set up Nimble" })).not.toBeInTheDocument();
  });

  it("asks an existing user about statistics each time the window opens until they choose Continue", async () => {
    const user = userEvent.setup();
    const calls = backend({ statisticsConfirmed: false });
    render(<App />);
    const page = await screen.findByRole("dialog", { name: "Usage statistics" });
    expect(within(page).getByRole("heading", { name: "Help improve Nimble" })).toBeVisible();
    await user.click(within(page).getByRole("button", { name: "Close" }));
    expect(screen.queryByRole("dialog", { name: "Usage statistics" })).not.toBeInTheDocument();
    expect(calls.some(({ cmd }) => cmd === "confirm_statistics")).toBe(false);

    await act(() => emit(MAIN_SHOWN_EVENT));
    await screen.findByRole("dialog", { name: "Usage statistics" });
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog", { name: "Usage statistics" })).not.toBeInTheDocument();

    await act(() => emit(MAIN_SHOWN_EVENT));
    await screen.findByRole("dialog", { name: "Usage statistics" });
    await user.keyboard("{Enter}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Usage statistics" })).not.toBeInTheDocument());
    expect(calls.filter(({ cmd }) => cmd === "confirm_statistics").map(({ payload }) => payload)).toEqual([{ route: null }]);

    await act(() => emit(MAIN_SHOWN_EVENT));
    expect(screen.queryByRole("dialog", { name: "Usage statistics" })).not.toBeInTheDocument();
  });

  it("keeps the window out of the layout while it asks about statistics", async () => {
    const user = userEvent.setup();
    const calls = backend({ statisticsConfirmed: false });
    render(<App />);
    const page = await screen.findByRole("dialog", { name: "Usage statistics" });
    await waitFor(() => expect(standalone(calls)).toBe(true));
    await user.click(within(page).getByRole("button", { name: "Continue" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Usage statistics" })).not.toBeInTheDocument());
    await waitFor(() => expect(standalone(calls)).toBe(false));
  });

  it("keeps the window out of the layout during setup", async () => {
    const user = userEvent.setup();
    const calls = backend({ firstRun: true });
    render(<App />);
    const skip = await screen.findByRole("button", { name: "Skip setup" });
    await waitFor(() => expect(standalone(calls)).toBe(true));
    await user.click(skip);
    await waitFor(() => expect(standalone(calls)).toBe(false));
  });

  it("asks about statistics the next time the window opens after setup is skipped", async () => {
    const user = userEvent.setup();
    backend({ firstRun: true, statisticsConfirmed: false });
    render(<App />);
    await user.click(await screen.findByRole("button", { name: "Skip setup" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Set up Nimble" })).not.toBeInTheDocument());
    expect(screen.queryByRole("dialog", { name: "Usage statistics" })).not.toBeInTheDocument();
    await act(() => emit(MAIN_SHOWN_EVENT));
    expect(await screen.findByRole("dialog", { name: "Usage statistics" })).toBeVisible();
  });

  it("doesn't open setup for someone who already has leaders or Benches", async () => {
    backend({ platform: "macos" });
    localStorage.removeItem("nimble.setupDismissed");
    render(<App />);
    await ready("⌘ ,");
    expect(await screen.findByRole("navigation", { name: "Sections" })).toBeVisible();
    expect(screen.queryByRole("dialog", { name: "Set up Nimble" })).not.toBeInTheDocument();
  });

  it("never holds your keys at startup once setup is finished", async () => {
    vi.spyOn(document, "hasFocus").mockReturnValue(true);
    const finished = backend({ liveWorkspaces: NOT_MANAGING });
    localStorage.removeItem("nimble.setupDismissed");
    const { unmount } = render(<App />);
    await ready("Ctrl+,");
    expect(await screen.findByRole("navigation", { name: "Sections" })).toBeVisible();
    expect(keyHolds(finished)).toEqual([]);
    unmount();

    const unfinished = backend({ firstRun: true, liveWorkspaces: NOT_MANAGING });
    render(<App />);
    await screen.findByRole("dialog", { name: "Set up Nimble" });
    await waitFor(() => expect(keyHolds(unfinished)).toContain(true));
  });

  it("shows every key when the cheat sheet command runs and hides it when it runs again", async () => {
    backend();
    render(<App />);
    await ready("Ctrl+,");
    await act(() => emit(SHOW_KEYS_EVENT, { toggle: true }));
    expect(await screen.findByRole("dialog", { name: "Your keys" })).toBeVisible();
    expect(screen.getByRole("searchbox", { name: "Find a key or action" })).toHaveFocus();
    await act(() => emit(SHOW_KEYS_EVENT, { toggle: true }));
    expect(screen.queryByRole("dialog", { name: "Your keys" })).not.toBeInTheDocument();
  });

  it("shows the cheat sheet over Settings and gives Settings the keyboard back", async () => {
    const user = userEvent.setup();
    backend();
    render(<App />);
    await ready("Ctrl+,");
    await user.keyboard("{Control>},{/Control}");
    const settings = screen.getByRole("dialog", { name: "Settings" });
    await act(() => emit(SHOW_KEYS_EVENT, { toggle: true }));
    const sheet = await screen.findByRole("dialog", { name: "Your keys" });
    expect(settings.compareDocumentPosition(sheet) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog", { name: "Your keys" })).not.toBeInTheDocument();
    expect(settings).toContainElement(document.activeElement as HTMLElement);
  });

  it("puts the cheat sheet away for Settings, a rule from a window and the bar's pages", async () => {
    const user = userEvent.setup();
    backend({ platform: "macos", liveWorkspaces: NOT_MANAGING });
    render(<App />);
    await ready("⌘ ,");
    const sheet = () => screen.queryByRole("dialog", { name: "Your keys" });
    const show = async () => {
      await act(() => emit(SHOW_KEYS_EVENT, { toggle: false }));
      expect(sheet()).toBeInTheDocument();
    };
    await show();
    await act(() => emit(BAR_OPEN_WORKSPACES_EVENT));
    expect(sheet()).not.toBeInTheDocument();
    await show();
    await act(() => emit(BAR_OPEN_BENCHES_EVENT, null));
    expect(sheet()).not.toBeInTheDocument();
    await show();
    await user.keyboard("{Meta>},{/Meta}");
    expect(sheet()).not.toBeInTheDocument();
    expect(screen.getByRole("dialog", { name: "Settings" })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await show();
    await act(() => emit(RULE_FROM_WINDOW_EVENT, { appName: "Rider", title: "Settings", kind: "dialog", placedBy: [] }));
    expect(sheet()).not.toBeInTheDocument();
  });

  it("keeps the cheat sheet closed until setup reaches Done, then shows it on top", async () => {
    const user = userEvent.setup();
    backend({ firstRun: true });
    render(<App />);
    await ready("Ctrl+,");
    const setup = await screen.findByRole("dialog", { name: "Set up Nimble" });
    await act(() => emit(SHOW_KEYS_EVENT, { toggle: true }));
    expect(screen.queryByRole("dialog", { name: "Your keys" })).not.toBeInTheDocument();
    await user.click(within(setup).getByRole("button", { name: "Quick start" }));
    await continueFromStatistics(user);
    expect(await screen.findByRole("heading", { name: "You’re set" })).toBeVisible();
    expect(screen.queryByRole("dialog", { name: "Your keys" })).not.toBeInTheDocument();
    await act(() => emit(SHOW_KEYS_EVENT, { toggle: true }));
    const sheet = await screen.findByRole("dialog", { name: "Your keys" });
    expect(sheet.parentElement).toHaveClass("top");
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog", { name: "Your keys" })).not.toBeInTheDocument();
    expect(screen.getByRole("dialog", { name: "Set up Nimble" })).toBeInTheDocument();
  });

  it("remembers skipping setup when the configuration can't be saved", async () => {
    const user = userEvent.setup();
    backend({ firstRun: true, saveFails: true });
    const { unmount } = render(<App />);
    const setup = await screen.findByRole("dialog", { name: "Set up Nimble" });
    await ready("Ctrl+,");
    await user.click(within(setup).getByRole("button", { name: "Skip setup" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Set up Nimble" })).not.toBeInTheDocument());

    unmount();
    backend({ firstRun: true, saveFails: true });
    render(<App />);
    await ready("Ctrl+,");
    expect(screen.queryByRole("dialog", { name: "Set up Nimble" })).not.toBeInTheDocument();
  });

  it("opens the main Workspaces page after setup, even when it was started from Keys", async () => {
    const user = userEvent.setup();
    backend({ firstRun: true, liveWorkspaces: NOT_MANAGING });
    render(<App />);
    await ready("Ctrl+,");
    await user.click(await screen.findByRole("button", { name: "Skip setup" }));
    await user.click(await screen.findByRole("button", { name: "Turn on with Quick start" }));
    await continueFromStatistics(user);
    expect(await screen.findByRole("heading", { name: "You’re set" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Go to Workspaces" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Set up Nimble" })).not.toBeInTheDocument());
    expect(within(sections()).getByRole("button", { name: "Workspaces" })).toHaveAttribute("aria-current", "page");
    expect(screen.queryByRole("heading", { name: "Keys" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: /^Displays/ })).toHaveAttribute("aria-current", "page");
  });

  it("goes to the page first-run setup ends on", async () => {
    const user = userEvent.setup();
    backend({ firstRun: true });
    render(<App />);
    await ready("Ctrl+,");
    await user.click(await screen.findByRole("button", { name: "Quick start" }));
    await continueFromStatistics(user);
    expect(await screen.findByRole("heading", { name: "You’re set" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Open Nimble" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Set up Nimble" })).not.toBeInTheDocument());
    expect(within(sections()).getByRole("button", { name: "Leader Cuts" })).toHaveAttribute("aria-current", "page");
  });

  it("creates a Workspace and finds it again after returning from Benches", async () => {
    const user = userEvent.setup();
    const calls = backend();
    render(<App />);
    await user.click(within(sections()).getByRole("button", { name: "Workspaces" }));
    expect(await screen.findByRole("heading", { name: "Make your first Workspace" })).toBeVisible();
    await user.click(screen.getByRole("button", { name: "New Workspace" }));
    const dialog = within(screen.getByRole("dialog", { name: "New Workspace" }));
    await user.type(dialog.getByRole("textbox", { name: "Name" }), "Research");
    await user.click(dialog.getByRole("button", { name: "Create" }));
    const workspace = () => within(screen.getByRole("navigation", { name: "Workspaces page" })).getByRole("button", { name: /^Research/ });
    await waitFor(() => expect(workspace()).toBeVisible());

    await user.click(within(sections()).getByRole("button", { name: "Benches" }));
    expect(await screen.findByRole("heading", { name: "Open a whole project in one go" })).toBeVisible();
    const reload = calls.length;
    await user.click(within(sections()).getByRole("button", { name: "Workspaces" }));
    await waitFor(() => expect(workspace()).toBeVisible());
    expect(calls.slice(reload)).toContainEqual({ cmd: "live_workspace_request", payload: { request: { kind: "load" } } });
    await user.click(workspace());
    expect(await screen.findByRole("button", { name: "Rename Research" })).toBeVisible();
  });

  it("never opens anything for an update a check found, but offers it in the toolbar", async () => {
    const user = userEvent.setup();
    backend({ update: "0.5.0" });
    render(<App />);
    const chip = await screen.findByRole("button", { name: "Update available: Nimble 0.5.0" });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();

    await user.click(chip);
    const dialog = screen.getByRole("dialog", { name: "Updates" });
    expect(within(dialog).getByText("Nimble 0.5.0 is available")).toBeInTheDocument();
    expect(within(dialog).getByRole("region", { name: "Changes in 0.5.0" })).toHaveTextContent("Choose a text size");
    await user.click(within(dialog).getByRole("button", { name: "Later" }));
    expect(screen.queryByRole("dialog", { name: "Updates" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Update available: Nimble 0.5.0" })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Settings" }));
    await user.click(within(screen.getByRole("dialog", { name: "Settings" })).getByRole("button", { name: "Updates" }));
    expect(screen.getByText("Nimble 0.5.0 is available")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Install…" }));
    expect(screen.getByRole("dialog", { name: "Updates" })).toBeInTheDocument();
  });

  it("keeps focus in the update dialog instead of opening Settings behind it with Ctrl+,", async () => {
    const user = userEvent.setup();
    backend({ update: "0.5.0" });
    render(<App />);
    await user.click(await screen.findByRole("button", { name: "Update available: Nimble 0.5.0" }));
    const dialog = screen.getByRole("dialog", { name: "Updates" });
    await user.keyboard("{Control>},{/Control}");
    expect(screen.queryByRole("dialog", { name: "Settings" })).not.toBeInTheDocument();
    expect(dialog).toContainElement(document.activeElement as HTMLElement);
  });

  it("opens the Updates dialog for Check now in Settings", async () => {
    const user = userEvent.setup();
    backend({ update: null });
    render(<App />);
    await user.click(screen.getByRole("button", { name: "Settings" }));
    await user.click(within(screen.getByRole("dialog", { name: "Settings" })).getByRole("button", { name: "Updates" }));
    await user.click(await screen.findByRole("button", { name: "Check now" }));
    const dialog = screen.getByRole("dialog", { name: "Updates" });
    expect(await within(dialog).findByText("Nimble is up to date")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "OK" }));
    expect(screen.queryByRole("dialog", { name: "Updates" })).not.toBeInTheDocument();
    expect(screen.getByRole("dialog", { name: "Settings" })).toBeInTheDocument();
  });

  it("changes the text size with Ctrl +, - and 0, and Settings follows", async () => {
    const user = userEvent.setup();
    const calls = backend({ platform: "linux" });
    render(<App />);
    await ready("Ctrl+,");
    await user.keyboard("{Control>}={/Control}");
    await user.keyboard("{Meta>}={/Meta}");
    await user.keyboard("{Control>}{Alt>}-{/Alt}{/Control}");
    await waitFor(() => expect(calls.filter((call) => call.cmd === "step_text_scale")).toHaveLength(1));
    await user.keyboard("{Control>},{/Control}");
    await user.click(within(screen.getByRole("dialog", { name: "Settings" })).getByRole("button", { name: "Appearance" }));
    await waitFor(() => expect(screen.getByRole("slider", { name: "Text size" })).toHaveValue("115"));
    await user.keyboard("{Control>}-{/Control}");
    await waitFor(() => expect(screen.getByRole("slider", { name: "Text size" })).toHaveValue("110"));
    await user.keyboard("{Control>}0{/Control}");
    const field = document.createElement("input");
    document.body.append(field);
    field.addEventListener("keydown", (event) => event.preventDefault());
    field.focus();
    await user.keyboard("{Control>}-{/Control}");
    field.remove();
    expect(calls.filter((call) => call.cmd === "step_text_scale").map((call) => call.payload)).toEqual([
      { step: "bigger" },
      { step: "smaller" },
      { step: "reset" },
    ]);
  });

  it("shows a text size changed in the configuration in Settings", async () => {
    const user = userEvent.setup();
    let scale = 110;
    backend({ platform: "linux", savedScale: () => scale });
    render(<App />);
    await ready("Ctrl+,");
    await user.keyboard("{Control>},{/Control}");
    await user.click(within(screen.getByRole("dialog", { name: "Settings" })).getByRole("button", { name: "Appearance" }));
    expect(screen.getByRole("slider", { name: "Text size" })).toHaveValue("110");
    scale = 130;
    await act(() => emit(CONFIG_CHANGED_EVENT, { file: "settings.toml" }));
    await waitFor(() => expect(screen.getByRole("slider", { name: "Text size" })).toHaveValue("130"));
  });

  it("says why a text size key couldn't save the new size", async () => {
    const user = userEvent.setup();
    backend({ platform: "linux", textScaleFails: true });
    render(<App />);
    await ready("Ctrl+,");
    await user.keyboard("{Control>}={/Control}");
    expect(await screen.findByText(/Couldn't change the text size: .*settings\.toml is read-only/)).toBeVisible();
  });

  it("offers nothing when Nimble is up to date", async () => {
    const user = userEvent.setup();
    backend({ update: null });
    render(<App />);
    await user.click(screen.getByRole("button", { name: "Settings" }));
    await user.click(within(screen.getByRole("dialog", { name: "Settings" })).getByRole("button", { name: "Updates" }));
    expect(await screen.findByText("Up to date")).toBeInTheDocument();
    expect(screen.queryByRole("dialog", { name: "Updates" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Update available/ })).not.toBeInTheDocument();
  });

  it("shows the version and channel right of Settings in both views, which opens Updates", async () => {
    const user = userEvent.setup();
    const calls = backend({ update: null });
    render(<App />);
    const badge = await screen.findByRole("button", { name: "Nimble 0.4.0, Stable channel" });
    expect(screen.getByRole("button", { name: "Settings" }).nextElementSibling).toBe(badge);
    await user.click(within(sections()).getByRole("button", { name: "Leader Cuts" }));
    expect(await screen.findByRole("heading", { name: "Leader Cuts" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Settings" }).nextElementSibling).toBe(screen.getByRole("button", { name: "Nimble 0.4.0, Stable channel" }));
    await user.click(screen.getByRole("button", { name: "Nimble 0.4.0, Stable channel" }));
    const dialog = screen.getByRole("dialog", { name: "Settings" });
    expect(within(dialog).getByRole("heading", { name: "Updates" })).toBeInTheDocument();
    await user.click(within(dialog).getByRole("radio", { name: "Edge" }));
    expect(await screen.findByRole("button", { name: "Nimble 0.4.0, Edge channel" })).toBeInTheDocument();
    expect(calls).toContainEqual({ cmd: "set_update_channel", payload: { channel: "edge" } });
    await waitFor(() => expect(calls.filter((call) => call.cmd === "check_update")).toHaveLength(2));
  });
});
