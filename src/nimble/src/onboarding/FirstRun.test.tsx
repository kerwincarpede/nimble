import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent, { type UserEvent } from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { GnomeExtensionState } from "../app/gnomeExtension";
import { HostContext, type Host } from "../app/platform";
import type { View } from "../app/Toolbar";
import type { StatisticsStatus } from "../statistics/api";
import { newLeader, type HyperConfig, type Leader, type LeaderConfig, type LeaderStatus } from "../leader/types";
import { LeadersContext, useLeaderStore } from "../leader/useLeaders";
import type { ManagementStatus, NamedWorkspace, WorkspaceSnapshot } from "../live-workspaces/api";
import type { TilingSettings } from "../live-workspaces/tiling";
import type { KeyLayout, Permissions } from "../runtime/types";
import { mockBarSettings, ownerSetup } from "../test/mockBarSettings";
import { applyWorkspaceEdit } from "../test/mockWorkspaceConfig";
import { mockCommands, type CommandCall } from "../test/mockCommands";
import { forgetAppIcons } from "../workspace/appIcons";
import { forgetInstalledApps } from "../workspace/apps";
import { useWorkspaceStore, WorkspacesContext } from "../workspace/useWorkspaces";
import { choose } from "../test/choose";
import { replaceText } from "../test/replaceText";
import { dismissSetup, setupDismissed, setupResumes, tileLater, tilesLater } from "./dismissed";
import FirstRun, { type SetupStart } from "./FirstRun";
import { appItem } from "./setup";

const MAC: Host = { platform: "macos", wayland: false };
const BAR = { showsBar: true, menuBar: false, reservesSpace: true };
const WINDOWS: Host = { platform: "windows", wayland: false, bar: BAR };
const X11: Host = { platform: "linux", wayland: false, bar: BAR };
const WAYLAND: Host = { platform: "linux", wayland: true };
const LAYOUT: KeyLayout = { labels: {}, missing: [], modifierTypes: false, question: null, gnome: false, places: {}, recorded: {} };
const APPS = ["Calendar", "Firefox", "Terminal"].map((name) => ({ name, app: { name } }));

const FIREFOX_ICON = "data:image/png;base64,AA==";

const row = (name: string, id = name): NamedWorkspace => ({ id, name, color: null, displays: [], keys: [], benches: [], commands: [], enter: [], leave: [] });

interface Options {
  layout?: Partial<KeyLayout>;
  permissions?: Permissions;
  listens?: boolean;
  extension?: GnomeExtensionState;
  ownership?: ManagementStatus["ownership"];
  portal?: LeaderStatus["portal"];
  leaders?: Leader[];
  hyper?: Partial<HyperConfig>;
  managing?: boolean;
  running?: string[];
  windows?: Promise<void>;
  hidesWindows?: boolean;
  workspaces?: NamedWorkspace[];
  restartFails?: boolean;
  statistics?: Partial<StatisticsStatus>;
  confirmFails?: boolean;
  menuBarHides?: boolean;
  menuBarRefuses?: boolean;
}

function backend(options: Options = {}) {
  const state = {
    permissions: options.permissions ?? { accessibility: "notNeeded", inputMonitoring: "notNeeded" } as Permissions,
    listens: options.listens ?? true,
    extension: options.extension ?? { state: "notNeeded" } as GnomeExtensionState,
    leaders: { leaders: options.leaders ?? [] } as LeaderConfig,
    recording: false,
    hyper: { enabled: false, key: "capsLock", quickPress: "none", includeShift: false, secureInput: false, ...options.hyper } as HyperConfig,
    statistics: { confirmed: false, share: true, doNotTrack: false, sends: true, ...options.statistics } as StatisticsStatus,
    hyperError: null as string | null,
    opened: [] as string[],
  };
  const leaderStatus = (): LeaderStatus => ({
    error: null, suggestions: ["Control+Alt+Space"], nativeInput: state.listens, portal: options.portal ?? { state: "notUsed" },
    hyper: { supported: true, active: false, error: state.hyperError, ...state.hyper },
  });
  const bar = mockBarSettings({ ...ownerSetup(), enabled: false, menuBarAutoHide: !!options.menuBarHides });
  let revision = 1;
  let value: WorkspaceSnapshot = {
    folder: "/test/nimble", revision: "r1", upgraded: false, upgradeError: null, problem: null, notice: null, benches: [],
    workspaces: options.workspaces ?? [], overlay: "", tiling: null, leaderKeys: [],
    status: { ownership: options.ownership ?? (options.managing ? "manager" : "disabled"), enabled: !!options.managing, permission: true, workspaceMode: "focus", displays: [] },
  };
  const bump = (change: Partial<WorkspaceSnapshot>) => (value = { ...value, ...change, revision: `r${++revision}` });
  const calls = mockCommands({
    gnome_extension: () => state.extension,
    bar_settings: (request) => {
      if (options.menuBarRefuses && request.hideMenuBar) throw new Error("macOS didn't change the menu bar.");
      return bar.handler(request);
    },
    statistics: () => state.statistics,
    statistics_preview: ({ route }) => JSON.stringify({ schema: 1, setup: { route: route ?? "unknown" } }, null, 2),
    set_share_statistics: ({ share }) => {
      state.statistics = { ...state.statistics, share };
      return null;
    },
    confirm_statistics: () => {
      if (options.confirmFails) throw new Error("Could not save your choice: the disk is full");
      state.statistics = { ...state.statistics, confirmed: true };
      return null;
    },
    gnome_extension_install: () => (state.extension = { state: "signInNeeded" } as GnomeExtensionState),
    "plugin:process|restart": () => {
      if (options.restartFails) throw new Error("Nimble couldn’t restart.");
      return null;
    },
    live_workspace_request: ({ request }) => {
      switch (request.kind) {
        case "load": return value;
        case "status": return value.status;
        case "recordKeys":
          state.recording = request.recording;
          return null;
        case "edit": {
          expect(request.basedOn).toBe(value.revision);
          return bump(applyWorkspaceEdit(value, request.edit));
        }
        case "manage": {
          if (request.action === "disable") return bump({ status: { ...value.status, enabled: false, ownership: "disabled" } });
          if (request.action !== "enable") throw new Error(`Unexpected ${JSON.stringify(request.action)}`);
          if (value.status.ownership === "unsupported") throw new Error("unsupported");
          if (state.permissions.accessibility === "needed" || (state.extension.state !== "ready" && state.extension.state !== "notNeeded")) throw new Error("permissionRequired");
          return bump({ status: { ...value.status, enabled: true, ownership: "manager" } });
        }
        default: throw new Error(`Unexpected live ${request.kind}`);
      }
    },
    runtime_request: ({ request }) => {
      switch (request.kind) {
        case "keyLayout": return { ...LAYOUT, ...options.layout };
        case "permissions": return state.permissions;
        case "openPermission":
          state.permissions = { ...state.permissions, [request.which]: "allowed" };
          return null;
        case "prepareRestart":
        case "showWindow":
        case "signOut": return null;
        case "saveNamespace":
          expect(request.basedOn).toBe(value.revision);
          bump({ tiling: request.value as TilingSettings });
          return { revision: value.revision };
        default: throw new Error(`Unexpected runtime ${request.kind}`);
      }
    },
    leader_request: ({ request }) => {
      switch (request.kind) {
        case "load": return { config: state.leaders, revision: "r1", recoveredFrom: null };
        case "status": return leaderStatus();
        case "saveConfig":
          state.leaders = request.config;
          bump({ leaderKeys: request.config.leaders.filter(({ trigger }) => trigger.mode === "shortcut").map(({ name, trigger }) => ({ name, key: trigger.key })) });
          return { revision: "r2" };
        case "recordTrigger": return null;
        case "open":
          state.opened.push(request.leaderId);
          return null;
        case "setHyper": {
          const { kind, ...config } = request;
          expect(kind).toBe("setHyper");
          state.hyper = config;
          return { supported: true, active: !state.hyperError, error: state.hyperError, ...config };
        }
        default: throw new Error(`Unexpected leader ${request.kind}`);
      }
    },
    workspace_request: async ({ request }) => {
      switch (request.kind) {
        case "displays": return { platform: "macos", displays: [], wayland: false, unavailable: null };
        case "load": return { folder: "/test/nimble", revision: "w1", recoveredFrom: null, config: { profiles: [] }, profileErrors: {} };
        case "openWindows":
          await options.windows;
          if (options.hidesWindows) return { available: false, reason: "Allow Accessibility", displays: [], windows: [] };
          return { available: true, reason: null, displays: [], windows: (options.running ?? []).map((appName) => ({ appName, app: { name: appName } })) } as never;
        case "apps": return APPS as never;
        case "appIcons": return request.apps.map((app) => (app as unknown as { name: string }).name === "Firefox" ? FIREFOX_ICON : null);
        default: throw new Error(`Unexpected workspace ${request.kind}`);
      }
    },
  });
  return { calls, state, bar, snapshot: () => value };
}

function Harness({ start, onDone, onSettled }: { start?: SetupStart; onDone: (next: View, keys?: boolean) => void; onSettled: () => void }) {
  const leaders = useLeaderStore();
  const workspaces = useWorkspaceStore();
  return (
    <WorkspacesContext.Provider value={workspaces}>
      <LeadersContext.Provider value={leaders}><FirstRun start={start} onDone={onDone} onSettled={onSettled} /></LeadersContext.Provider>
    </WorkspacesContext.Provider>
  );
}

/** Opens setup on a Mac and puts off its first permissions dialog. */
async function showLater(user: UserEvent) {
  const shown = await show(MAC);
  await user.click(await screen.findByRole("button", { name: "Not now" }));
  return shown;
}

async function show(host: Host, start?: SetupStart) {
  const onDone = vi.fn<(next: View, keys?: boolean) => void>();
  const onSettled = vi.fn();
  const view = render(<HostContext.Provider value={host}><Harness start={start} onDone={onDone} onSettled={onSettled} /></HostContext.Provider>);
  await screen.findByRole("dialog", { name: "Set up Nimble" });
  return { onDone, onSettled, ...view };
}

const setup = () => within(screen.getByRole("dialog", { name: "Set up Nimble" }));
const heading = (name: string) => screen.findByRole("heading", { name });
const press = (user: UserEvent, name: string | RegExp) => user.click(setup().getByRole("button", { name }));
const helpImprove = async (user: UserEvent) => {
  await heading("Help improve Nimble");
  await press(user, /^Continue/);
};
const sent = (calls: CommandCall[], kind: string) => calls.filter(({ payload }) => (payload as { request?: { kind: string } } | undefined)?.request?.kind === kind);
const allowDialog = async () => within(await screen.findByRole("dialog", { name: "Allow Nimble to work" }));
const restarts = (calls: CommandCall[]) => calls.filter(({ cmd }) => cmd === "plugin:process|restart");
const NOTHING_ALLOWED: Permissions = { accessibility: "needed", inputMonitoring: "needed" };
const direct = (tiling: TilingSettings | null) => tiling?.shortcuts?.direct ?? {};

describe("FirstRun", () => {
  beforeEach(() => {
    localStorage.clear();
    forgetInstalledApps();
    forgetAppIcons();
  });

  it.each([["Windows", WINDOWS], ["X11", X11]])("sets up tiling, four Workspaces, keys and a leader in one click on %s", async (_, host) => {
    const user = userEvent.setup();
    const { snapshot, state, bar } = backend();
    const { onDone } = await show(host);
    await heading("Welcome to Nimble");
    await press(user, "Quick start");
    await helpImprove(user);
    await heading("You’re set");
    expect(snapshot().workspaces.map(({ name }) => name)).toEqual(["1", "2", "3", "4"]);
    expect(snapshot().tiling?.layout).toBe("tiles");
    expect(Object.values(direct(snapshot().tiling))).toEqual(expect.arrayContaining(["focus left", "move right"]));
    expect(snapshot().status.enabled).toBe(true);
    expect(bar.requests).toEqual([{ enabled: true }]);
    expect(screen.queryByText(/menu bar/)).not.toBeInTheDocument();
    expect(state.leaders.leaders).toHaveLength(1);
    expect(state.leaders.leaders[0].items).toEqual([]);
    expect(screen.queryByRole("dialog", { name: "Allow Nimble to work" })).not.toBeInTheDocument();
    expect(setupResumes()).toBe(true);
    await press(user, /^Go to Workspaces/);
    expect(onDone).toHaveBeenCalledWith("live-workspaces", false);
    expect(setupDismissed()).toBe(true);
    expect(setupResumes()).toBe(false);
  });

  describe("the Workspace bar", () => {
    const toWorkspaces = async (user: UserEvent) => {
      await press(user, /^Set it up my way/);
      await press(user, /^Continue/);
      await press(user, /^Continue/);
      await heading("Name your Workspaces");
    };
    const toDone = async (user: UserEvent) => {
      await press(user, /^Continue/);
      await heading("Leader and apps");
      await press(user, /^Finish/);
      await helpImprove(user);
      await heading("You’re set");
    };

    it("replaces the menu bar on a new Mac, and says so before and after", async () => {
      const user = userEvent.setup();
      const { bar } = backend();
      await show(MAC);
      expect(await setup().findByText("The Workspace bar in place of the menu bar")).toBeVisible();
      await press(user, "Quick start");
      await helpImprove(user);
      await heading("You’re set");
      expect(bar.setup()).toMatchObject({ enabled: true, menuBarAutoHide: true });
      expect(setup().getByText(/Move the pointer to the top of the screen to see it/)).toBeVisible();
    });

    it("doesn't mention a menu bar that already hides", async () => {
      const user = userEvent.setup();
      const { bar } = backend({ menuBarHides: true });
      await show(MAC);
      expect(await setup().findByText("The Workspace bar to switch between them")).toBeVisible();
      await toWorkspaces(user);
      expect(setup().queryByRole("switch", { name: "Hide the menu bar" })).not.toBeInTheDocument();
      await toDone(user);
      expect(bar.setup()).toMatchObject({ enabled: true, menuBarAutoHide: true });
      expect(bar.setup().menuBarHiddenByNimble).toBeFalsy();
      expect(setup().queryByText(/menu bar/)).not.toBeInTheDocument();
    });

    it("stays off, and leaves the menu bar alone, when it is turned off", async () => {
      const user = userEvent.setup();
      const { bar } = backend();
      await show(MAC);
      await toWorkspaces(user);
      expect(setup().getByText("Skipping makes 4 Workspaces, shows the Workspace bar and hides the menu bar.")).toBeVisible();
      await user.click(setup().getByRole("switch", { name: "Show the Workspace bar" }));
      expect(setup().queryByRole("switch", { name: "Hide the menu bar" })).not.toBeInTheDocument();
      await toDone(user);
      expect(bar.requests).toEqual([]);
      expect(setup().queryByText(/menu bar/)).not.toBeInTheDocument();
    });

    it("offers to hide the menu bar at the end when it was kept", async () => {
      const user = userEvent.setup();
      const { bar } = backend();
      await show(MAC);
      await toWorkspaces(user);
      await user.click(setup().getByRole("switch", { name: "Hide the menu bar" }));
      await toDone(user);
      expect(bar.setup()).toMatchObject({ enabled: true, menuBarAutoHide: false });
      await press(user, "Hide the menu bar");
      expect(await setup().findByText(/Move the pointer to the top of the screen to see it/)).toBeVisible();
      expect(bar.setup().menuBarAutoHide).toBe(true);
      expect(await heading("You’re set")).toHaveFocus();
    });

    it("finishes when macOS won't hide the menu bar, and points to System Settings", async () => {
      const user = userEvent.setup();
      const { bar } = backend({ menuBarRefuses: true });
      await show(MAC);
      await press(user, "Quick start");
      await helpImprove(user);
      await heading("You’re set");
      await press(user, "Hide the menu bar");
      await user.click(await setup().findByRole("button", { name: "Open System Settings" }));
      expect(bar.requests).toContainEqual({ openMenuBarSettings: true });
    });

    it("stays off when windows are left alone", async () => {
      const user = userEvent.setup();
      const { bar } = backend();
      await show(MAC);
      await press(user, /^Set it up my way/);
      await user.click(screen.getByRole("radio", { name: "Leave my windows alone" }));
      await press(user, /^Continue/);
      await heading("Choose a key style");
      await toDone(user);
      expect(bar.requests).toEqual([]);
    });
  });

  it("goes through every step with Enter and saves the names and app keys chosen", async () => {
    const user = userEvent.setup();
    const { snapshot, state } = backend();
    await show(WINDOWS);
    await press(user, /^Set it up my way/);
    expect(await heading("How should windows open?")).toHaveFocus();
    await user.keyboard("{Enter}");
    await heading("Choose a key style");
    await user.click(screen.getByRole("radio", { name: /^Vim/ }));
    await user.keyboard("{Enter}");
    await heading("Name your Workspaces");
    const second = screen.getByRole("textbox", { name: "Workspace 2" });
    await user.clear(second);
    await user.type(second, "1{Enter}");
    expect(screen.getByRole("alert")).toHaveTextContent("Give each Workspace a different name.");
    await user.clear(second);
    await user.type(second, "Web{Enter}");
    await heading("Leader and apps");
    await user.click(await screen.findByRole("checkbox", { name: /Firefox/ }));
    await press(user, /^Finish/);
    await helpImprove(user);
    await heading("You’re set");
    expect(snapshot().workspaces.map(({ name }) => name)).toEqual(["1", "Web", "3", "4"]);
    expect(state.leaders.leaders[0].items.map(({ key }) => key)).toEqual(["f"]);
    expect(snapshot().status.enabled).toBe(true);
  });

  it("adds the app found when Enter is pressed in the search, instead of finishing setup", async () => {
    const user = userEvent.setup();
    const { state } = backend({ ownership: "unsupported" });
    await show(WAYLAND);
    await press(user, /^Set it up my way/);
    await heading("Leader and apps");
    const firefox = await screen.findByRole("checkbox", { name: /Firefox/ });
    expect(firefox).not.toBeChecked();
    await user.type(screen.getByRole("searchbox", { name: "Search installed apps" }), "firef{Enter}");
    expect(await heading("Leader and apps")).toBeVisible();
    expect(screen.getByRole("checkbox", { name: /Firefox/ })).toBeChecked();
    await press(user, /^Finish/);
    await helpImprove(user);
    expect(state.leaders.leaders[0].items).toHaveLength(1);
  });

  it("shows each app's own icon, and initials for an app without one", async () => {
    const user = userEvent.setup();
    backend({ ownership: "unsupported" });
    await show(WAYLAND);
    await press(user, /^Set it up my way/);
    await heading("Leader and apps");
    const apps = within(screen.getByRole("list", { name: "Apps" }));
    const app = async (name: string) => (await apps.findByRole("checkbox", { name: new RegExp(name) })).closest("li");
    const firefox = await app("Firefox");
    await waitFor(() => expect(firefox?.querySelector("img")).toHaveAttribute("src", FIREFOX_ICON));
    expect(within((await app("Calendar"))!).getByText("Ca")).toBeInTheDocument();
  });

  describe("the running apps", () => {
    const toApps = async (user: UserEvent) => {
      await press(user, /^Set it up my way/);
      for (let step = 0; step < 3; step += 1) await press(user, /^Continue/);
      await heading("Leader and apps");
    };

    it("says it selected them only while one is still ticked", async () => {
      const user = userEvent.setup();
      backend({ running: ["Firefox"] });
      await show(WINDOWS);
      await toApps(user);
      expect(screen.getByRole("checkbox", { name: /Firefox/ })).toBeChecked();
      expect(screen.getByText("We selected running apps for you.")).toBeVisible();
      await user.click(screen.getByRole("checkbox", { name: /Firefox/ }));
      expect(screen.queryByText("We selected running apps for you.")).not.toBeInTheDocument();
      await user.click(screen.getByRole("checkbox", { name: /Terminal/ }));
      expect(screen.queryByText("We selected running apps for you.")).not.toBeInTheDocument();
      expect(screen.getByText("Running now")).toBeVisible();
    });

    it("doesn't say it selected apps that were found after the step opened", async () => {
      const user = userEvent.setup();
      let found = () => {};
      backend({ running: ["Firefox"], windows: new Promise((resolve) => { found = resolve; }) });
      await show(WINDOWS);
      await toApps(user);
      expect(screen.queryByText(/No apps are running/)).not.toBeInTheDocument();
      await act(async () => found());
      expect(await screen.findByRole("img", { name: "Running" })).toBeInTheDocument();
      expect(screen.getByRole("checkbox", { name: /Firefox/ })).not.toBeChecked();
      expect(screen.queryByText("We selected running apps for you.")).not.toBeInTheDocument();
    });

    it("says nothing about running apps when the open windows can't be read", async () => {
      const user = userEvent.setup();
      backend({ permissions: NOTHING_ALLOWED, hidesWindows: true });
      await showLater(user);
      await toApps(user);
      expect(await screen.findByRole("checkbox", { name: /Firefox/ })).toBeInTheDocument();
      expect(screen.getByText("Here are some installed apps.")).toBeVisible();
      expect(screen.queryByText(/No apps are running/)).not.toBeInTheDocument();
    });

    it("says when no apps are running", async () => {
      const user = userEvent.setup();
      backend();
      await show(WINDOWS);
      await toApps(user);
      expect(await screen.findByText("No apps are running. Here are some installed apps.")).toBeVisible();
    });
  });

  it("offers Snap keys when windows are left alone and never turns management on", async () => {
    const user = userEvent.setup();
    const { snapshot, calls } = backend();
    await show(WINDOWS);
    await press(user, /^Set it up my way/);
    await user.click(screen.getByRole("radio", { name: "Leave my windows alone" }));
    await press(user, /^Continue/);
    await heading("Choose a key style");
    expect(screen.queryByRole("radio", { name: /^Vim/ })).not.toBeInTheDocument();
    await press(user, /^Continue/);
    await heading("Leader and apps");
    await press(user, /^Finish/);
    await helpImprove(user);
    await heading("You’re set");
    expect(Object.values(direct(snapshot().tiling))).toEqual(expect.arrayContaining(["snap left", "snap right"]));
    expect(snapshot().workspaces).toEqual([]);
    expect(sent(calls, "manage")).toEqual([]);
  });

  it("lists what Quick start sets, whatever was chosen before going back", async () => {
    const user = userEvent.setup();
    backend();
    await show(MAC);
    const listed = () => setup().getAllByRole("listitem").map((item) => item.textContent);
    const before = listed();
    expect(before[0]).toBe("Four Workspaces with the Tiles layout");
    await press(user, /^Set it up my way/);
    await user.click(setup().getByRole("radio", { name: "Leave my windows alone" }));
    await press(user, /^Back/);
    expect(listed()).toEqual(before);
  });

  it("leaves everything unset when every step is skipped, and says what each skip does", async () => {
    const user = userEvent.setup();
    const { snapshot, state } = backend();
    await show(WINDOWS);
    await press(user, /^Set it up my way/);
    expect(setup().getByText("Skipping leaves your windows as they are.")).toBeVisible();
    await press(user, "Skip this step");
    expect(setup().getByText("Skipping leaves window keys unset.")).toBeVisible();
    await press(user, "Skip this step");
    expect(setup().getByText("Skipping leaves the leader and app keys unset.")).toBeVisible();
    await press(user, "Skip this step");
    await helpImprove(user);
    await heading("You’re set");
    expect(snapshot()).toMatchObject({ tiling: null, workspaces: [], status: { enabled: false } });
    expect(state.leaders.leaders).toEqual([]);
    expect(setup().getByText(/No keys yet/)).toBeVisible();
  });

  it("keeps four numbered Workspaces when that step is skipped", async () => {
    const user = userEvent.setup();
    const { snapshot } = backend();
    await show(WINDOWS);
    await press(user, /^Set it up my way/);
    await press(user, /^Continue/);
    await press(user, /^Continue/);
    await heading("Name your Workspaces");
    await press(user, "Remove a Workspace");
    expect(setup().getByText("Skipping makes 4 numbered Workspaces and shows the Workspace bar.")).toBeVisible();
    await press(user, "Skip this step");
    await press(user, /^Finish/);
    await helpImprove(user);
    await heading("You’re set");
    expect(snapshot().workspaces).toHaveLength(4);
  });

  it("moves the sample windows with real keys while Nimble's own keys are held back", async () => {
    const user = userEvent.setup();
    const { state } = backend();
    await show(WINDOWS);
    await press(user, /^Set it up my way/);
    await press(user, /^Continue/);
    await heading("Choose a key style");
    await waitFor(() => expect(state.recording).toBe(true));
    const said = () => screen.getAllByRole("status").map(({ textContent }) => textContent).join(" ");
    const before = said();
    await user.keyboard("{Alt>}2{/Alt}");
    expect(said()).not.toBe(before);
    await press(user, /^Continue/);
    await waitFor(() => expect(state.recording).toBe(false));
  });

  it("gives Nimble's own keys back while its window is hidden or behind another app", async () => {
    const user = userEvent.setup();
    const { state } = backend();
    const inFront = vi.spyOn(document, "hasFocus").mockReturnValue(true);
    const shown = vi.spyOn(document, "visibilityState", "get").mockReturnValue("visible");
    try {
      await show(WINDOWS);
      await press(user, /^Set it up my way/);
      await press(user, /^Continue/);
      await heading("Choose a key style");
      await waitFor(() => expect(state.recording).toBe(true));
      inFront.mockReturnValue(false);
      act(() => void window.dispatchEvent(new Event("blur")));
      await waitFor(() => expect(state.recording).toBe(false));
      inFront.mockReturnValue(true);
      act(() => void window.dispatchEvent(new Event("focus")));
      await waitFor(() => expect(state.recording).toBe(true));
      shown.mockReturnValue("hidden");
      act(() => void document.dispatchEvent(new Event("visibilitychange")));
      await waitFor(() => expect(state.recording).toBe(false));
    } finally {
      inFront.mockRestore();
      shown.mockRestore();
    }
  });

  it("explains two-step setup where Nimble can't move windows", async () => {
    const user = userEvent.setup();
    const { snapshot, state } = backend({ ownership: "unsupported" });
    const { onDone } = await show(WAYLAND);
    expect(setup().getByText(/doesn’t let apps move windows/)).toBeVisible();
    await press(user, /^Set it up my way/);
    expect(screen.getByRole("list", { name: "Step 1 of 3: Leader and apps" })).toBeVisible();
    await press(user, /^Finish/);
    await helpImprove(user);
    await heading("You’re set");
    expect(snapshot().tiling).toBeNull();
    expect(state.leaders.leaders).toHaveLength(1);
    await press(user, /^Open Nimble/);
    expect(onDone).toHaveBeenCalledWith("leaders", false);
  });

  it("asks a new Mac for Accessibility before any choice, then restarts once it is allowed", async () => {
    const user = userEvent.setup();
    const { calls, state } = backend({ permissions: NOTHING_ALLOWED, listens: false });
    const { onDone, unmount } = await show(MAC);
    const dialog = await allowDialog();
    expect(setup().getByRole("heading", { name: "Welcome to Nimble" })).toBeVisible();
    expect(dialog.getByRole("status")).toHaveTextContent("Nimble needs Accessibility access before you start.");
    expect(dialog.getAllByRole("listitem")).toHaveLength(1);
    await waitFor(() => expect(dialog.getByRole("button", { name: "Open System Settings for Accessibility" })).toHaveFocus());
    expect(restarts(calls)).toHaveLength(0);
    await user.keyboard("{Enter}");
    await waitFor(() => expect(restarts(calls)).toHaveLength(1));
    expect(dialog.getByRole("status")).toHaveTextContent("Everything is allowed. Restarting Nimble…");
    expect(sent(calls, "prepareRestart")).toEqual([expect.objectContaining({ payload: { request: { kind: "prepareRestart", beforeSetup: true } } })]);
    expect(sent(calls, "saveConfig")).toHaveLength(0);
    expect(onDone).not.toHaveBeenCalled();
    expect(setupDismissed()).toBe(false);
    expect(sent(calls, "showWindow")).toHaveLength(0);
    unmount();

    state.permissions = { accessibility: "allowed", inputMonitoring: "allowed" };
    await show(MAC);
    await heading("Welcome to Nimble");
    expect(await setup().findByText("Sets all of this in one click.")).toBeVisible();
    expect(screen.queryByRole("dialog", { name: "Allow Nimble to work" })).not.toBeInTheDocument();
    expect(restarts(calls)).toHaveLength(1);
    expect(sent(calls, "showWindow")).toHaveLength(1);
  });

  it("restarts by itself when the permission is allowed outside Nimble", async () => {
    const { calls, state } = backend({ permissions: NOTHING_ALLOWED });
    await show(MAC);
    await allowDialog();
    state.permissions = { accessibility: "allowed", inputMonitoring: "allowed" };
    act(() => void window.dispatchEvent(new Event("focus")));
    await waitFor(() => expect(restarts(calls)).toHaveLength(1));
  });

  it("asks for Input Monitoring alone where macOS wants it besides Accessibility", async () => {
    const user = userEvent.setup();
    const { calls } = backend({ permissions: { accessibility: "allowed", inputMonitoring: "needed" } });
    await show(MAC);
    const dialog = await allowDialog();
    expect(dialog.getByRole("status")).toHaveTextContent("Nimble needs Input Monitoring access before you start.");
    await user.click(dialog.getByRole("button", { name: "Open System Settings for Input Monitoring" }));
    await waitFor(() => expect(restarts(calls)).toHaveLength(1));
  });

  it("offers Restart after opening System Settings, in case macOS hides the change", async () => {
    const user = userEvent.setup();
    const { calls, state } = backend();
    Object.defineProperty(state, "permissions", { get: () => NOTHING_ALLOWED, set: () => {} });
    await show(MAC);
    const dialog = await allowDialog();
    expect(dialog.queryByRole("button", { name: "Restart Nimble" })).not.toBeInTheDocument();
    await user.click(dialog.getByRole("button", { name: "Open System Settings for Accessibility" }));
    await user.click(await dialog.findByRole("button", { name: "Restart Nimble" }));
    await waitFor(() => expect(restarts(calls)).toHaveLength(1));
  });

  it("says why it couldn't restart and lets setup go on", async () => {
    const user = userEvent.setup();
    const { calls } = backend({ permissions: { accessibility: "needed", inputMonitoring: "allowed" }, restartFails: true });
    await show(MAC);
    const dialog = await allowDialog();
    await user.click(dialog.getByRole("button", { name: "Open System Settings for Accessibility" }));
    expect(await dialog.findByRole("alert")).toHaveTextContent("Nimble couldn’t restart.");
    expect(restarts(calls)).toHaveLength(1);
    await user.click(dialog.getByRole("button", { name: "Restart Nimble" }));
    await waitFor(() => expect(restarts(calls)).toHaveLength(2));
    await user.click(await dialog.findByRole("button", { name: "Restart later" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Allow Nimble to work" })).not.toBeInTheDocument());
    expect(setup().getByRole("button", { name: "Quick start" })).toBeEnabled();
  });

  it("goes on without permissions after Not now and asks again at the end", async () => {
    const user = userEvent.setup();
    const { calls } = backend({ permissions: NOTHING_ALLOWED });
    await show(MAC);
    await user.click((await allowDialog()).getByRole("button", { name: "Not now" }));
    expect(screen.queryByRole("dialog", { name: "Allow Nimble to work" })).not.toBeInTheDocument();
    expect(setup().getByText("Sets all of this, then shows what to allow.")).toBeVisible();
    await press(user, "Quick start");
    expect((await allowDialog()).getByRole("status")).toHaveTextContent("Your choices need two things from macOS.");
    expect(restarts(calls)).toHaveLength(0);
  });

  it("keeps permissions for the end when setup was skipped before", async () => {
    dismissSetup();
    backend({ permissions: NOTHING_ALLOWED });
    await show(MAC);
    expect(await setup().findByText("Sets all of this, then shows what to allow.")).toBeVisible();
    expect(screen.queryByRole("dialog", { name: "Allow Nimble to work" })).not.toBeInTheDocument();
  });

  it("asks for what is still missing at the end, updates as each is allowed, then finishes", async () => {
    const user = userEvent.setup();
    const { calls } = backend({ permissions: { accessibility: "needed", inputMonitoring: "needed" } });
    await showLater(user);
    await press(user, "Quick start");
    const dialog = within(await screen.findByRole("dialog", { name: "Allow Nimble to work" }));
    expect(tilesLater()).toBe(true);
    expect(dialog.getByText("Accessibility")).toBeVisible();
    await user.click(dialog.getByRole("button", { name: "Open System Settings for Accessibility" }));
    expect(await dialog.findByText("Allowed")).toBeVisible();
    const listening = dialog.queryByRole("button", { name: "Open System Settings for Input Monitoring" });
    if (listening) await user.click(listening);
    await user.click(await dialog.findByRole("button", { name: "Continue" }));
    expect(screen.queryByRole("dialog", { name: "Allow Nimble to work" })).not.toBeInTheDocument();
    expect(sent(calls, "prepareRestart")).toEqual([]);
  });

  it("offers Restart only when a granted permission isn't active yet", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
      const { calls } = backend({ permissions: { accessibility: "needed", inputMonitoring: "needed" }, listens: false });
      await showLater(user);
      await press(user, /^Set it up my way/);
      await press(user, /^Continue/);
      await heading("Choose a key style");
      await choose(user, screen.getByRole("combobox", { name: "Modifier" }), "Hyper");
      await press(user, /^Continue/);
      await press(user, /^Continue/);
      calls.length = 0;
      await press(user, /^Finish/);
      const dialog = within(await screen.findByRole("dialog", { name: "Allow Nimble to work" }));
      expect(dialog.queryByRole("button", { name: "Restart Nimble" })).not.toBeInTheDocument();
      await user.click(dialog.getByRole("button", { name: "Open System Settings for Accessibility" }));
      await user.click(dialog.getByRole("button", { name: "Open System Settings for Input Monitoring" }));
      await act(() => vi.advanceTimersByTimeAsync(8000));
      await user.click(await dialog.findByRole("button", { name: "Restart Nimble" }));
      await waitFor(() => expect(calls.map(({ cmd }) => cmd)).toContain("plugin:process|restart"));
      expect(sent(calls, "prepareRestart")).toEqual([expect.objectContaining({ payload: { request: { kind: "prepareRestart", beforeSetup: false } } })]);
      expect(setupResumes()).toBe(true);
    } finally {
      vi.useRealTimers();
    }
  });

  it("installs the GNOME extension, then offers Sign out", async () => {
    const user = userEvent.setup();
    const { calls } = backend({ layout: { gnome: true }, extension: { state: "notInstalled" } as GnomeExtensionState, ownership: "permissionRequired" });
    await show(WAYLAND);
    await press(user, "Quick start");
    const dialog = within(await screen.findByRole("dialog", { name: "Allow Nimble to work" }));
    await user.click(dialog.getByRole("button", { name: "Install for GNOME extension" }));
    expect(await dialog.findByText("Sign in again")).toBeVisible();
    await user.click(dialog.getByRole("button", { name: "Sign out…" }));
    await waitFor(() => expect(sent(calls, "signOut")).toHaveLength(1));
  });

  it("only asks other Wayland desktops to approve shortcuts", async () => {
    const user = userEvent.setup();
    backend({ portal: { state: "pending" } as LeaderStatus["portal"] });
    await show(WAYLAND);
    await press(user, "Quick start");
    const dialog = within(await screen.findByRole("dialog", { name: "Allow Nimble to work" }));
    expect(dialog.getAllByRole("listitem")).toHaveLength(1);
    expect(dialog.getByText("Shortcuts")).toBeVisible();
    expect(dialog.getByText("Waiting…")).toBeVisible();
  });

  it("finishes setup after Not now and shows what is off with Review", async () => {
    const user = userEvent.setup();
    backend({ permissions: { accessibility: "needed", inputMonitoring: "needed" } });
    await showLater(user);
    await press(user, "Quick start");
    await user.click(await screen.findByRole("button", { name: "Not now" }));
    await helpImprove(user);
    await heading("You’re set");
    expect(setup().getByText(/Some permissions are still off/)).toBeVisible();
    await press(user, "Review");
    expect(screen.getByRole("dialog", { name: "Allow Nimble to work" })).toBeVisible();
  });

  it.each([["quick", "Quick start"], ["custom", /^Set it up my way/]] as const)("asks about statistics before Done on the %s route", async (route, start) => {
    const user = userEvent.setup();
    const { calls } = backend();
    await show(WINDOWS);
    await press(user, start);
    if (route === "custom") {
      for (let step = 0; step < 3; step += 1) await press(user, /^Continue/);
      await press(user, /^Finish/);
    }
    expect(await heading("Help improve Nimble")).toBeVisible();
    expect(setup().getByRole("switch", { name: "Share usage statistics" })).toBeChecked();
    expect(setup().getByRole("list", { name: "Never shared" })).toHaveTextContent("window titles");
    const shared = setup().getByRole("list", { name: "Shared" });
    for (const part of ["version", "how long you’ve had it", "first summary this week or month", "How you set it up", "Workspaces, Benches and Leader Cuts", "widgets", "how often", "layouts and bar panels", "closed unexpectedly"]) expect(shared).toHaveTextContent(part);
    expect(setup().queryByRole("button", { name: "Skip this step" })).not.toBeInTheDocument();
    expect(calls.some(({ cmd }) => cmd === "confirm_statistics")).toBe(false);
    await user.click(setup().getByText("See the summary"));
    expect(setup().getByRole("region", { name: "Usage summary" })).toHaveTextContent(`"route": "${route}"`);
    await press(user, /^Continue/);
    await heading("You’re set");
    expect(calls.filter(({ cmd }) => cmd === "confirm_statistics").map(({ payload }) => payload)).toEqual([{ route }]);
  });

  it("closes from the statistics page without confirming it", async () => {
    const user = userEvent.setup();
    const { calls } = backend();
    const { onDone } = await show(WINDOWS);
    await press(user, "Quick start");
    await heading("Help improve Nimble");
    await press(user, "Close");
    expect(onDone).toHaveBeenCalledWith("live-workspaces", false);
    expect(setupDismissed()).toBe(true);
    expect(calls.some(({ cmd }) => cmd === "confirm_statistics")).toBe(false);
  });

  it("finishes setup with sharing turned off, and keeps it off", async () => {
    const user = userEvent.setup();
    const { calls, state } = backend();
    const { onDone } = await show(WINDOWS);
    await press(user, "Quick start");
    await heading("Help improve Nimble");
    await user.click(setup().getByRole("switch", { name: "Share usage statistics" }));
    await waitFor(() => expect(setup().getByRole("switch", { name: "Share usage statistics" })).not.toBeChecked());
    await press(user, /^Continue/);
    await heading("You’re set");
    expect(calls.filter(({ cmd }) => cmd === "set_share_statistics").map(({ payload }) => payload)).toEqual([{ share: false }]);
    expect(state.statistics).toMatchObject({ share: false, confirmed: true });
    await press(user, /^Go to Workspaces/);
    expect(onDone).toHaveBeenCalledWith("live-workspaces", false);
  });

  it("stays on the statistics page when the choice can’t be saved", async () => {
    const user = userEvent.setup();
    backend({ confirmFails: true });
    await show(WINDOWS);
    await press(user, "Quick start");
    await helpImprove(user);
    expect(await screen.findByRole("alert")).toHaveTextContent("the disk is full");
    expect(screen.queryByRole("heading", { name: "You’re set" })).not.toBeInTheDocument();
  });

  it("comes back at the statistics page after a restart when it wasn’t confirmed", async () => {
    const user = userEvent.setup();
    const { calls } = backend();
    const { unmount } = await show(WINDOWS);
    await press(user, "Quick start");
    await heading("Help improve Nimble");
    unmount();
    await show(WINDOWS, "resume");
    await helpImprove(user);
    await heading("You’re set");
    expect(calls.filter(({ cmd }) => cmd === "confirm_statistics").map(({ payload }) => payload)).toEqual([{ route: "quick" }]);
  });

  it("comes back at Done after a restart", async () => {
    const user = userEvent.setup();
    const fake = backend();
    const { unmount } = await show(WINDOWS);
    await press(user, "Quick start");
    await helpImprove(user);
    await heading("You’re set");
    unmount();
    await show(WINDOWS, "resume");
    expect(await heading("You’re set")).toBeVisible();
    expect(setup().getByText("4 Workspaces · Tiles layout · Vim keys")).toBeVisible();
    expect(fake.snapshot().status.enabled).toBe(true);
  });

  it("shows the finished steps at Done again after a restart", async () => {
    const user = userEvent.setup();
    backend();
    const { unmount } = await show(WINDOWS);
    await press(user, /^Set it up my way/);
    for (let step = 0; step < 3; step += 1) await press(user, /^Continue/);
    await press(user, /^Finish/);
    await helpImprove(user);
    await heading("You’re set");
    unmount();
    await show(WINDOWS, "resume");
    await heading("You’re set");
    expect(await screen.findByRole("list", { name: "Step 6 of 6: Done" })).toBeVisible();
  });

  it("suggests another modifier where Option types letters on macOS", async () => {
    const user = userEvent.setup();
    backend({ layout: { modifierTypes: true } });
    await show(MAC);
    await press(user, /^Set it up my way/);
    await press(user, /^Continue/);
    await heading("Choose a key style");
    expect(screen.getByRole("combobox", { name: "Modifier" })).not.toHaveTextContent("Alt");
  });

  it("leaves everything off when setup is skipped", async () => {
    const user = userEvent.setup();
    const { snapshot, calls } = backend();
    const { onDone } = await show(WINDOWS);
    await press(user, "Skip setup");
    expect(onDone).toHaveBeenCalledWith("live-workspaces", true);
    expect(snapshot().tiling).toBeNull();
    expect(sent(calls, "manage")).toEqual([]);
    expect(setupDismissed()).toBe(true);
  });

  it("forgets the wish to tile later when windows are left alone, and turns management off", async () => {
    const user = userEvent.setup();
    tileLater(true);
    const { snapshot } = backend({ managing: true });
    await show(WINDOWS);
    await press(user, /^Set it up my way/);
    await user.click(screen.getByRole("radio", { name: "Leave my windows alone" }));
    await press(user, /^Continue/);
    await press(user, /^Continue/);
    await press(user, /^Finish/);
    await helpImprove(user);
    await heading("You’re set");
    expect(tilesLater()).toBe(false);
    expect(snapshot().status.enabled).toBe(false);
  });

  it("keeps one radio in the tab order when a skipped step leaves none chosen", async () => {
    const user = userEvent.setup();
    backend();
    await show(WINDOWS);
    await press(user, /^Set it up my way/);
    await press(user, "Skip this step");
    await press(user, /^Back/);
    const windows = screen.getAllByRole("radio");
    expect(windows.every((radio) => radio.getAttribute("aria-checked") === "false")).toBe(true);
    expect(windows.filter((radio) => radio.tabIndex === 0)).toHaveLength(1);
    windows[0].focus();
    await user.keyboard("{ArrowRight}");
    expect(screen.getByRole("radio", { name: "Leave my windows alone" })).toBeChecked();
  });

  it("keeps one style and one leader in the tab order when neither is among the choices", async () => {
    const user = userEvent.setup();
    backend();
    await show(WINDOWS);
    await press(user, /^Set it up my way/);
    await press(user, /^Continue/);
    await press(user, "Skip this step");
    await press(user, /^Back/);
    await heading("Choose a key style");
    const styles = within(screen.getByRole("radiogroup", { name: "Key style" })).getAllByRole("radio");
    expect(styles.filter((radio) => radio.getAttribute("aria-checked") === "true")).toHaveLength(0);
    expect(styles.filter((radio) => radio.tabIndex === 0)).toEqual([styles[0]]);
  });

  it("turns on Hyper without changing its key or quick press", async () => {
    const user = userEvent.setup();
    const { state, snapshot } = backend({ hyper: { key: "rightOption", quickPress: "escape", secureInput: true, includeShift: true } });
    await show(MAC);
    await press(user, /^Set it up my way/);
    await press(user, /^Continue/);
    await choose(user, screen.getByRole("combobox", { name: "Modifier" }), "Hyper");
    await press(user, /^Continue/);
    await press(user, /^Continue/);
    await press(user, /^Finish/);
    await helpImprove(user);
    await heading("You’re set");
    expect(state.hyper).toEqual({ enabled: true, key: "rightOption", quickPress: "escape", includeShift: false, secureInput: true });
    expect(direct(snapshot().tiling)["Control+Alt+Super+H"]).toBe("focus left");
  });

  it("says why Hyper couldn't start and saves no Hyper keys", async () => {
    const user = userEvent.setup();
    const { state, snapshot } = backend();
    await show(MAC);
    await press(user, /^Set it up my way/);
    await press(user, /^Continue/);
    await choose(user, screen.getByRole("combobox", { name: "Modifier" }), "Hyper");
    await press(user, /^Continue/);
    await press(user, /^Continue/);
    state.hyperError = "Karabiner already uses Caps Lock.";
    await press(user, /^Finish/);
    expect(await screen.findByRole("alert")).toHaveTextContent("Karabiner already uses Caps Lock.");
    expect(snapshot().tiling).toBeNull();
    expect(screen.queryByRole("heading", { name: "You’re set" })).not.toBeInTheDocument();
  });

  it("adds app keys to the menu already there and leaves the Hyper leader alone", async () => {
    const user = userEvent.setup();
    const hyper = newLeader("Hyper Key", { mode: "hyper" });
    const work = { ...newLeader("Work", { key: "F9", mode: "tap" }), items: [appItem("f", { name: "Files", app: { name: "Files" } as never }, "windows"), appItem("t", { name: "Terminal", app: APPS[2].app as never }, "windows")] };
    const { state } = backend({ leaders: [hyper, work], running: ["Firefox", "Terminal"] });
    await show(WINDOWS);
    await press(user, /^Set it up my way/);
    await user.click(screen.getByRole("radio", { name: "Leave my windows alone" }));
    await press(user, /^Continue/);
    await press(user, /^Continue/);
    await heading("Leader and apps");
    expect(screen.getByRole("radio", { name: "Tap F9" })).toBeChecked();
    expect(screen.getByRole("checkbox", { name: /Terminal/ })).toBeDisabled();
    expect(screen.getByRole("checkbox", { name: /Terminal/ })).toBeChecked();
    expect(screen.getByRole("checkbox", { name: /Firefox/ })).toBeChecked();
    expect(screen.getByText("1 selected · 23 letters free")).toBeVisible();
    await press(user, /^Finish/);
    await helpImprove(user);
    await heading("You’re set");
    const [first, main] = state.leaders.leaders;
    expect(first).toEqual(hyper);
    expect(main).toMatchObject({ id: work.id, name: "Work", trigger: { key: "F9", mode: "tap" } });
    expect(main.items.slice(0, 2)).toEqual(work.items);
    expect(main.items).toHaveLength(3);
    expect(main.items[2].key).not.toMatch(/^[ft]$/);
  });

  it("refuses a leader shortcut that apps, the system or the key style already use", async () => {
    const user = userEvent.setup();
    const { state } = backend();
    await show(MAC);
    await press(user, /^Set it up my way/);
    await press(user, /^Continue/);
    await press(user, /^Continue/);
    await press(user, /^Continue/);
    await heading("Leader and apps");
    const record = async (keys: string) => {
      const button = setup().queryByRole("button", { name: "Shortcut…" });
      if (button) await user.click(button);
      await setup().findByRole("button", { name: /^Press keys/ });
      await user.keyboard(keys);
    };
    await record("{Meta>}l{/Meta}");
    expect(screen.getByRole("alert")).toHaveTextContent("Apps use ⌘L. Add another modifier.");
    await record("{Alt>}j{/Alt}");
    expect(screen.getByRole("alert")).toHaveTextContent(/is already a key for Focus down/);
    await record("l");
    expect(screen.getByRole("alert")).toHaveTextContent(/^Hold Ctrl, Alt or another modifier/);
    await user.click(within(setup().getByRole("radiogroup", { name: "Main leader" })).getAllByRole("radio")[1]);
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    await record("{Control>}{Meta>}l{/Meta}{/Control}");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    await press(user, /^Finish/);
    await helpImprove(user);
    await heading("You’re set");
    expect(state.leaders.leaders[0].trigger).toMatchObject({ key: "Control+Super+KeyL", mode: "shortcut" });
  });

  it("records the leader shortcut a German keyboard types on Linux, and says when a key can't be used", async () => {
    const user = userEvent.setup();
    const { state } = backend({ layout: { recorded: { KeyY: "KeyZ", Semicolon: null } } });
    await show(X11);
    await press(user, /^Set it up my way/);
    await press(user, /^Continue/);
    await press(user, /^Continue/);
    await press(user, /^Continue/);
    await heading("Leader and apps");
    await user.click(setup().getByRole("button", { name: "Shortcut…" }));
    const listening = await setup().findByRole("button", { name: /^Press keys/ });
    fireEvent.keyDown(listening, { code: "Semicolon", key: "ö", ctrlKey: true, altKey: true });
    expect(screen.getByRole("alert")).toHaveTextContent("Nimble can't use the ö key in a shortcut. Press another key.");
    fireEvent.keyDown(listening, { code: "KeyY", key: "z", ctrlKey: true, altKey: true });
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    await press(user, /^Finish/);
    await helpImprove(user);
    await heading("You’re set");
    expect(state.leaders.leaders[0].trigger).toMatchObject({ key: "Control+Alt+KeyZ", mode: "shortcut" });
  });

  it("takes a fresh press of a leader shortcut on Linux that WebKit marks as a repeat", async () => {
    const user = userEvent.setup();
    backend();
    await show(X11);
    await press(user, /^Set it up my way/);
    await press(user, /^Continue/);
    await press(user, /^Continue/);
    await press(user, /^Continue/);
    await heading("Leader and apps");
    await user.click(setup().getByRole("button", { name: "Shortcut…" }));
    fireEvent.keyDown(await setup().findByRole("button", { name: /^Press keys/ }), { code: "KeyL", key: "l", ctrlKey: true, altKey: true, repeat: true });
    expect(setup().queryByRole("button", { name: /^Press keys/ })).not.toBeInTheDocument();
  });

  it("holds the key list back until setup reaches Done, and only then closes with Escape", async () => {
    const user = userEvent.setup();
    backend();
    const { onDone, onSettled } = await show(WINDOWS);
    await press(user, /^Set it up my way/);
    await user.keyboard("{Escape}");
    expect(onDone).not.toHaveBeenCalled();
    expect(onSettled).not.toHaveBeenCalled();
    await press(user, "Skip this step");
    await press(user, "Skip this step");
    await press(user, /^Finish/);
    await helpImprove(user);
    await heading("You’re set");
    expect(onSettled).toHaveBeenCalled();
    await user.keyboard("{Escape}");
    expect(onDone).toHaveBeenCalledOnce();
  });

  it("opens permissions over the last step, moves focus to the next action and shows Done once they close", async () => {
    const user = userEvent.setup();
    const { state } = backend({ permissions: { accessibility: "needed", inputMonitoring: "needed" } });
    await showLater(user);
    await press(user, /^Set it up my way/);
    await press(user, /^Continue/);
    await press(user, /^Continue/);
    await press(user, /^Continue/);
    await press(user, /^Finish/);
    const dialog = within(await screen.findByRole("dialog", { name: "Allow Nimble to work" }));
    expect(setup().getByRole("heading", { name: "Leader and apps" })).toBeVisible();
    expect(dialog.getByRole("button", { name: "Open System Settings for Accessibility" })).toHaveFocus();
    await user.keyboard("{Enter}");
    await waitFor(() => expect(dialog.getByRole("button", { name: "Open System Settings for Input Monitoring" })).toHaveFocus());
    await user.keyboard("{Enter}");
    await waitFor(() => expect(dialog.getByRole("button", { name: "Continue" })).toHaveFocus());
    expect(state.permissions).toEqual({ accessibility: "allowed", inputMonitoring: "allowed" });
    await user.keyboard("{Escape}");
    await helpImprove(user);
    expect(await heading("You’re set")).toBeVisible();
    expect(screen.queryByRole("dialog", { name: "Allow Nimble to work" })).not.toBeInTheDocument();
  });

  it("sums up the keys on Done and lets every one be tried with a click", async () => {
    const user = userEvent.setup();
    const { state } = backend();
    await show(WINDOWS, "quick");
    await helpImprove(user);
    await heading("You’re set");
    for (const name of ["Open the Main menu", "Focus a window", "Move a window", "Switch Workspaces", "Send a window and follow it", "Tiles or Accordion"]) expect(setup().getByText(name)).toBeVisible();
    await press(user, "Try it");
    const dialog = within(screen.getByRole("dialog", { name: "Try your keys" }));
    const said = () => dialog.getByRole("status").textContent;
    for (const name of [/^Focus right with/, /^Move left with/, /^Go to 2,/, /^Next layout,/]) {
      const before = said();
      await user.click(dialog.getByRole("button", { name }));
      expect(said(), String(name)).not.toBe(before);
    }
    await user.click(dialog.getByRole("button", { name: /^Open the Main menu/ }));
    expect(state.opened).toEqual([state.leaders.leaders[0].id]);
  });
});

describe("counting Workspaces", () => {
  beforeEach(() => localStorage.clear());

  const retype = async (user: UserEvent, names: string[]) => {
    for (const [index, name] of names.entries()) await replaceText(user, screen.getByRole("textbox", { name: `Workspace ${index + 1}` }), name);
  };
  const nameWorkspaces = async (user: ReturnType<typeof userEvent.setup>, options?: Options) => {
    const mocked = backend(options);
    await show(WINDOWS);
    await press(user, /^Set it up my way/);
    await heading("How should windows open?");
    await user.keyboard("{Enter}");
    await heading("Choose a key style");
    await user.keyboard("{Enter}");
    await heading("Name your Workspaces");
    return mocked;
  };

  it("swaps two Workspaces when their names are typed in the other order", async () => {
    const user = userEvent.setup();
    const { snapshot, calls } = await nameWorkspaces(user, { workspaces: [row("code"), row("mail"), row("web")] });
    await retype(user, ["mail", "code", "Code review"]);
    await press(user, /^Continue/);
    await press(user, /^Finish/);
    await heading("Help improve Nimble");
    expect(snapshot().workspaces.map(({ id, name }) => [id, name])).toEqual([["mail", "mail"], ["code", "code"], ["web", "Code review"]]);
    expect(sent(calls, "edit")).toHaveLength(2);
  });

  it("keeps the Workspaces still named when there are fewer names", async () => {
    const user = userEvent.setup();
    const { snapshot } = await nameWorkspaces(user, { workspaces: [row("code"), row("mail"), row("web")] });
    await press(user, "Remove a Workspace");
    await retype(user, ["web", "Mail"]);
    await press(user, /^Continue/);
    await press(user, /^Finish/);
    await heading("Help improve Nimble");
    expect(snapshot().workspaces.map(({ id, name }) => [id, name])).toEqual([["web", "web"], ["mail", "Mail"]]);
  });

  it("refuses a name that is another Workspace's ID before it saves anything", async () => {
    const user = userEvent.setup();
    const { calls } = await nameWorkspaces(user, { workspaces: [row("Editor", "code"), row("mail")] });
    await retype(user, ["Editor", "code"]);
    await press(user, /^Continue/);
    expect(screen.getByRole("alert")).toHaveTextContent("Another Workspace uses “code” as its ID. Choose a different name.");
    expect(screen.getByRole("heading", { name: "Name your Workspaces" })).toBeInTheDocument();
    expect(sent(calls, "edit")).toEqual([]);
    expect(sent(calls, "saveConfig")).toEqual([]);
  });

  it("drops the duplicate name message when that Workspace is removed", async () => {
    const user = userEvent.setup();
    await nameWorkspaces(user);
    const last = screen.getByRole("textbox", { name: "Workspace 4" });
    await user.clear(last);
    await user.type(last, "1{Enter}");
    expect(screen.getByRole("alert")).toHaveTextContent("different name");
    await user.click(screen.getByRole("button", { name: "Remove a Workspace" }));
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("announces one Workspace in the singular", async () => {
    const user = userEvent.setup();
    await nameWorkspaces(user);
    for (let left = 4; left > 1; left -= 1) await user.click(screen.getByRole("button", { name: "Remove a Workspace" }));
    expect(screen.getByRole("status", { name: "1 Workspace" })).toBeVisible();
  });
});
