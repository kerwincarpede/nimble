import { emit } from "@tauri-apps/api/event";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent, { type UserEvent } from "@testing-library/user-event";
import { replaceText } from "../test/replaceText";
import { resetSettings } from "../runtime/settingStore";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { HostContext, type Host } from "../app/platform";
import { ToastProvider } from "../app/toasts";
import type { LeaderFocus } from "../leader/LeaderPage";
import SaveBar from "../leader/SaveBar";
import type { Leader } from "../leader/types";
import { LeadersContext, useLeaderStore } from "../leader/useLeaders";
import { rememberWorkspaceIds } from "../live-workspaces/keyBindings";
import { newShellCommand, type Action, type AppId, type Target } from "../runtime/types";
import { choose } from "../test/choose";
import { mockCommands, type CommandCall } from "../test/mockCommands";
import { mockWorkspaceConfig } from "../test/mockWorkspaceConfig";
import { ACTIVITY_EVENT, type Activation, type ActivityEntry, type Displays, type InstalledApp, type OpenWindows, type Profile, type SavedLayout, type WorkspaceConfig, type WorkspaceDisplay, type WorkspaceRequest, type WorkspaceSnapshot } from "./api";
import { forgetInstalledApps } from "./apps";
import { WorkspacesContext, useWorkspaceStore } from "./useWorkspaces";
import WorkspacePage from "./WorkspacePage";

const OFF: Target = { type: "unavailable" };
const FIGMA: AppId = { kind: "bundleId", id: "com.figma.Desktop" };
const SLACK: AppId = { kind: "bundleId", id: "com.tinyspeck.slackmacgap" };
const LINEAR: AppId = { kind: "bundleId", id: "com.linear" };

function app(id: string, label: string, appId: AppId): Action {
  return { id, label, targets: { macos: { type: "app", app: appId }, windows: OFF, linux: OFF } };
}

const figma = app("figma", "Figma", FIGMA);
const slack = app("slack", "Slack", SLACK);
const notes: Action = { id: "notes", label: "Notes", targets: { macos: { type: "folder", path: "~/Notes" }, windows: OFF, linux: OFF } };

const builtIn: WorkspaceDisplay = { id: "d1", name: "Built-in", workArea: { x: 0, y: 0, width: 1512, height: 944 }, primary: true };
const desk: SavedLayout = {
  platform: "macos",
  displays: ["d1"],
  displayNames: { d1: "Built-in" },
  placements: [{ id: "p1", itemId: "figma", title: "", displayId: "d1", rect: { x: 0, y: 0, width: 50, height: 100 } }],
};

const measuredDesk = { ...desk, displayWorkAreas: { d1: builtIn.workArea } };

const clientWork: Profile = { id: "work", name: "Client work", items: [figma, slack], layouts: [desk], color: 2, glyph: "square" };
const writing: Profile = { id: "writing", name: "Writing", items: [notes] };

const mainLeader: Leader = {
  id: "main",
  name: "Main",
  trigger: { key: "Control+Space", mode: "shortcut", holdMs: 300 },
  helpMode: "delayed",
  helpDelayMs: 2000,
  items: [{ type: "workspace", key: "c", label: "Launch Client work", profileId: "work", mode: "activate" }],
};

function openWindows(windows: OpenWindows["windows"] = [{ id: "w1", app: FIGMA, appName: "Figma", title: "Design", displayId: "d1", rect: { x: 0, y: 0, width: 60, height: 100 } }]): OpenWindows {
  return { available: true, reason: null, displays: [builtIn], windows };
}

function running(state: Activation["state"] = "running", patch: Partial<Activation> = {}): Activation {
  const done = state === "finished";
  return {
    id: 7,
    profileId: "work",
    profileName: "Client work",
    mode: "activate",
    state,
    items: [
      { id: "figma", label: "Figma", result: { state: done ? "completed" : "running" } },
      { id: "slack", label: "Slack", result: { state: done ? "completed" : "pending" } },
    ],
    layout: null,
    ...patch,
  };
}

interface Options {
  profiles?: Profile[];
  leaders?: Leader[];
  installed?: (app: AppId) => boolean;
  open?: () => OpenWindows | Promise<OpenWindows>;
  displays?: WorkspaceDisplay[];
  activation?: () => Activation | null;
  activate?: () => Activation;
  switch?: () => Activation;
  restore?: () => Activation;
  cancel?: () => Activation | null;
  activity?: () => ActivityEntry[];
  load?: (count: number) => WorkspaceSnapshot;
  snapshot?: Partial<WorkspaceSnapshot>;
  refuse?: string | (() => string | undefined);
  apps?: InstalledApp[];
  excluded?: string[];
  saveWait?: Promise<void>;
}

function backend(options: Options = {}) {
  let revision = 1;
  let loads = 0;
  let config: WorkspaceConfig = { profiles: options.profiles ?? [clientWork, writing] };
  const snapshot = (): WorkspaceSnapshot => ({ folder: "/config", revision: `r${revision}`, recoveredFrom: null, config, profileErrors: {}, ...options.snapshot });
  const calls = mockCommands({
    workspace_request: ({ request }) => {
      switch (request.kind) {
        case "load":
          loads += 1;
          return options.load ? options.load(loads) : snapshot();
        case "save": {
          const reason = typeof options.refuse === "function" ? options.refuse() : options.refuse;
          if (reason) throw new Error(reason);
          revision += 1;
          config = request.config;
          return options.saveWait ? options.saveWait.then(snapshot) : snapshot();
        }
        case "deskNames":
          return ["Code", "Mail"];
        case "excludedApps":
          return request.apps.map((app) => app.kind === "bundleId" && (options.excluded ?? []).includes(app.id));
        case "displays":
          return { platform: "macos", displays: options.displays ?? [builtIn], wayland: false, unavailable: null };
        case "openWindows":
          return options.open ? options.open() : openWindows();
        case "checkApps":
          return request.apps.map((a) => options.installed?.(a) ?? true);
        case "activation":
          return options.activation ? options.activation() : null;
        case "activate":
          return (options.activate ?? (() => running()))();
        case "switch":
          return (options.switch ?? (() => running("running", { mode: "switch" })))();
        case "restore":
          return (options.restore ?? (() => running("running", { mode: "restore" })))();
        case "cancel":
          return options.cancel ? options.cancel() : null;
        case "activity":
          return options.activity ? options.activity() : [];
        case "apps":
          return options.apps ?? [{ name: "Linear", app: LINEAR }];
        default:
          throw new Error(`Unexpected ${request.kind}`);
      }
    },
    leader_request: ({ request }) => {
      if (request.kind === "load") return { config: { leaders: options.leaders ?? [mainLeader] }, revision: "lr1", recoveredFrom: null };
      if (request.kind === "status") return { error: null, suggestions: [], nativeInput: true, portal: { state: "notUsed" } };
      if (request.kind === "saveConfig") return { revision: "lr2" };
      throw new Error(`Unexpected ${request.kind}`);
    },
    runtime_request: ({ request }) => {
      if (request.kind === "pickFolder") return "/Users/me/Projects";
      throw new Error(`Unexpected ${request.kind}`);
    },
  });
  return calls;
}

function Harness({ host, onShowLeader, away = false }: { host: Host; onShowLeader: (focus: LeaderFocus) => void; away?: boolean }) {
  const workspaces = useWorkspaceStore();
  const leaders = useLeaderStore();
  return (
    <HostContext.Provider value={host}>
      <WorkspacesContext.Provider value={workspaces}>
        <LeadersContext.Provider value={leaders}>
          <ToastProvider>
            {!away && <WorkspacePage onShowLeader={onShowLeader} />}
            <SaveBar />
          </ToastProvider>
        </LeadersContext.Provider>
      </WorkspacesContext.Provider>
    </HostContext.Provider>
  );
}

function renderPage(host: Host = { platform: "macos", wayland: false }) {
  const onShowLeader = vi.fn();
  const { rerender } = render(<Harness host={host} onShowLeader={onShowLeader} />);
  return {
    onShowLeader,
    leavePage: () => rerender(<Harness host={host} onShowLeader={onShowLeader} away />),
    returnToPage: () => rerender(<Harness host={host} onShowLeader={onShowLeader} />),
  };
}

function requests(calls: CommandCall[], kind: WorkspaceRequest["kind"]): WorkspaceRequest[] {
  return calls
    .filter(({ cmd }) => cmd === "workspace_request")
    .map(({ payload }) => (payload as { request: WorkspaceRequest }).request)
    .filter((request) => request.kind === kind);
}

function lastSaved(calls: CommandCall[]): Profile[] {
  const saves = requests(calls, "save");
  const last = saves[saves.length - 1];
  return last?.kind === "save" ? last.config.profiles : [];
}

function lastItem(calls: CommandCall[]): Action | undefined {
  const items = lastSaved(calls)[0]?.items ?? [];
  return items[items.length - 1];
}

const settings = () => screen.getByRole("complementary", { name: "Bench settings" });
const itemDetails = () => screen.getByRole("complementary", { name: "Item details" });
const openingOrder = () => screen.getByRole("list", { name: "Things to open" });
const orderItem = (name: string) => within(openingOrder()).getByRole("button", { name: new RegExp(`^\\d+\\. ${name},`) });

async function arrange(user: UserEvent) {
  await user.click(screen.getByRole("button", { name: "More for Client work" }));
  await user.click(screen.getByRole("menuitem", { name: "Arrange windows…" }));
}

async function editApp(user: UserEvent, name: string) {
  const pencil = within(itemDetails()).getByRole("button", { name: `Edit ${name}` });
  await user.click(pencil);
  return screen.getByRole("dialog", { name: "Edit app" });
}

async function recentRuns(user: UserEvent) {
  await user.click(screen.getByRole("button", { name: "More for Client work" }));
  await user.click(screen.getByRole("menuitem", { name: "Recent runs" }));
  return screen.getByRole("dialog", { name: "Recent runs" });
}

const inspector = () => screen.getByRole("region", { name: "Selected Bench" });
const list = () => screen.getByRole("list", { name: "Bench list" });

function row(name: string): HTMLElement {
  return within(list()).getByRole("button", { name: (label) => label.startsWith(`${name}, `) });
}

async function loaded() {
  await screen.findByRole("list", { name: "Bench list" });
}

beforeEach(() => {
  localStorage.clear();
  window.innerWidth = 1200;
  forgetInstalledApps();
});

describe("WorkspacePage", () => {
  it("says it is loading, then shows a failed load with Try again", async () => {
    const user = userEvent.setup();
    const calls = backend({
      load: (count) => {
        if (count === 1) throw new Error("disk is busy");
        return { folder: "/config", revision: "r1", recoveredFrom: null, config: { profiles: [writing] }, profileErrors: {} };
      },
    });
    renderPage();
    expect(screen.getByText("Loading Benches…")).toHaveAttribute("role", "status");
    expect(await screen.findByText(/disk is busy/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByRole("heading", { name: "Benches" })).toBeInTheDocument();
    expect(requests(calls, "load")).toHaveLength(2);
  });

  it("resizes the side panes, never hides them and ignores an old folded state or narrow width", async () => {
    const user = userEvent.setup();
    localStorage.setItem("nimble.benches.libraryFolded", "true");
    localStorage.setItem("nimble.benches.detailsFolded", "true");
    localStorage.setItem("nimble.benches.libraryWidth", "212");
    backend();
    renderPage();
    await loaded();
    const library = screen.getByRole("separator", { name: "Resize library" });
    expect(library).toHaveAttribute("aria-valuenow", "272");
    expect(library).toHaveAttribute("aria-valuemin", "260");
    expect(screen.getByRole("separator", { name: "Resize details" })).toHaveAttribute("aria-valuemin", "360");
    expect(settings()).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^(Hide|Show) (library|details)/ })).not.toBeInTheDocument();
    library.focus();
    await user.keyboard("{Home}");
    expect(library).toHaveAttribute("aria-valuenow", "260");
    localStorage.clear();
  });

  it("keeps the library on the left and opens an item sheet at the narrow breakpoint", async () => {
    const user = userEvent.setup();
    const calls = backend();
    renderPage();
    await loaded();
    const modes = within(inspector()).getByRole("group", { name: "Run this Bench" });
    act(() => {
      window.innerWidth = 1060;
      window.dispatchEvent(new Event("resize"));
    });
    expect(screen.getByRole("separator", { name: "Resize library" })).toBeInTheDocument();
    expect(screen.queryByRole("complementary", { name: "Bench settings" })).not.toBeInTheDocument();
    expect(list()).toBeInTheDocument();
    expect(within(modes).getByRole("button", { name: "Launch" })).toBeInTheDocument();

    act(() => {
      window.innerWidth = 480;
      window.dispatchEvent(new Event("resize"));
    });
    expect(list()).toBeInTheDocument();
    expect(screen.queryByRole("separator", { name: "Resize library" })).not.toBeInTheDocument();
    const item = orderItem("Figma");
    item.focus();
    await user.keyboard("{Enter}");
    const sheet = itemDetails();
    await waitFor(() => expect(within(sheet).getByRole("heading", { name: "Figma" })).toHaveFocus());
    expect(within(sheet).getByRole("button", { name: "Expand details" })).toHaveAttribute("aria-expanded", "false");
    await user.click(within(sheet).getByRole("button", { name: "Expand details" }));
    expect(within(sheet).getByRole("button", { name: "Shrink details" })).toHaveAttribute("aria-expanded", "true");
    expect(item.closest("[inert]")).toHaveAttribute("aria-hidden", "true");
    expect(screen.queryByRole("list", { name: "Things to open" })).not.toBeInTheDocument();
    expect(within(modes).getByRole("button", { name: "Switch" })).not.toHaveAttribute("tabindex", "-1");
    const more = within(modes).getByRole("button", { name: "More for Client work" });
    await user.click(more);
    const menu = screen.getByRole("menu", { name: "More for Client work" });
    await waitFor(() => expect(within(menu).getByRole("menuitem", { name: "Rename" })).toHaveFocus());
    await user.keyboard("{Escape}");
    expect(more).toHaveFocus();
    expect(within(sheet).getByRole("button", { name: "Shrink details" })).toBeInTheDocument();
    within(sheet).getByRole("heading", { name: "Figma" }).focus();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("complementary", { name: "Item details" })).not.toBeInTheDocument();
    expect(item.closest("[inert]")).toBeNull();
    await waitFor(() => expect(item).toHaveFocus());

    await user.click(within(inspector()).getByRole("button", { name: "More for Client work" }));
    await user.click(screen.getByRole("menuitem", { name: "Bench settings" }));
    expect(within(settings()).getByLabelText("Landing Workspace")).toBeInTheDocument();
    await user.click(within(settings()).getByRole("button", { name: "Done" }));
    expect(screen.queryByRole("complementary", { name: "Bench settings" })).not.toBeInTheDocument();
    expect(requests(calls, "activate")).toHaveLength(0);
  });

  it.each([480, 1440])("aligns the More menu inside the centre at %i px", async (width) => {
    const user = userEvent.setup();
    window.innerWidth = width;
    backend();
    renderPage();
    const more = await screen.findByRole("button", { name: "More for Client work" });
    await user.click(more);
    const menu = screen.getByRole("menu", { name: "More for Client work" });
    expect(menu).toHaveClass("menu-end");
    expect(within(menu).getAllByRole("menuitem").map((item) => item.textContent)).toEqual(["Rename", ...(width === 480 ? ["Bench settings"] : []), "Arrange windows…", "Recent runs", "Duplicate", "Delete…"]);
  });

  it("filters the opening order by display and position while keeping original numbers", async () => {
    const user = userEvent.setup();
    const extra = Array.from({ length: 7 }, (_, index) => ({ ...notes, id: `folder-${index}`, label: `Folder ${index + 1}` }));
    const calls = backend({ profiles: [{ ...clientWork, items: [slack, figma, ...extra] }] });
    renderPage();
    const search = await screen.findByRole("searchbox", { name: "Find an item" });
    await replaceText(user, search, "Built-in left half");
    expect(within(openingOrder()).getAllByRole("listitem")).toHaveLength(1);
    expect(orderItem("Figma")).toHaveAccessibleName(/^2\. Figma, Built-in · Left half/);
    expect(screen.getByText("1 of 9 items")).toBeInTheDocument();
    orderItem("Figma").focus();
    await user.keyboard("{Alt>}{ArrowUp}{/Alt}");
    expect(requests(calls, "save")).toHaveLength(0);

    search.focus();
    await user.keyboard("{Escape}");
    expect(search).toHaveValue("");
    expect(within(openingOrder()).getAllByRole("listitem")).toHaveLength(9);
    await replaceText(user, search, "unmatched");
    expect(screen.getByText("No matching items.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Clear search" }));
    expect(search).toHaveValue("");
  });

  it("reorders through Alt and dragging and keeps the selected item", async () => {
    const user = userEvent.setup();
    const calls = backend();
    renderPage();
    await loaded();
    await user.click(orderItem("Figma"));
    await waitFor(() => expect(within(itemDetails()).getByRole("heading", { name: "Figma" })).toHaveFocus());
    orderItem("Figma").focus();
    await user.keyboard("{Alt>}{ArrowDown}{/Alt}");
    await waitFor(() => expect(lastSaved(calls)[0].items.map(({ id }) => id)).toEqual(["slack", "figma"]));
    expect(orderItem("Figma")).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByText("Figma moved to position 2 of 2.")).toBeInTheDocument();

    vi.spyOn(openingOrder(), "getBoundingClientRect").mockReturnValue(new DOMRect(0, 0, 300, 80));
    within(openingOrder()).getAllByRole("listitem").forEach((row) => {
      Object.defineProperties(row, { offsetTop: { get: () => [...row.parentElement!.children].indexOf(row) * 40 }, offsetHeight: { value: 40 } });
    });
    const grip = within(openingOrder()).getByRole("button", { name: /Move Slack/ });
    fireEvent.pointerDown(grip, { button: 0, isPrimary: true, pointerId: 1, clientX: 10, clientY: 10 });
    fireEvent.pointerMove(grip, { pointerId: 1, clientX: 10, clientY: 79 });
    expect(within(openingOrder()).getAllByRole("listitem").map((row) => row.dataset.k)).toEqual(["figma", "slack"]);
    fireEvent.pointerMove(grip, { pointerId: 1, clientX: 10, clientY: 79 });
    expect(within(openingOrder()).getAllByRole("listitem").map((row) => row.dataset.k)).toEqual(["figma", "slack"]);
    fireEvent.pointerUp(grip, { pointerId: 1 });
    await waitFor(() => expect(lastSaved(calls)[0].items.map(({ id }) => id)).toEqual(["figma", "slack"]));
    expect(within(itemDetails()).getByRole("heading", { name: "Figma" })).toBeInTheDocument();
  });

  it("moves the selected item directly to either end from its details", async () => {
    const user = userEvent.setup();
    const extra = Array.from({ length: 6 }, (_, index) => ({ ...notes, id: `folder-${index}`, label: `Folder ${index + 1}` }));
    const calls = backend({ profiles: [{ ...clientWork, items: [slack, notes, figma, ...extra] }] });
    renderPage();
    await loaded();
    await user.click(orderItem("Notes"));
    const details = itemDetails();
    const order = within(details).getByRole("region", { name: "Opening order" });
    await user.click(within(order).getByRole("button", { name: "Move to last" }));
    await waitFor(() => expect(lastSaved(calls)[0].items.map(({ id }) => id)).toEqual(["slack", "figma", ...extra.map(({ id }) => id), "notes"]));
    expect(within(order).getByRole("status")).toHaveTextContent("9th of 9");
    expect(within(order).getByRole("button", { name: "Move to last" })).toBeDisabled();
    await user.click(within(order).getByRole("button", { name: "Move to first" }));
    await waitFor(() => expect(lastSaved(calls)[0].items.map(({ id }) => id)).toEqual(["notes", "slack", "figma", ...extra.map(({ id }) => id)]));
    expect(within(order).getByRole("status")).toHaveTextContent("1st of 9");
    expect(orderItem("Notes")).toHaveAttribute("aria-pressed", "true");
  });

  it("reorders the clicked item with Alt and the arrow keys while its details have focus", async () => {
    const user = userEvent.setup();
    const calls = backend();
    renderPage();
    await loaded();
    const names = () => lastSaved(calls)[0].items.map(({ label }) => label);
    await user.click(orderItem("Figma"));
    await waitFor(() => expect(screen.getByRole("heading", { name: "Figma", level: 2 })).toHaveFocus());
    await user.keyboard("{Alt>}{ArrowDown}{/Alt}");
    await waitFor(() => expect(names()).toEqual(["Slack", "Figma"]));
    expect(screen.getByText("Figma moved to position 2 of 2.")).toBeInTheDocument();
    await user.keyboard("{Alt>}{ArrowDown}{/Alt}{ArrowUp}");
    await user.click(await screen.findByRole("button", { name: "Edit Figma" }));
    await user.click(await screen.findByRole("textbox", { name: "Name" }));
    await user.keyboard("{Alt>}{ArrowUp}{/Alt}{Escape}");
    expect(requests(calls, "save")).toHaveLength(1);
    await user.keyboard("{Alt>}{ArrowUp}{/Alt}");
    await waitFor(() => expect(names()).toEqual(["Figma", "Slack"]));
  });

  it("reorders with the arrow keys after a click on a handle that the browser does not focus", async () => {
    const user = userEvent.setup();
    const calls = backend();
    renderPage();
    await loaded();
    fireEvent.click(screen.getByRole("button", { name: /^Move Figma/ }), { detail: 1 });
    await user.keyboard("{ArrowDown}");
    await waitFor(() => expect(lastSaved(calls)[0].items.map(({ label }) => label)).toEqual(["Slack", "Figma"]));
  });

  it("keeps focus on the order buttons when a move reaches either end", async () => {
    const user = userEvent.setup();
    const extra = Array.from({ length: 6 }, (_, index) => ({ ...notes, id: `folder-${index}`, label: `Folder ${index + 1}` }));
    backend({ profiles: [{ ...clientWork, items: [slack, notes, figma, ...extra] }] });
    renderPage();
    await loaded();
    await user.click(orderItem("Notes"));
    const order = within(itemDetails()).getByRole("region", { name: "Opening order" });
    await user.click(within(order).getByRole("button", { name: "Earlier" }));
    expect(within(order).getByRole("status")).toHaveTextContent("1st of 9");
    await waitFor(() => expect(within(order).getByRole("button", { name: "Later" })).toHaveFocus());
    await user.click(within(order).getByRole("button", { name: "Move to last" }));
    expect(within(order).getByRole("status")).toHaveTextContent("9th of 9");
    await waitFor(() => expect(within(order).getByRole("button", { name: "Move to first" })).toHaveFocus());
  });

  it("prefers the connected setup and keeps other saved layouts as previews", async () => {
    const user = userEvent.setup();
    const studio: SavedLayout = { ...desk, displays: ["d2"], displayNames: { d2: "Studio Display" },
      placements: [{ ...desk.placements[0], id: "studio-figma", displayId: "d2" }] };
    const calls = backend({ profiles: [{ ...clientWork, layouts: [studio, desk] }] });
    renderPage();
    const setup = await screen.findByRole("combobox", { name: "Display setup" });
    await waitFor(() => expect(setup).toHaveTextContent("Built-in"));
    await choose(user, setup, /Studio Display.*Saved preview/);
    expect(setup).toHaveTextContent("Studio Display");
    expect(screen.getByText("Disconnected displays are shown at an estimated size. Their saved positions are kept.")).toBeInTheDocument();
    expect(screen.getByText("Not connected")).toBeInTheDocument();
    expect(screen.getByText("Runs use Built-in with these displays connected.")).toBeInTheDocument();
    expect(requests(calls, "save")).toHaveLength(0);

    await user.click(screen.getByRole("button", { name: "Adjust…" }));
    const dialog = screen.getByRole("dialog", { name: "Client work" });
    expect(within(dialog).getByRole("tab", { name: /Studio Display/ })).toHaveAttribute("aria-selected", "true");
    expect(within(dialog).getByRole("tab", { name: /Built-in/ })).toHaveAttribute("aria-selected", "false");
    await user.click(within(dialog).getByRole("button", { name: "Remove the Studio Display setup" }));
    await user.keyboard("{Escape}");
    expect(screen.getByRole("dialog", { name: "Client work" })).toBeInTheDocument();
    expect(requests(calls, "save")).toHaveLength(0);
    await user.click(within(dialog).getByRole("button", { name: "Remove the Studio Display setup" }));
    await user.click(within(within(dialog).getByRole("alert")).getByRole("button", { name: "Remove" }));
    await waitFor(() => expect(lastSaved(calls)[0].layouts).toEqual([desk]));
  });

  it("shows a failed save inside the Arrange windows dialog", async () => {
    const user = userEvent.setup();
    const studio: SavedLayout = { ...desk, displays: ["d2"], displayNames: { d2: "Studio Display" },
      placements: [{ ...desk.placements[0], id: "studio-figma", displayId: "d2" }] };
    backend({ profiles: [{ ...clientWork, layouts: [studio, desk] }], refuse: "Disk full" });
    renderPage();
    await user.click(await screen.findByRole("button", { name: "Adjust…" }));
    const dialog = screen.getByRole("dialog", { name: "Client work" });
    expect(within(dialog).getByText("Changes save as you go.")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: /^Remove the .* setup$/ }));
    await user.click(within(within(dialog).getByRole("alert")).getByRole("button", { name: "Remove" }));
    expect(await within(dialog).findByText(/^not saved: .*Disk full/)).toBeInTheDocument();
  });

  it("keeps same-ID setups distinct when choosing a map preview or editing it in Arrange", async () => {
    const user = userEvent.setup();
    const smaller: SavedLayout = { ...desk, displayWorkAreas: { d1: { ...builtIn.workArea, width: 1280 } },
      placements: [{ ...desk.placements[0], id: "small", title: "Smaller setup" }] };
    const calls = backend({ profiles: [{ ...clientWork, layouts: [smaller, measuredDesk] }] });
    renderPage();
    const setup = await screen.findByRole("combobox", { name: "Display setup" });
    await choose(user, setup, /Built-in.*Saved preview.*1280/);
    expect(orderItem("Figma")).toHaveAccessibleName(/Smaller setup/);
    await user.click(screen.getByRole("button", { name: "Adjust…" }));
    const dialog = screen.getByRole("dialog", { name: "Client work" });
    expect(within(dialog).getByRole("tab", { name: /Built-in.*1280/ })).toHaveAttribute("aria-selected", "true");
    expect(within(dialog).getByRole("tab", { name: /Built-in.*1512/ })).toHaveAttribute("aria-selected", "false");
    await user.click(within(dialog).getByRole("button", { name: "Figma window" }));
    await user.click(within(dialog).getByRole("button", { name: "Right half" }));
    await waitFor(() => expect(lastSaved(calls)[0].layouts?.map(({ placements }) => placements[0].rect.x)).toEqual([50, 0]));
  });

  it("starts with the unique closest setup if no saved setup exactly matches", async () => {
    const user = userEvent.setup();
    const distant: SavedLayout = { ...desk, displays: ["d2", "d3"], displayNames: { d2: "Studio", d3: "External" },
      placements: [{ ...desk.placements[0], id: "studio", displayId: "d2" }] };
    const close: SavedLayout = { ...desk, displays: ["d1", "d2"], displayNames: { d1: "Built-in", d2: "Studio" } };
    backend({ profiles: [{ ...clientWork, layouts: [distant, close] }] });
    renderPage();
    const setup = await screen.findByRole("combobox", { name: "Display setup" });
    await waitFor(() => expect(setup).toHaveTextContent("Built-in + Studio"));
    await user.click(setup);
    expect(screen.getByRole("option", { name: /Built-in \+ Studio.*Closest setup for runs/ })).toHaveAttribute("aria-selected", "true");
  });

  it("lets you choose a titled placement from a stack and updates the preview beside the order", async () => {
    const user = userEvent.setup();
    const layout = { ...desk, placements: [
      { ...desk.placements[0], title: "Design" },
      { ...desk.placements[0], id: "p2", title: "Assets" },
      { ...desk.placements[0], id: "p3", itemId: "slack", rect: { x: 50, y: 0, width: 50, height: 100 } },
    ] };
    const calls = backend({ profiles: [{ ...clientWork, layouts: [layout] }] });
    renderPage();
    await user.click(await screen.findByRole("button", { name: "2 windows at Left half · Built-in" }));
    const picker = screen.getByRole("dialog");
    expect(screen.getByRole("region", { name: "Windows" })).not.toContainElement(picker);
    expect(inspector()).not.toContainElement(picker);
    expect(within(picker).getAllByRole("listitem")).toHaveLength(2);
    await user.click(within(picker).getByRole("button", { name: /Figma · Assets/ }));
    expect(orderItem("Figma")).toHaveAttribute("aria-pressed", "true");
    const pane = itemDetails();
    expect(within(pane).getByLabelText("Window for Figma")).toHaveTextContent("Assets");
    expect(within(pane).getByRole("img", { name: "Saved window position: Built-in · Left half" })).toBeInTheDocument();
    await user.click(within(pane).getByRole("button", { name: "Right half" }));
    expect(within(pane).getByRole("img", { name: "Saved window position: Built-in · Right half" })).toBeInTheDocument();
    await waitFor(() => expect(lastSaved(calls)[0].layouts?.[0].placements[1].rect.x).toBe(50));
    expect(lastSaved(calls)[0].layouts?.[0].placements[0].rect.x).toBe(0);

    await user.click(screen.getByRole("button", { name: "Choose from all 3 windows on Built-in" }));
    const all = screen.getByRole("dialog", { name: "Built-in" });
    expect(within(all).getAllByRole("listitem")).toHaveLength(3);
    await user.click(within(all).getByRole("button", { name: /Slack/ }));
    expect(orderItem("Slack")).toHaveAttribute("aria-pressed", "true");
  });

  it("changes the app in a dialog and leaves other platforms' targets alone", async () => {
    const user = userEvent.setup();
    const windows: Target = { type: "app", app: { kind: "exe", path: "C:/Apps/Figma.exe" } };
    const calls = backend({ profiles: [{ ...clientWork, items: [{ ...figma, targets: { ...figma.targets, windows } }, slack] }] });
    renderPage();
    await loaded();
    await user.click(orderItem("Figma"));
    expect(within(itemDetails()).queryByText("Other computers")).not.toBeInTheDocument();
    await user.click(within(await editApp(user, "Figma")).getByRole("button", { name: "Change the app for Figma" }));
    const dialog = screen.getByRole("dialog", { name: "Choose an app" });
    expect(itemDetails()).not.toContainElement(dialog);
    expect(within(dialog).getByRole("button", { name: "Enter an app ID by hand" })).toBeInTheDocument();
    await user.click(await within(dialog).findByRole("option", { name: "Linear" }));
    await waitFor(() => expect(lastSaved(calls)[0].items[0]).toMatchObject({ label: "Linear", targets: { macos: { type: "app", app: LINEAR }, windows } }));
    expect(within(screen.getByRole("dialog", { name: "Edit app" })).getByRole("button", { name: "Change the app for Linear" })).toHaveFocus();
    await user.click(screen.getByRole("button", { name: "Done" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it.each([480, 1200])("double-clicks an app row and edits it without launching at %dpx", async (width) => {
    const user = userEvent.setup();
    window.innerWidth = width;
    const calls = backend();
    renderPage();
    await loaded();
    const row = orderItem("Figma");
    await user.click(row);
    expect(row).toHaveAttribute("aria-pressed", "true");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    if (width === 480) {
      await act(() => new Promise((resolve) => setTimeout(resolve, 650)));
      expect(orderItem("Figma")).toBe(row);
      expect(row.closest("[inert]")).toBeNull();
      expect(screen.queryByRole("complementary", { name: "Item details" })).not.toBeInTheDocument();
    }
    await user.dblClick(row);
    const edit = within(screen.getByRole("dialog", { name: "Edit app" }));
    const name = edit.getByRole("textbox", { name: "Name" });
    expect(name).toHaveFocus();
    await replaceText(user, name, "Design");
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(orderItem("Design")).toHaveFocus();
    await waitFor(() => expect(lastSaved(calls)[0].items[0].label).toBe("Design"), { timeout: 2000 });
    expect(requests(calls, "activate")).toHaveLength(0);
  });

  it("opens compact app details from the row's More menu", async () => {
    const user = userEvent.setup();
    window.innerWidth = 480;
    backend();
    renderPage();
    await loaded();
    const menu = within(openingOrder()).getByRole("button", { name: "More for Figma" });
    await user.click(menu);
    await user.click(screen.getByRole("menuitem", { name: "App details" }));
    expect(within(itemDetails()).getByRole("switch", { name: "Include Figma when this Bench runs" })).toBeChecked();
    await user.click(within(itemDetails()).getByRole("button", { name: "Done" }));
    await waitFor(() => expect(menu).toHaveFocus());
  });

  it.each([
    { savedId: "dp", savedName: "HISENSE" },
    { savedId: "old", savedName: "DELL U2723QE" },
  ])("uses the live primary monitor for a position preset when the saved ID is $savedId", async ({ savedId, savedName }) => {
    const user = userEvent.setup();
    const external = { ...builtIn, id: "dp", name: "DELL U2723QE", primary: true };
    const laptop = { ...builtIn, name: "Laptop", primary: false, workArea: { ...builtIn.workArea, x: 1512 } };
    const current = { ...desk, displays: [builtIn.id, savedId], displayNames: { [builtIn.id]: "Laptop", [savedId]: savedName } };
    const calls = backend({ profiles: [{ ...clientWork, layouts: [current] }], displays: [external, laptop] });
    renderPage();
    await loaded();
    await user.click(orderItem("Slack"));
    await user.click(within(itemDetails()).getByRole("button", { name: "Right half" }));
    await waitFor(() => expect(lastSaved(calls)[0].layouts?.[0].placements[1]).toMatchObject({
      itemId: "slack", displayId: savedId, preferredDisplays: [{ id: external.id, name: external.name }],
    }));
  });

  it.each([480, 1200])("shows and focuses the first saved window despite a Workspace filter at %dpx", async (width) => {
    const user = userEvent.setup();
    window.innerWidth = width;
    const places = [{ ...desk.placements[0], title: "Design", desk: "Code" }, {
      ...desk.placements[0], id: "slack-primary", title: "Team", itemId: "slack", desk: "Mail",
      preferredDisplays: [{ name: "Offline screen" }], rect: { x: 50, y: 0, width: 50, height: 100 },
    }, {
      ...desk.placements[0], id: "slack-other", title: "Other", itemId: "slack", desk: "Code",
      rect: { x: 0, y: 0, width: 100, height: 100 },
    }];
    backend({ profiles: [{ ...clientWork, layouts: [{ ...desk, placements: places }], items: [...clientWork.items, notes] }] });
    renderPage();
    await loaded();
    const windows = within(screen.getByRole("region", { name: "Windows" }));
    await choose(user, windows.getByRole("combobox", { name: "Window Workspace" }), "Code");
    expect(windows.queryByRole("button", { name: /^Slack · Team window/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Show Notes on map" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Show Slack on map" }));
    expect(windows.getByRole("combobox", { name: "Window Workspace" })).toHaveTextContent("All Workspaces");
    const highlighted = windows.getByRole("button", { name: /^Slack · Team window, Right half · Preview on Built-in/ });
    expect(highlighted).toHaveAttribute("aria-pressed", "true");
    await waitFor(() => expect(highlighted).toHaveFocus());
  });

  it("draws the connected displays before anything has a place, and saves one with one click", async () => {
    const user = userEvent.setup();
    const calls = backend({ profiles: [{ ...clientWork, items: [slack], layouts: undefined }] });
    renderPage();
    const windows = await screen.findByRole("region", { name: "Windows" });
    expect(windows.compareDocumentPosition(openingOrder()) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(within(windows).queryByRole("button", { name: "Window arrangement" })).not.toBeInTheDocument();
    expect(within(windows).getByText("Nothing has a saved place yet")).toBeInTheDocument();
    expect(await within(windows).findByText("No windows saved here")).toBeInTheDocument();
    await user.click(within(windows).getByRole("button", { name: "Place Slack" }));
    expect(requests(calls, "save")).toHaveLength(0);
    await user.click(within(itemDetails()).getByRole("button", { name: "Right half" }));
    await waitFor(() => expect(lastSaved(calls)[0].layouts).toMatchObject([{ displays: ["d1"], placements: [{ itemId: "slack", displayId: "d1", rect: { x: 50, width: 50 } }] }]));
    expect(within(windows).getByRole("button", { name: /^Slack window, Right half/ })).toHaveAttribute("aria-pressed", "true");
    await user.click(within(itemDetails()).getByRole("button", { name: "Remove Built-in" }));
    await waitFor(() => expect(lastSaved(calls)[0].layouts?.[0].placements).toEqual([]));
  });

  it("uses a compositor command instead of drawing windows on Wayland", async () => {
    const user = userEvent.setup();
    backend({ profiles: [{ ...clientWork, waylandCommand: newShellCommand("niri msg action focus") }] });
    renderPage({ platform: "linux", wayland: true });
    const windows = await screen.findByRole("region", { name: "Windows" });
    expect(within(windows).getByText("niri msg action focus")).toBeInTheDocument();
    expect(within(windows).queryByLabelText("Display layout")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /on map/ })).not.toBeInTheDocument();
    await user.click(within(windows).getByRole("button", { name: "Change command…" }));
    expect(await screen.findByRole("dialog", { name: /Client work/ })).toBeInTheDocument();
    expect(screen.getByLabelText("Command")).toHaveValue("niri msg action focus");
  });

  it.each([true, false])("keeps the run with its renamed Bench and shows recovery when rerun is %s", async (rerun) => {
    const user = userEvent.setup();
    const command = { ...notes, id: "server", label: "Server", targets: { ...notes.targets, macos: { type: "command" as const, command: newShellCommand("make start") } } };
    let active = running("running", { items: [{ id: command.id, label: command.label, result: { state: "running" } }] });
    const calls = backend({ profiles: [{ ...clientWork, items: [...clientWork.items, command], rerunOnSwitch: rerun ? [command.id] : [] }], activation: () => active });
    renderPage();
    const progress = await screen.findByRole("region", { name: "Launch progress" });
    await user.click(orderItem("Figma"));
    await user.click(screen.getByRole("button", { name: "Client work. Rename" }));
    await replaceText(user, screen.getByRole("textbox", { name: "Bench name" }), "Studio");
    await user.click(within(inspector()).getByRole("button", { name: "Save" }));
    await waitFor(() => expect(lastSaved(calls)[0].name).toBe("Studio"));
    expect(within(progress).getByRole("button", { name: "Stop" })).toBeInTheDocument();
    expect(orderItem("Figma")).toHaveAttribute("aria-pressed", "true");

    active = running("finished", { items: [{ id: command.id, label: command.label, result: { state: "failed", reason: "Wrong folder" } }] });
    const recover = await within(progress).findByRole("button", { name: "Show Server" });
    expect(within(progress).getByText(/^Fix/, { exact: false })).toHaveTextContent(`Fix Server, then ${rerun ? "Switch." : "Launch again."}`);
    await user.click(recover);
    expect(within(itemDetails()).getByRole("heading", { name: "Server" })).toBeInTheDocument();
    expect(within(itemDetails()).getByText(/^Fix it, then/)).toHaveTextContent(rerun ? "Fix it, then Switch to run it again without reopening the rest." : "Fix it, then Launch the Bench again.");
  });

  it("starts empty and opens the New Bench dialog either way", async () => {
    const user = userEvent.setup();
    backend({ profiles: [] });
    renderPage();
    expect(await screen.findByRole("heading", { name: "Open a whole project in one go" })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Start blank" }));
    expect(screen.getByRole("dialog", { name: "Untitled Bench" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Close" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "From what's open now" }));
    expect(screen.getByRole("dialog", { name: "Keep what you have open" })).toBeInTheDocument();
    expect(await screen.findByRole("checkbox", { name: /Figma/ })).not.toBeChecked();
  });

  it("moves focus to the empty page after deleting the last Bench", async () => {
    const user = userEvent.setup();
    backend({ profiles: [writing] });
    renderPage();
    await user.click(await screen.findByRole("button", { name: "More for Writing" }));
    await user.click(screen.getByRole("menuitem", { name: "Delete…" }));
    await user.click(screen.getByRole("button", { name: "Delete" }));
    expect(await screen.findByRole("heading", { name: "Open a whole project in one go" })).toBeInTheDocument();
    await waitFor(() => expect(screen.getByRole("button", { name: "From what's open now" })).toHaveFocus());
  });

  it("moves focus to the first Bench after creating it from the empty page", async () => {
    const user = userEvent.setup();
    backend({ profiles: [] });
    renderPage();
    await user.click(await screen.findByRole("button", { name: "From what's open now" }));
    await user.click(await screen.findByRole("checkbox", { name: /Figma/ }));
    await user.click(screen.getByRole("button", { name: "Continue with 1 thing" }));
    await replaceText(user, screen.getByLabelText("Name"), "Design");
    await user.click(screen.getByRole("button", { name: "Create Bench" }));
    await waitFor(() => expect(row("Design")).toHaveFocus());
  });

  it("creates a bench from what's open and selects it", async () => {
    const user = userEvent.setup();
    const calls = backend({ profiles: [writing] });
    renderPage();
    await user.click(await screen.findByRole("button", { name: "New" }));
    const dialog = screen.getByRole("dialog", { name: "How do you want to start?" });
    await user.click(within(dialog).getByRole("button", { name: /From what's open now/ }));
    await user.click(await screen.findByRole("checkbox", { name: /Figma/ }));
    await user.click(screen.getByRole("button", { name: "Continue with 1 thing" }));
    await replaceText(user, screen.getByLabelText("Name"), "Design");
    await user.click(screen.getByRole("button", { name: "Create Bench" }));

    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    await waitFor(() => expect(lastSaved(calls).map((p) => p.name)).toEqual(["Writing", "Design"]));
    expect(lastSaved(calls)[1].items[0].label).toBe("Figma");
    expect(within(inspector()).getByRole("button", { name: "Design. Rename" })).toBeInTheDocument();
    expect(screen.getByText("Created Design")).toBeInTheDocument();
  });

  it("lists benches with their keys and health, and selects one", async () => {
    const user = userEvent.setup();
    backend({ installed: (a) => a.kind !== "bundleId" || a.id !== "com.tinyspeck.slackmacgap" });
    renderPage();
    await loaded();
    const work = row("Client work");
    expect(work).toHaveAttribute("aria-current", "true");
    await waitFor(() => expect(work).toHaveTextContent("Needs attention"));
    expect(row("Writing")).toHaveTextContent("1 thing");
    expect(await within(work).findByText("c")).toBeInTheDocument();
    expect(screen.getByText("2 Benches · recipes you run")).toBeInTheDocument();

    await user.click(row("Writing"));
    expect(within(inspector()).getByRole("button", { name: "Writing. Rename" })).toBeInTheDocument();
    expect(row("Writing")).toHaveAttribute("aria-current", "true");

    const health = await screen.findByRole("button", { name: "1 Bench needs attention" });
    await user.click(health);
    expect(within(inspector()).getByRole("button", { name: "Client work. Rename" })).toBeInTheDocument();
    expect(within(inspector()).getByText("Not installed")).toBeInTheDocument();
  });

  it("says which window an app that opens your home folder is matched by", async () => {
    const user = userEvent.setup();
    backend();
    renderPage();
    await loaded();
    await user.dblClick(orderItem("Figma"));
    const edit = within(screen.getByRole("dialog", { name: "Edit app" }));
    const folder = edit.getByLabelText("Open a folder (optional)");
    await replaceText(user, folder, "/dev/nimble");
    expect(edit.getByText("Its window is the one with “nimble” in the title.")).toBeInTheDocument();
    await replaceText(user, folder, "~");
    expect(edit.getByText("Its window is the one with your home folder’s name in the title.")).toBeInTheDocument();
  });

  it("keeps a Bench's failed item marked after another Bench runs", async () => {
    const user = userEvent.setup();
    backend({ activation: () => running("finished", { id: 8, profileId: "writing", profileName: "Writing", items: [], earlierFailures: { work: { figma: "Wrong folder" } } }) });
    renderPage();
    await loaded();
    await waitFor(() => expect(row("Client work")).toHaveTextContent("Needs attention"));
    expect(row("Writing")).not.toHaveTextContent("Needs attention");
    expect(orderItem("Figma")).toHaveTextContent("Failed last run");
    await user.click(orderItem("Figma"));
    expect(within(itemDetails()).getByText(/Wrong folder/)).toBeInTheDocument();
  });

  it("forgets a refused launch once a newer run starts, but not the run that refused it", async () => {
    const user = userEvent.setup();
    let now: Activation | null = null;
    const other = { profileId: "writing", profileName: "Writing", items: [] };
    backend({
      activation: () => now,
      activate: () => {
        now = running("running", { ...other, id: 8 });
        throw new Error("A Bench is already running.");
      },
    });
    renderPage();
    await loaded();
    await user.click(await within(inspector()).findByRole("button", { name: "Launch" }));
    expect(await within(inspector()).findByRole("alert")).toHaveTextContent("A Bench is already running.");
    now = running("finished", { ...other, id: 8 });
    await waitFor(() => expect(within(inspector()).getByRole("button", { name: "Launch" })).toBeEnabled(), { timeout: 2000 });
    expect(within(inspector()).getByRole("alert")).toHaveTextContent("A Bench is already running.");

    now = running("finished", { id: 9 });
    await act(() => emit("workspace://activation"));
    expect(await screen.findByText("Client work is ready · 2 of 2")).toBeInTheDocument();
    expect(within(inspector()).queryByRole("alert")).not.toBeInTheDocument();
  });

  it("steps through each Bench that needs attention", async () => {
    const user = userEvent.setup();
    const design: Profile = { id: "design", name: "Design", items: [{ ...slack, id: "slack-2" }] };
    backend({ profiles: [clientWork, writing, design], installed: (a) => a.kind !== "bundleId" || a.id !== "com.tinyspeck.slackmacgap" });
    renderPage();
    await loaded();
    const health = await screen.findByRole("button", { name: "2 Benches need attention" });
    await user.click(row("Writing"));
    await user.click(health);
    expect(within(inspector()).getByRole("button", { name: "Client work. Rename" })).toBeInTheDocument();
    await user.click(health);
    expect(within(inspector()).getByRole("button", { name: "Design. Rename" })).toBeInTheDocument();
    await user.click(health);
    expect(within(inspector()).getByRole("button", { name: "Client work. Rename" })).toBeInTheDocument();
  });

  it("jumps from the window arrangement to the opening order", async () => {
    const user = userEvent.setup();
    backend();
    renderPage();
    await loaded();
    await user.click(screen.getByRole("button", { name: "Opening order" }));
    expect(screen.getByRole("heading", { name: /What opens/ })).toHaveFocus();
  });

  it("re-reads the displays on focus without capturing open windows", async () => {
    const calls = backend();
    renderPage();
    await screen.findByRole("heading", { name: "Benches" });
    const before = requests(calls, "displays").length;
    act(() => {
      window.dispatchEvent(new Event("focus"));
    });
    await waitFor(() => expect(requests(calls, "displays").length).toBeGreaterThan(before));
    expect(requests(calls, "openWindows")).toHaveLength(0);
  });

  it("shows a recovered copy and a workspace that needs fixing", async () => {
    backend({ snapshot: { recoveredFrom: "workspaces.toml was damaged.", profileErrors: { work: "Client work could not be read." } } });
    renderPage();
    const notice = await screen.findByText(/Opened the last good copy of your configuration\./);
    expect(notice).toHaveTextContent("Opened the last good copy of your configuration. workspaces.toml was damaged.");
    expect(within(notice).getByText("workspaces.toml", { selector: "code" })).toBeInTheDocument();
    expect(row("Client work")).toHaveTextContent("Needs fixing");
    expect(within(inspector()).getByRole("alert")).toHaveTextContent("Client work could not be read.");
    expect(screen.getByRole("button", { name: "Launch Client work" })).toBeDisabled();
  });

  it("renames in place and refuses a name another bench has", async () => {
    const user = userEvent.setup();
    const calls = backend();
    renderPage();
    await user.click(await screen.findByRole("button", { name: "Client work. Rename" }));
    const input = screen.getByRole("textbox", { name: "Bench name" });

    await replaceText(user, input, " writing ");
    expect(screen.getByRole("alert")).toHaveTextContent("Another Bench is already called “writing”. Choose another name.");
    expect(input).toHaveAttribute("aria-invalid", "true");
    await user.keyboard("{Enter}");
    expect(input).toBeInTheDocument();

    await replaceText(user, input, "  ");
    expect(screen.getByRole("alert")).toHaveTextContent("Give the Bench a name.");

    await user.keyboard("{Escape}");
    expect(screen.queryByRole("textbox", { name: "Bench name" })).not.toBeInTheDocument();
    expect(requests(calls, "save")).toHaveLength(0);

    await user.click(screen.getByRole("button", { name: "Client work. Rename" }));
    await replaceText(user, screen.getByRole("textbox", { name: "Bench name" }), "Client projects");
    await user.keyboard("{Enter}");
    await waitFor(() => expect(lastSaved(calls)[0].name).toBe("Client projects"));
    expect(within(inspector()).getByRole("button", { name: "Client projects. Rename" })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Client projects. Rename" }));
    await user.click(within(inspector()).getByRole("heading", { name: "What opens" }));
    expect(screen.queryByRole("textbox", { name: "Bench name" })).not.toBeInTheDocument();
    expect(requests(calls, "save")).toHaveLength(1);
  });

  it("launches in place, shows progress, then finishes and shows the activity", async () => {
    const user = userEvent.setup();
    let now: Activation | null = null;
    let launched = false;
    const calls = backend({
      activation: () => now,
      activate: () => {
        now = running();
        return now;
      },
      activity: () => (launched ? [{ at: Date.now(), mode: "activate", state: "finished", total: 2, done: 2, note: null }] : []),
    });
    renderPage();
    await loaded();
    const launch = await within(inspector()).findByRole("button", { name: "Launch" });
    expect(within(settings()).queryByText("Recent runs")).not.toBeInTheDocument();
    expect(requests(calls, "activity")).toHaveLength(0);
    await user.click(launch);

    expect(await screen.findByText(/Launching Client work… 0 of 2/)).toBeInTheDocument();
    expect(requests(calls, "activate")).toEqual([{ kind: "activate", profileId: "work", folder: "/config", basedOn: "r1" }]);
    const progress = screen.getByRole("region", { name: "Launch progress" });
    const disclosure = within(progress).getByText("Step results (2)");
    expect(disclosure.closest("details")).not.toHaveAttribute("open");
    await user.click(disclosure);
    expect(disclosure.closest("details")).toHaveAttribute("open");
    expect(within(within(progress).getByRole("list", { name: "Things opening" })).getByText("Opening…")).toBeInTheDocument();
    expect(within(inspector()).getByRole("button", { name: "Launch" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Launch Writing" })).toBeDisabled();

    launched = true;
    now = running("finished");
    expect(await screen.findByText("Client work is ready · 2 of 2", undefined, { timeout: 2000 })).toBeInTheDocument();
    const history = await recentRuns(user);
    expect(await within(history).findByText("Launched · 2 of 2 ready")).toBeInTheDocument();
    await user.click(within(history).getByRole("button", { name: "Close" }));
    expect(within(inspector()).getByRole("button", { name: "Launch" })).toBeEnabled();

    await user.click(within(progress).getByRole("button", { name: "Done" }));
    expect(screen.queryByRole("region", { name: "Launch progress" })).not.toBeInTheDocument();
    await waitFor(() => expect(within(inspector()).getByRole("button", { name: "Launch" })).toHaveFocus());
  });

  it("launches from the list and cancels a run", async () => {
    const user = userEvent.setup();
    let now: Activation | null = null;
    const calls = backend({
      activation: () => now,
      activate: () => {
        now = running();
        return now;
      },
      cancel: () => {
        now = running("cancelled", { items: [{ id: "figma", label: "Figma", result: { state: "completed" } }, { id: "slack", label: "Slack", result: { state: "cancelled" } }] });
        return now;
      },
    });
    renderPage();
    await user.click(await screen.findByRole("button", { name: "Launch Client work" }));
    await user.click(await screen.findByRole("button", { name: "Stop" }));
    expect(await screen.findByText(/Cancelled · 1 opened, 1 skipped/)).toBeInTheDocument();
    expect(requests(calls, "cancel")).toEqual([{ kind: "cancel", id: 7 }]);
  });

  it("puts the keyboard back on Launch once the Bench has run", async () => {
    const user = userEvent.setup();
    let now: Activation | null = null;
    backend({ activation: () => now, activate: () => { now = running("running", { inBar: true }); return now; } });
    const outside = document.body.appendChild(document.createElement("button"));
    renderPage();
    const launch = await screen.findByRole("button", { name: "Launch Client work" });
    await waitFor(() => expect(launch).toBeEnabled());
    launch.focus();
    await user.keyboard("{Enter}");
    await waitFor(() => expect(launch).toBeDisabled());
    act(() => {
      outside.focus();
      outside.remove();
    });
    expect(document.body).toHaveFocus();
    now = running("finished", { inBar: true });
    await waitFor(() => expect(launch).toHaveFocus(), { timeout: 2000 });
  });

  it("leaves progress to the Workspace bar but keeps Stop on the page", async () => {
    const user = userEvent.setup();
    let now: Activation = running("running", { inBar: true });
    const calls = backend({ activation: () => now, cancel: () => { now = running("cancelling", { inBar: true }); return now; } });
    renderPage();
    await loaded();
    const stop = await within(inspector()).findByRole("button", { name: "Stop" });
    expect(screen.queryByRole("region", { name: "Launch progress" })).not.toBeInTheDocument();
    await user.click(stop);
    await waitFor(() => expect(requests(calls, "cancel")).toEqual([{ kind: "cancel", id: 7 }]));
    await waitFor(() => expect(stop).toBeDisabled());

    now = running("finished", { inBar: true });
    await waitFor(() => expect(screen.queryByRole("button", { name: "Stop" })).not.toBeInTheDocument(), { timeout: 2000 });
    expect(screen.queryByText(/Client work is ready/)).not.toBeInTheDocument();
    await waitFor(() => expect(within(inspector()).getByRole("button", { name: "Launch" })).toHaveFocus());
  });

  it("shows the step results for a problem the Workspace bar links to", async () => {
    backend({ activation: () => running("finished", { inBar: true, items: [{ id: "figma", label: "Figma", result: { state: "failed", reason: "Not found" } }] }) });
    renderPage();
    const progress = await screen.findByRole("region", { name: "Launch progress" });
    expect(within(progress).getByText("Step results (1)")).toBeInTheDocument();
    expect(within(progress).getByRole("button", { name: "Show Figma" })).toBeInTheDocument();
  });

  it("shows a launch that fails to start", async () => {
    const user = userEvent.setup();
    backend({
      activate: () => {
        throw new Error("profile changed");
      },
    });
    renderPage();
    await loaded();
    await user.click(await within(inspector()).findByRole("button", { name: "Launch" }));
    const alert = await within(inspector()).findByRole("alert");
    expect(alert).toHaveTextContent("profile changed");
    expect(orderItem("Figma").closest(".wi-scroll")).not.toContainElement(alert);
    await user.click(row("Writing"));
    expect(within(inspector()).queryByRole("alert")).not.toBeInTheDocument();
    await user.click(row("Client work"));
    expect(within(inspector()).getByRole("alert")).toHaveTextContent("profile changed");
  });

  it("names the Bench whose unfinished edit holds up saving", async () => {
    const user = userEvent.setup();
    const site: Action = { id: "site", label: "Site", targets: { macos: { type: "url", url: "https://example.com" }, windows: OFF, linux: OFF } };
    backend({ profiles: [{ ...clientWork, items: [site] }, writing] });
    renderPage();
    await loaded();
    orderItem("Site").focus();
    await user.keyboard("{Enter}");
    await user.clear(within(itemDetails()).getByLabelText("Address"));
    await user.click(row("Writing"));
    expect(await within(inspector()).findByText(/^not saved yet: Client work needs fixing first\. /)).toBeInTheDocument();
    await user.click(row("Client work"));
    expect(within(inspector()).queryByText(/needs fixing first/)).not.toBeInTheDocument();
  });

  it("keeps a finished run dismissed after leaving the page", async () => {
    const user = userEvent.setup();
    backend({ activation: () => running("finished") });
    const { leavePage, returnToPage } = renderPage();
    await user.click(within(await screen.findByRole("region", { name: "Launch progress" })).getByRole("button", { name: "Done" }));
    leavePage();
    expect(screen.queryByRole("list", { name: "Bench list" })).not.toBeInTheDocument();
    returnToPage();
    await loaded();
    await act(async () => {});
    expect(screen.queryByRole("region", { name: "Launch progress" })).not.toBeInTheDocument();
  });

  it("shows a launch that fails to start while the narrow details sheet is expanded", async () => {
    const user = userEvent.setup();
    window.innerWidth = 480;
    backend({
      activate: () => {
        throw new Error("profile changed");
      },
    });
    renderPage();
    await loaded();
    orderItem("Figma").focus();
    await user.keyboard("{Enter}");
    await user.click(within(itemDetails()).getByRole("button", { name: "Expand details" }));
    await user.click(within(inspector()).getByRole("button", { name: "Launch" }));
    const alert = await within(inspector()).findByRole("alert");
    expect(alert).toHaveTextContent("profile changed");
    expect(alert.closest("[inert]")).toBeNull();
    expect(within(itemDetails()).getByRole("button", { name: "Shrink details" })).toBeInTheDocument();
  });

  it("explains when Rearrange is unavailable and keeps another Bench’s run visible", async () => {
    const user = userEvent.setup();
    let now: Activation | null = null;
    const calls = backend({
      activation: () => now,
      restore: () => {
        now = running("running", { mode: "restore" });
        return now;
      },
    });
    renderPage();
    await loaded();
    await user.click(await within(inspector()).findByRole("button", { name: "Rearrange" }));
    await waitFor(() => expect(requests(calls, "restore")).toEqual([{ kind: "restore", profileId: "work", folder: "/config", basedOn: "r1" }]));
    expect(await screen.findByText(/Rearranging Client work…/)).toBeInTheDocument();

    await user.click(row("Writing"));
    const unavailable = within(inspector()).getByRole("button", { name: "Rearrange" });
    expect(unavailable).toBeDisabled();
    expect(unavailable).toHaveAccessibleDescription("Add an app first.");
    expect(within(inspector()).getByRole("button", { name: "Stop" })).toBeInTheDocument();
  });

  it("switches in place from the inspector", async () => {
    const user = userEvent.setup();
    let now: Activation | null = null;
    const calls = backend({
      activation: () => now,
      switch: () => {
        now = running("running", { mode: "switch" });
        return now;
      },
    });
    renderPage();
    await loaded();
    await user.click(await within(inspector()).findByRole("button", { name: "Switch" }));
    await waitFor(() => expect(requests(calls, "switch")).toEqual([{ kind: "switch", profileId: "work", folder: "/config", basedOn: "r1" }]));
    expect(await screen.findByText(/Switching to Client work…/)).toBeInTheDocument();
  });

  it("finishes a run without inspecting other open apps", async () => {
    const calls = backend({ activation: () => running("finished") });
    renderPage();
    expect(await screen.findByText("Client work is ready · 2 of 2")).toBeInTheDocument();
    expect(requests(calls, "openWindows")).toHaveLength(0);
  });

  it("duplicates from the overflow menu and deletes after confirming", async () => {
    const user = userEvent.setup();
    const calls = backend();
    renderPage();
    const more = await screen.findByRole("button", { name: "More for Client work" });
    await user.click(more);
    expect(more).toHaveAttribute("aria-expanded", "true");
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();

    await user.click(more);
    await user.click(screen.getByRole("menuitem", { name: "Duplicate" }));
    await waitFor(() => expect(lastSaved(calls).map((p) => p.name)).toEqual(["Client work", "Writing", "Client work 2"]));
    expect(screen.getByText("Duplicated as Client work 2")).toBeInTheDocument();
    expect(within(inspector()).getByRole("button", { name: "Client work 2. Rename" })).toBeInTheDocument();
    await waitFor(() => expect(row("Client work 2")).toHaveFocus());

    await user.click(row("Client work"));
    await user.click(screen.getByRole("button", { name: "More for Client work" }));
    await user.click(screen.getByRole("menuitem", { name: "Delete…" }));
    expect(screen.getByRole("alert")).toHaveTextContent("Delete Client work? Its Leader Cuts keys stop working. This can't be undone.");
    await user.click(screen.getByRole("button", { name: "Keep" }));
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "More for Client work" }));
    await user.click(screen.getByRole("menuitem", { name: "Delete…" }));
    await user.click(screen.getByRole("button", { name: "Delete" }));
    await waitFor(() => expect(lastSaved(calls).map((p) => p.name)).toEqual(["Writing", "Client work 2"]));
    expect(within(inspector()).getByRole("button", { name: "Writing. Rename" })).toBeInTheDocument();
  });

  it("keeps save recovery and Stop after deleting the last Bench fails", async () => {
    const user = userEvent.setup();
    let active = running();
    const calls = backend({
      profiles: [clientWork],
      activation: () => active,
      refuse: "Disk full",
      cancel: () => { active = running("cancelled"); return active; },
    });
    renderPage();
    expect(await screen.findByRole("button", { name: "Stop" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "More for Client work" }));
    await user.click(screen.getByRole("menuitem", { name: "Delete…" }));
    await user.click(screen.getByRole("button", { name: "Delete" }));

    expect(screen.queryByRole("list", { name: "Bench list" })).not.toBeInTheDocument();
    expect(await screen.findByText(/not saved:.*Disk full/)).toBeInTheDocument();
    expect(screen.queryByText("Deleted Client work")).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Stop" }));
    await waitFor(() => expect(requests(calls, "cancel")).toEqual([{ kind: "cancel", id: active.id }]));

    await user.click(screen.getByRole("button", { name: "Retry save" }));
    await waitFor(() => expect(requests(calls, "save")).toHaveLength(2));
    await user.click(await screen.findByRole("button", { name: "Discard unsaved edits" }));
    await loaded();
    expect(row("Client work")).toBeInTheDocument();
  });

  it("marks excluded apps in the inspector and Arrange dialog as the backend says", async () => {
    const user = userEvent.setup();
    backend({ excluded: ["com.figma.Desktop"] });
    renderPage();
    await loaded();
    expect((await within(inspector()).findAllByText("Excluded · not positioned"))[0]).toBeInTheDocument();
    await arrange(user);
    const dialog = screen.getByRole("dialog");
    expect((await within(dialog).findByText(/Figma is excluded/)).closest("[role=status]")).toBeInTheDocument();
  });

  it("moves focus to the Bench that is shown after a delete", async () => {
    const user = userEvent.setup();
    const calls = backend();
    renderPage();
    await user.click(await screen.findByRole("button", { name: "More for Client work" }));
    await user.click(screen.getByRole("menuitem", { name: "Delete…" }));
    await user.click(screen.getByRole("button", { name: "Delete" }));
    await waitFor(() => expect(lastSaved(calls).map((p) => p.name)).toEqual(["Writing"]));
    await waitFor(() => expect(row("Writing")).toHaveFocus());
  });

  it("returns focus to the More button when a delete is kept, with Keep or Escape", async () => {
    const user = userEvent.setup();
    const calls = backend();
    renderPage();
    const more = await screen.findByRole("button", { name: "More for Client work" });
    await user.click(more);
    await user.click(screen.getByRole("menuitem", { name: "Delete…" }));
    expect(screen.getByRole("button", { name: "Keep" })).toHaveFocus();
    await user.click(screen.getByRole("button", { name: "Keep" }));
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    await waitFor(() => expect(more).toHaveFocus());

    await user.click(more);
    await user.click(screen.getByRole("menuitem", { name: "Delete…" }));
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    await waitFor(() => expect(more).toHaveFocus());
    expect(requests(calls, "save")).toHaveLength(0);
  });

  it("says a workspace with no keys can't be undeleted", async () => {
    const user = userEvent.setup();
    backend();
    renderPage();
    await loaded();
    await user.click(row("Writing"));
    await user.click(screen.getByRole("button", { name: "More for Writing" }));
    await user.click(screen.getByRole("menuitem", { name: "Delete…" }));
    expect(screen.getByRole("alert")).toHaveTextContent("Delete Writing? This can't be undone.");
  });

  it("adds several selected apps in one save", async () => {
    const user = userEvent.setup();
    const calls = backend({ apps: [
      { name: "Linear", app: LINEAR },
      { name: "Notes", app: { kind: "bundleId", id: "com.apple.Notes" } },
      { name: "Figma", app: FIGMA },
    ] });
    renderPage();
    const order = await screen.findByRole("region", { name: "What opens" });
    await user.click(within(order).getByRole("button", { name: "Add" }));
    await user.click(within(order).getByRole("menuitem", { name: /An app/ }));
    const installed = await screen.findByRole("listbox", { name: "Installed apps" });
    expect(await within(installed).findByRole("option", { name: /Figma/ })).toBeDisabled();
    const linear = within(installed).getByRole("option", { name: "Linear" });
    await user.click(within(installed).getByRole("option", { name: "Notes" }));
    await user.click(linear);
    expect(linear).toHaveAttribute("aria-selected", "true");
    expect(requests(calls, "save")).toHaveLength(0);

    await user.click(screen.getByRole("button", { name: "Add 2 apps" }));
    await waitFor(() => expect(lastSaved(calls)[0].items.map(({ label }) => label)).toEqual(["Figma", "Slack", "Notes", "Linear"]));
    expect(requests(calls, "save")).toHaveLength(1);
    expect(screen.queryByRole("listbox", { name: "Installed apps" })).not.toBeInTheDocument();
  });

  it("adds an app, a folder, a website and a command from Add", async () => {
    const user = userEvent.setup();
    const calls = backend();
    renderPage();
    const section = await screen.findByRole("region", { name: "What opens" });
    const add = async (kind: RegExp) => {
      await user.click(within(section).getByRole("button", { name: "Add" }));
      await user.click(within(section).getByRole("menuitem", { name: kind }));
    };

    await add(/An app/);
    await user.click(await screen.findByRole("option", { name: "Linear" }));
    await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Add 1 app" }));
    await waitFor(() => expect(lastSaved(calls)[0].items.map((item) => item.label)).toEqual(["Figma", "Slack", "Linear"]));
    expect(screen.getByText("Added 1 app to Client work")).toBeInTheDocument();

    await add(/A folder/);
    await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Choose folder…" }));
    await waitFor(() => expect(within(screen.getByRole("dialog")).getByLabelText("Folder")).toHaveValue("/Users/me/Projects"));
    await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Add folder" }));
    await waitFor(() => expect(lastItem(calls)?.targets.macos).toEqual({ type: "folder", path: "/Users/me/Projects" }));

    await add(/A website/);
    await replaceText(user, within(screen.getByRole("dialog")).getByLabelText("Address"), "https://linear.app/acme");
    await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Add website" }));
    await waitFor(() => expect(lastItem(calls)?.targets.macos).toEqual({ type: "url", url: "https://linear.app/acme" }));

    await add(/A command/);
    await replaceText(user, within(screen.getByRole("dialog")).getByLabelText("Command"), "docker compose up");
    await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Add command" }));
    await waitFor(() => expect(lastItem(calls)?.label).toBe("docker compose up"));
    expect(within(section).getByRole("heading", { name: "What opens" })).toHaveTextContent("What opens 6");

    await add(/A website/);
    await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Close" }));
    expect(screen.queryByLabelText("Address")).not.toBeInTheDocument();
  });

  it.each([["A website", "Address"], ["A command", "Command"]])("focuses the field when %s opens and returns focus to Add", async (kind, field) => {
    const user = userEvent.setup();
    backend();
    renderPage();
    const section = await screen.findByRole("region", { name: "What opens" });
    const add = within(section).getByRole("button", { name: "Add" });
    await user.click(add);
    await user.click(within(section).getByRole("menuitem", { name: new RegExp(kind) }));
    const input = within(screen.getByRole("dialog")).getByLabelText(field);
    expect(input).toHaveFocus();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(add).toHaveFocus();
  });

  it("returns focus to Change… and goes back with Esc from the page body, but not from under an open layer", async () => {
    const user = userEvent.setup();
    backend();
    renderPage();
    await loaded();
    await user.click(orderItem("Figma"));
    const edit = await editApp(user, "Figma");
    await user.click(within(edit).getByRole("button", { name: "Change the app for Figma" }));
    const search = screen.getByRole("combobox", { name: "Search apps" });
    expect(search).toHaveFocus();
    const escape = async () => {
      (document.activeElement as HTMLElement).blur();
      await user.keyboard("{Escape}");
    };
    await escape();
    expect(itemDetails()).toBeInTheDocument();
    search.focus();
    await user.keyboard("{Escape}");
    const change = within(edit).getByRole("button", { name: "Change the app for Figma" });
    expect(change).toHaveFocus();
    await user.keyboard("{Escape}");
    expect(within(itemDetails()).getByRole("button", { name: "Edit Figma" })).toHaveFocus();

    const more = screen.getByRole("button", { name: "More for Client work" });
    await user.click(more);
    await escape();
    expect(itemDetails()).toBeInTheDocument();
    await user.click(more);
    await user.click(screen.getByRole("button", { name: "Client work. Rename" }));
    await replaceText(user, screen.getByRole("textbox", { name: "Bench name" }), "");
    await escape();
    expect(itemDetails()).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    await escape();
    expect(screen.queryByRole("complementary", { name: "Item details" })).not.toBeInTheDocument();
    expect(settings()).toBeInTheDocument();
  });

  it("drags an app onto a display, moves a placed window and cancels with Escape", async () => {
    const titled = { ...desk, placements: [{ ...desk.placements[0], title: "Design", desk: "Code" }] };
    const calls = backend({ profiles: [{ ...clientWork, layouts: [titled] }] });
    renderPage();
    await loaded();
    const windows = screen.getByRole("region", { name: "Windows" });
    const display = await within(windows).findByRole("group", { name: "Built-in" });
    vi.spyOn(display, "getBoundingClientRect").mockReturnValue(new DOMRect(100, 100, 400, 200));
    const drag = (from: HTMLElement, x: number, y: number) => {
      fireEvent.pointerDown(from, { button: 0, isPrimary: true, pointerId: 1, clientX: 0, clientY: 0 });
      fireEvent.pointerMove(from, { pointerId: 1, clientX: x, clientY: y });
    };
    drag(orderItem("Slack"), 490, 110);
    expect(within(display).getByText("Top-right quarter")).toBeInTheDocument();
    fireEvent.keyDown(document.body, { key: "Escape" });
    fireEvent.pointerUp(window, { pointerId: 1 });
    expect(within(display).queryByText("Top-right quarter")).not.toBeInTheDocument();
    drag(orderItem("Slack"), 700, 700);
    fireEvent.pointerUp(window, { pointerId: 1 });
    expect(requests(calls, "save")).toHaveLength(0);

    drag(within(windows).getByRole("button", { name: "Place Slack" }), 490, 200);
    fireEvent.pointerUp(window, { pointerId: 1 });
    await waitFor(() => expect(lastSaved(calls)[0].layouts?.[0].placements[1]).toMatchObject({ itemId: "slack", displayId: "d1", rect: { x: 50, y: 0, width: 50, height: 100 } }));
    drag(within(windows).getByRole("button", { name: /^Figma · Design window/ }), 300, 200);
    fireEvent.pointerUp(window, { pointerId: 1 });
    await waitFor(() => expect(lastSaved(calls)[0].layouts?.[0].placements[0]).toEqual({ ...titled.placements[0], preferredDisplays: [{ id: "d1", name: "Built-in" }], rect: { x: 0, y: 0, width: 100, height: 100 } }));
  });

  it("turns items off without losing them, and can't run with every item off", async () => {
    const user = userEvent.setup();
    const calls = backend({ installed: () => false });
    renderPage();
    await loaded();
    await screen.findByRole("button", { name: "1 Bench needs attention" });
    await user.click(orderItem("Figma"));
    await user.click(within(itemDetails()).getByRole("switch", { name: "Include Figma when this Bench runs" }));
    await waitFor(() => expect(lastSaved(calls)[0]).toMatchObject({ disabledItems: ["figma"], items: [figma, slack], layouts: [desk] }));
    expect(orderItem("Figma")).toHaveAccessibleName(/, Off$/);
    expect(row("Client work")).toHaveAttribute("aria-current", "true");
    await user.click(orderItem("Slack"));
    await user.click(within(itemDetails()).getByRole("switch", { name: "Include Slack when this Bench runs" }));
    await waitFor(() => expect(lastSaved(calls)[0].disabledItems).toEqual(["figma", "slack"]));
    expect(row("Client work")).toHaveTextContent("2 things · 2 off");
    expect(screen.queryByRole("button", { name: /needs attention/ })).not.toBeInTheDocument();
    const launch = within(inspector()).getByRole("button", { name: "Launch" });
    expect(launch).toBeDisabled();
    await waitFor(() => expect(launch).toHaveAccessibleDescription("Every item is off. Turn one on to run this Bench."));
  });

  it("saves an app's folder and arguments from Edit app", async () => {
    const user = userEvent.setup();
    const calls = backend();
    renderPage();
    await loaded();
    await user.click(orderItem("Figma"));
    const edit = within(await editApp(user, "Figma"));
    await user.click(edit.getByRole("button", { name: "Choose the folder to open" }));
    const target = (patch: object) => ({ type: "app", app: FIGMA, ...patch });
    await waitFor(() => expect(lastSaved(calls)[0].items[0].targets.macos).toEqual(target({ folder: "/Users/me/Projects" })), { timeout: 2000 });
    expect(orderItem("Figma")).toHaveAccessibleName(/folder Projects/);
    expect(edit.queryByText("Advanced")).not.toBeInTheDocument();
    expect(edit.getByLabelText("Arguments, one per line (optional)")).toHaveAttribute("spellcheck", "false");
    await replaceText(user, edit.getByLabelText("Arguments, one per line (optional)"), "--profile\nWork");
    await waitFor(() => expect(lastSaved(calls)[0].items[0].targets.macos).toEqual(target({ folder: "/Users/me/Projects", args: ["--profile", "Work"] })), { timeout: 2000 });
    await user.type(edit.getByLabelText("Arguments, one per line (optional)"), "{Enter}--new-window{Enter}");
    await waitFor(() => expect(lastSaved(calls)[0].items[0].targets.macos).toEqual(target({ folder: "/Users/me/Projects", args: ["--profile", "Work", "--new-window"] })), { timeout: 2000 });
    await replaceText(user, edit.getByLabelText("Arguments, one per line (optional)"), "--profile\nWork");
    await user.click(edit.getByRole("button", { name: "Clear the folder to open" }));
    await waitFor(() => expect(lastSaved(calls)[0].items[0].targets.macos).toEqual(target({ args: ["--profile", "Work"] })), { timeout: 2000 });
  });

  it("shows a layout per macOS destination across setups and honours explicit Leave as it is", async () => {
    const user = userEvent.setup();
    const code = { ...desk, placements: [{ ...desk.placements[0], desk: "Code" }] };
    const review = { ...desk, displays: ["other"], placements: [{ ...desk.placements[0], desk: "Review", displayId: "other" }] };
    const windows = { ...desk, platform: "windows" as const, placements: [{ ...desk.placements[0], desk: "Windows only" }] };
    const windowsFigma: Action = { ...figma, targets: { ...figma.targets, windows: { type: "app", app: { kind: "exe", path: "C:/Apps/Figma.exe" } } } };
    const calls = backend({ profiles: [{ ...clientWork, items: [windowsFigma, slack], landingDesk: "Mail", layouts: [code, review, windows], workspaceLayout: "zones" }] });
    renderPage();
    await loaded();
    const layouts = within(settings()).getByRole("region", { name: "Workspace layouts" });
    const codeLayout = within(layouts).getByRole("combobox", { name: "Code layout" });
    const mailLayout = within(layouts).getByRole("combobox", { name: "Mail layout" });
    const reviewLayout = within(layouts).getByRole("combobox", { name: "Review layout" });
    expect(codeLayout).toHaveTextContent("Zones");
    expect(mailLayout).toHaveTextContent("Zones");
    expect(reviewLayout).toHaveTextContent("Zones");
    expect(within(layouts).getAllByRole("combobox")).toHaveLength(3);
    await choose(user, codeLayout, "Tiles");
    await choose(user, mailLayout, "Scrolling");
    await choose(user, reviewLayout, "Leave as it is");
    await waitFor(() => expect(lastSaved(calls)[0]).toMatchObject({
      workspaceLayout: "zones", workspaceLayouts: { Code: "tiles", Mail: "scrolling", Review: "unchanged" },
    }));
    expect(reviewLayout).toHaveTextContent("Leave as it is");
  });

  it("offers the four kinds only for an item that isn't set up here", async () => {
    const user = userEvent.setup();
    const calls = backend({ profiles: [{ ...writing, items: [{ ...notes, targets: { ...notes.targets, macos: OFF } }] }] });
    renderPage();
    await loaded();
    await user.click(orderItem("Notes"));
    await user.click(within(within(itemDetails()).getByRole("group", { name: "Set up on this Mac" })).getByRole("button", { name: "Command" }));
    await replaceText(user, within(itemDetails()).getByLabelText("Command"), "ls");
    await user.click(within(itemDetails()).getByRole("button", { name: "Choose the folder to run in" }));
    await waitFor(() => expect(lastItem(calls)?.targets.macos).toMatchObject({ type: "command", command: { script: "ls", cwd: "/Users/me/Projects" } }), { timeout: 2000 });
    expect(within(itemDetails()).queryByRole("group", { name: "Set up on this Mac" })).not.toBeInTheDocument();
  });

  it("says what Launch does with and without saved places and apps", async () => {
    const user = userEvent.setup();
    backend({ profiles: [clientWork, { ...clientWork, id: "loose", name: "Loose", layouts: [] }, writing] });
    renderPage();
    await loaded();
    expect(screen.getByText(/then puts each window in its saved place/)).toBeInTheDocument();
    await user.click(row("Loose"));
    expect(screen.getByText("Opens everything in order. Windows open wherever their apps put them.")).toBeInTheDocument();
    await user.click(row("Writing"));
    expect(screen.getByText("Opens everything in order.")).toBeInTheDocument();
  });

  it("removes an item and its placements, and saves a quiet rename", async () => {
    const user = userEvent.setup();
    const calls = backend();
    renderPage();
    await loaded();
    const more = within(openingOrder()).getByRole("button", { name: "More for Figma" });
    more.focus();
    await user.keyboard("{ArrowDown}");
    const edit = screen.getByRole("menuitem", { name: "Edit" });
    expect(edit).toHaveFocus();
    await user.keyboard("{ArrowDown}");
    const remove = screen.getByRole("menuitem", { name: "Remove from Bench" });
    expect(remove).toHaveFocus();
    await user.click(remove);
    await waitFor(() => expect(lastSaved(calls)[0].items.map((item) => item.label)).toEqual(["Slack"]));
    expect(lastSaved(calls)[0].layouts?.[0].placements).toEqual([]);
    expect(screen.getByText("Removed Figma")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Undo" }));
    await waitFor(() => expect(lastSaved(calls)[0].layouts?.[0].placements).toEqual(desk.placements));
    expect(orderItem("Figma")).toBeInTheDocument();

    await user.click(orderItem("Slack"));
    await replaceText(user, within(await editApp(user, "Slack")).getByLabelText("Name"), "Slack chat");
    expect(within(inspector()).getByText("Saving…")).toBeInTheDocument();
    await waitFor(() => expect(lastSaved(calls)[0].items[1].label).toBe("Slack chat"), { timeout: 2000 });
    expect(await within(inspector()).findByText("Saved")).toBeInTheDocument();
  });

  it("keeps focus in the Window section after removing a saved position", async () => {
    const user = userEvent.setup();
    const calls = backend();
    renderPage();
    await loaded();
    await user.click(orderItem("Figma"));
    await user.click(within(itemDetails()).getByText("Exact position for Figma"));
    await user.click(within(itemDetails()).getByRole("button", { name: "Remove from this layout" }));
    await waitFor(() => expect(lastSaved(calls)[0].layouts?.[0].placements.some(({ itemId }) => itemId === "figma")).toBe(false));
    await waitFor(() => expect(within(itemDetails()).getByRole("button", { name: "Full" })).toHaveFocus());
  });

  it("removes an app from its details, like any other item", async () => {
    const user = userEvent.setup();
    const calls = backend();
    renderPage();
    await loaded();
    await user.click(orderItem("Figma"));
    await user.click(within(itemDetails()).getByRole("button", { name: "Remove from Bench" }));
    await waitFor(() => expect(lastSaved(calls)[0].items.map((item) => item.label)).toEqual(["Slack"]));
    expect(screen.getByText("Removed Figma")).toBeInTheDocument();
  });

  it("shows why a change is not saved yet", async () => {
    const user = userEvent.setup();
    const calls = backend();
    renderPage();
    await loaded();
    await user.click(orderItem("Slack"));
    const name = within(await editApp(user, "Slack")).getByLabelText("Name");
    await replaceText(user, name, "");
    expect(name).toHaveAttribute("aria-invalid", "true");
    expect(name).toHaveAccessibleDescription("Give it a name.");
    expect(await within(inspector()).findByText("not saved yet: Give each thing a name.", undefined, { timeout: 2000 })).toBeInTheDocument();
    expect(requests(calls, "save")).toHaveLength(0);
    expect(within(inspector()).getByRole("button", { name: "Launch" })).toHaveAttribute("aria-description", "Give each thing a name. Fix that, then run the Bench.");
  });

  it("shows a failed save", async () => {
    const user = userEvent.setup();
    const calls = mockCommands({
      workspace_request: ({ request }) => {
        if (request.kind === "load") return { folder: "/config", revision: "r1", recoveredFrom: null, config: { profiles: [writing] }, profileErrors: {} };
        if (request.kind === "save") throw new Error("changed outside Nimble");
        if (request.kind === "displays") return { platform: "macos", displays: [], wayland: false, unavailable: null };
        if (request.kind === "openWindows") throw new Error("no windows");
        if (request.kind === "activation") throw new Error("status down");
        if (request.kind === "activity") throw new Error("no activity");
        throw new Error(`Unexpected ${request.kind}`);
      },
      leader_request: ({ request }) => {
        if (request.kind === "load") throw new Error("no leaders");
        throw new Error("no status");
      },
    });
    renderPage();
    await loaded();
    expect(await within(inspector()).findByText(/status down/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Writing. Rename" }));
    await replaceText(user, screen.getByRole("textbox", { name: "Bench name" }), "Prose");
    await user.click(within(inspector()).getByRole("heading", { name: "What opens" }));
    expect(await within(inspector()).findByText(/^not saved: .*changed outside Nimble/)).toBeInTheDocument();
    expect(within(inspector()).getByRole("button", { name: "Prose. Rename" })).toBeInTheDocument();
    expect(within(inspector()).getByRole("button", { name: "Launch" })).toHaveAttribute("aria-description", "Your changes aren't saved. Retry save or discard unsaved edits, then run the Bench.");
    expect(requests(calls, "load").length).toBeGreaterThanOrEqual(2);
    expect(within(settings()).getByRole("button", { name: "Add a key in Leader Cuts" })).toBeDisabled();
    await user.click(within(inspector()).getByRole("button", { name: "Discard unsaved edits" }));
    expect(await within(inspector()).findByRole("button", { name: "Writing. Rename" })).toBeInTheDocument();
  });

  it("keeps the keyboard on Update from what's open while Nimble looks", async () => {
    const user = userEvent.setup();
    let finish = () => {};
    const looked = new Promise<OpenWindows>((resolve) => { finish = () => resolve({ ...openWindows(), available: false, reason: "Grant Accessibility first." }); });
    backend({ profiles: [{ ...clientWork, layouts: [measuredDesk] }, writing], open: () => looked });
    renderPage();
    const windows = await screen.findByRole("region", { name: "Windows" });
    await user.click(within(windows).getByRole("button", { name: /^Update from what's open/ }));
    const looking = within(windows).getByRole("button", { name: /^Looking at what's open/ });
    expect(looking).toBeEnabled();
    expect(looking).toHaveFocus();
    finish();
    expect(await screen.findByText("Grant Accessibility first.")).toBeInTheDocument();
    expect(within(windows).getByRole("button", { name: /^Update from what's open/ })).toHaveFocus();
  });

  it("captures and updates window positions from what's open", async () => {
    const user = userEvent.setup();
    let open: () => OpenWindows = () => openWindows();
    const calls = backend({ profiles: [{ ...clientWork, layouts: [measuredDesk] }, writing], open: () => open() });
    renderPage();
    const windows = await screen.findByRole("region", { name: "Windows" });
    expect(within(windows).getByText(/1 window placed/)).toBeInTheDocument();
    expect(within(windows).queryByRole("combobox", { name: "Display setup" })).not.toBeInTheDocument();

    open = () => ({ ...openWindows(), available: false, reason: "Grant Accessibility first." });
    await user.click(within(windows).getByRole("button", { name: /^Update from what's open/ }));
    expect(await screen.findByText("Grant Accessibility first.")).toBeInTheDocument();

    open = () => openWindows([]);
    await user.click(within(windows).getByRole("button", { name: /^Update from what's open/ }));
    expect(await screen.findByText("No windows are open.")).toBeInTheDocument();
    expect(within(screen.getByRole("dialog", { name: "Update from what's open" })).getByText("Client work")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Save chosen windows" })).toBeDisabled();
    await user.click(screen.getByRole("button", { name: "Cancel" }));

    open = () => {
      throw new Error("capture failed");
    };
    await user.click(within(windows).getByRole("button", { name: /^Update from what's open/ }));
    expect(await screen.findByText(/capture failed/)).toBeInTheDocument();

    open = () => openWindows([
      { id: "w1", app: FIGMA, appName: "Figma", title: "", displayId: "d1", rect: { x: 0, y: 0, width: 60, height: 100 } },
      { id: "w2", app: SLACK, appName: "Slack", title: "", displayId: "d1", rect: { x: 60, y: 0, width: 40, height: 100 } },
    ]);
    await user.click(within(windows).getByRole("button", { name: /^Update from what's open/ }));
    expect(await screen.findByRole("checkbox", { name: /Figma/ })).toBeChecked();
    expect(screen.getByRole("checkbox", { name: /Slack/ })).toBeChecked();
    await user.click(screen.getByRole("button", { name: "Save chosen windows" }));
    await waitFor(() => expect(lastSaved(calls)[0].layouts?.[0].placements.map((p) => p.rect.width)).toEqual([60, 40]));

    await user.click(row("Writing"));
    const empty = screen.getByRole("region", { name: "Windows" });
    expect(within(empty).getByText("Nothing has a saved place yet")).toBeInTheDocument();
    open = () => openWindows();
    await user.click(within(empty).getByRole("button", { name: /^Update from what's open/ }));
    expect(await screen.findByRole("checkbox", { name: /Figma/ })).not.toBeChecked();
    expect(screen.getByRole("button", { name: "Save chosen windows" })).toBeDisabled();
    await user.click(screen.getByRole("button", { name: "Cancel" }));
  });

  it("keeps a delayed capture dialog keyboard accessible above the narrow details sheet", async () => {
    const user = userEvent.setup();
    window.innerWidth = 480;
    let answer!: (value: OpenWindows) => void;
    const pending = new Promise<OpenWindows>((resolve) => { answer = resolve; });
    backend({ open: () => pending });
    renderPage();

    await user.click(await screen.findByRole("button", { name: /^Update from what's open/ }));
    expect(screen.getByRole("button", { name: "Looking at what's open…" })).toHaveAttribute("aria-disabled", "true");
    orderItem("Figma").focus();
    await user.keyboard("{Enter}");
    const heading = within(itemDetails()).getByRole("heading", { name: "Figma" });
    await waitFor(() => expect(heading).toHaveFocus());

    await act(async () => answer(openWindows()));
    const dialog = await screen.findByRole("dialog", { name: /^Update from what's open/ });
    expect(dialog.closest("[inert]")).toBeNull();
    const close = within(dialog).getByRole("button", { name: "Close" });
    const save = within(dialog).getByRole("button", { name: "Save chosen windows" });
    expect(close).toHaveFocus();
    await user.tab({ shift: true });
    expect(save).toHaveFocus();
    await user.tab();
    expect(close).toHaveFocus();
    await user.keyboard("{Escape}");
    expect(dialog).not.toBeInTheDocument();
    expect(heading).toHaveFocus();
  });

  it("keeps captured positions visible without claiming a failed capture was saved", async () => {
    const user = userEvent.setup();
    const calls = backend({ refuse: "Disk full" });
    renderPage();
    await user.click(await screen.findByRole("button", { name: /^Update from what's open/ }));
    const dialog = await screen.findByRole("dialog");
    expect(await within(dialog).findByRole("checkbox", { name: /Figma/ })).toBeChecked();
    await user.click(within(dialog).getByRole("button", { name: "Save chosen windows" }));

    expect(await within(inspector()).findByText(/not saved:.*Disk full/)).toBeInTheDocument();
    expect(orderItem("Figma")).toHaveAccessibleName(/Custom position/);
    expect(screen.queryByText(/Saved .* chosen window/)).not.toBeInTheDocument();
    expect(requests(calls, "save")).toHaveLength(1);
  });

  it("saves workspace edits, landing and opt-in capture without touching unticked windows", async () => {
    const user = userEvent.setup();
    const untouched = { ...desk.placements[0], id: "p2", itemId: "slack", desk: "Mail" };
    const calls = backend({ profiles: [{ ...clientWork, landingDesk: "Old", layouts: [{ ...measuredDesk, placements: [...desk.placements, untouched] }] }], open: () => openWindows([
      { ...openWindows().windows[0], assignment: { state: "managed", desk: "Code", order: 0 } },
      { ...openWindows().windows[0], id: "w2", app: SLACK, appName: "Slack", title: "Chat", assignment: { state: "skipped", reason: "Unmanaged window" } },
    ]) });
    renderPage();
    expect(await screen.findByText("Workspace “Old” is no longer configured.")).toBeInTheDocument();
    await choose(user, screen.getByLabelText("Landing Workspace"), "Code");
    await waitFor(() => expect(lastSaved(calls)[0].landingDesk).toBe("Code"));
    await user.click(orderItem("Figma"));
    await choose(user, screen.getByLabelText("Workspace"), "Mail");
    await waitFor(() => expect(lastSaved(calls)[0].layouts![0].placements[0].desk).toBe("Mail"));
    await choose(user, screen.getByLabelText("Workspace"), "None, use the position below");
    await waitFor(() => expect(lastSaved(calls)[0].layouts![0].placements[0].desk).toBeNull());
    await user.click(screen.getByRole("button", { name: /^Update from what's open/ }));
    const row = await screen.findByRole("checkbox", { name: /Slack/ });
    expect(row).toBeChecked();
    await user.click(row);
    await user.click(screen.getByLabelText("Capture Workspace and order"));
    expect(screen.getByText("Code · position 1")).toBeInTheDocument();
    expect(screen.getByText("Unmanaged window")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Save chosen windows" }));
    await waitFor(() => expect(lastSaved(calls)[0].layouts![0].placements[0].desk).toBe("Code"));
    expect(lastSaved(calls)[0].layouts![0].placements[1]).toEqual(untouched);
    expect(lastSaved(calls)[0].landingDesk).toBe("Code");
    await user.click(within(itemDetails()).getByRole("button", { name: "Back to Bench settings for Client work" }));
    await waitFor(() => expect(orderItem("Figma")).toHaveFocus());
    await choose(user, screen.getByLabelText("Landing Workspace"), "Stay where you are");
    await waitFor(() => expect(lastSaved(calls)[0].landingDesk).toBeNull());
  });

  it("ticks only the window showing the Bench's folder", async () => {
    const user = userEvent.setup();
    const editor: Action = { id: "editor", label: "Editor", targets: { macos: { type: "app", app: LINEAR, folder: "/Users/me/site" }, windows: OFF, linux: OFF } };
    const open = { ...openWindows().windows[0], app: LINEAR, appName: "Editor" };
    backend({ profiles: [{ ...clientWork, items: [editor], layouts: [{ ...measuredDesk, placements: [{ ...desk.placements[0], itemId: "editor" }] }] }], open: () => openWindows([
      { ...open, id: "w1", title: "main.ts - site" },
      { ...open, id: "w2", title: "main.ts - blog" },
    ]) });
    renderPage();
    await user.click(await screen.findByRole("button", { name: /^Update from what's open/ }));
    expect(await screen.findByRole("checkbox", { name: /main\.ts - site/ })).toBeChecked();
    expect(screen.getByRole("checkbox", { name: /main\.ts - blog/ })).not.toBeChecked();
  });

  it("opens the arrange dialog from the More menu", async () => {
    const user = userEvent.setup();
    backend();
    renderPage();
    await loaded();
    await arrange(user);
    const dialog = screen.getByRole("dialog", { name: "Client work" });
    expect(within(dialog).getByText("Changes save as you go.")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Done" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("shows the Leader Cuts key, and adds one for a Bench without any", async () => {
    const user = userEvent.setup();
    resetSettings();
    const calls = backend();
    const { onShowLeader } = renderPage();
    const keys = await screen.findByRole("region", { name: "Keys" });
    expect(await within(keys).findByText("launches it")).toBeInTheDocument();
    await user.click(within(keys).getByRole("button", { name: "Show in Leader Cuts" }));
    expect(onShowLeader).toHaveBeenCalledWith({ leaderId: "main", keys: ["c"] });

    await user.click(row("Writing"));
    await user.click(screen.getByRole("button", { name: "Add a key in Leader Cuts" }));
    expect(onShowLeader).toHaveBeenLastCalledWith({ leaderId: "main", keys: ["w"] });
    const leaderSaves = () => calls.filter(({ cmd, payload }) => cmd === "leader_request" && (payload as { request: { kind: string } }).request.kind === "saveConfig");
    await waitFor(() => expect(leaderSaves()).toHaveLength(1), { timeout: 2000 });
  });

  it("shows what blocks autosave in the save bar", async () => {
    const user = userEvent.setup();
    resetSettings();
    const stale: Leader = { ...mainLeader, items: [...mainLeader.items, { type: "workspace", key: "g", label: "Launch Gone", profileId: "gone", mode: "activate" }] };
    const calls = backend({ leaders: [stale] });
    renderPage();
    const keys = await screen.findByRole("region", { name: "Keys" });
    await within(keys).findByText("launches it");
    await user.click(row("Writing"));
    await user.click(screen.getByRole("button", { name: "Add a key in Leader Cuts" }));

    const bar = await screen.findByRole("region", { name: "Unsaved changes" });
    expect(within(bar).getByRole("alert")).toHaveTextContent("Launch Gone");
    expect(within(bar).getByRole("button", { name: "Save" })).toBeDisabled();
    await act(() => new Promise((resolve) => setTimeout(resolve, 900)));
    expect(calls.some(({ cmd, payload }) => cmd === "leader_request" && (payload as { request: { kind: string } }).request.kind === "saveConfig")).toBe(false);
  });

  it("reloads Recent runs when an activity event arrives after a run finishes", async () => {
    const user = userEvent.setup();
    let reads = 0;
    backend({
      activity: () => {
        reads += 1;
        return reads === 1 ? [] : [{
          at: Date.now(),
          mode: "activate",
          state: "finished",
          total: 2,
          done: 2,
          note: "2 of 2 settled",
        }];
      },
    });
    renderPage();
    await loaded();
    expect(reads).toBe(0);
    const recent = await recentRuns(user);
    expect(await within(recent).findByText(/Not run yet/)).toBeInTheDocument();
    await act(() => emit(ACTIVITY_EVENT, clientWork.id));
    expect(await within(recent).findByRole("list")).toHaveTextContent("2 of 2 settled");
    expect(reads).toBe(2);
    await user.keyboard("{Escape}");
    expect(screen.getByRole("button", { name: "More for Client work" })).toHaveFocus();
    await act(() => emit(ACTIVITY_EVENT, clientWork.id));
    expect(reads).toBe(2);
  });
});

describe.each<{ platform: "windows" | "linux"; editor: AppId; chat: AppId }>([
  { platform: "windows", editor: { kind: "exe", path: "C:/Apps/Editor.exe" }, chat: { kind: "exe", path: "C:/Apps/Chat.exe" } },
  { platform: "linux", editor: { kind: "desktopId", id: "editor" }, chat: { kind: "desktopId", id: "chat" } },
])("Bench Workspaces on $platform", ({ platform, editor, chat }) => {
  const item = (id: string, label: string, target: AppId): Action => ({ id, label, targets: { macos: { type: "app", app: { kind: "bundleId", id: `com.example.${id}` } }, windows: OFF, linux: OFF, [platform]: { type: "app", app: target } } });
  const placement = { title: "", displayId: "d1", rect: { x: 0, y: 0, width: 50, height: 100 } };
  const setup: SavedLayout = { ...measuredDesk, platform, placements: [
    { ...placement, id: "p1", itemId: "editor", desk: "code" },
    { ...placement, id: "p2", itemId: "chat" },
  ] };
  const macSetup: SavedLayout = { ...measuredDesk, placements: [{ ...placement, id: "mac", itemId: "editor", desk: "mac-only" }] };
  const project: Profile = { id: "project", name: "Project", items: [item("editor", "Editor", editor), item("chat", "Chat", chat)], layouts: [setup, macSetup] };

  function open(displays: Partial<Displays> | null) {
    const config = mockWorkspaceConfig({ benches: { folder: "/config", revision: "w1", recoveredFrom: null, config: { profiles: [project] }, profileErrors: {} } });
    const calls = mockCommands({
      workspace_request: config.benches(({ request }) => {
        switch (request.kind) {
          case "deskNames": return ["Code", "Mail"];
          case "deskIds": return [{ id: "code", name: "Code" }, { id: "post", name: "Mail" }];
          case "displays": return displays ? { platform, displays: [builtIn], wayland: false, unavailable: null, ...displays } : new Promise(() => {});
          case "excludedApps":
          case "checkApps": return request.apps.map(() => request.kind === "checkApps");
          case "activation": return null;
          case "activity":
          case "apps": return [];
          default: throw new Error(`Unexpected ${request.kind}`);
        }
      }),
      leader_request: ({ request }) => {
        if (request.kind === "load") return { config: { leaders: [] }, revision: "lr1", recoveredFrom: null };
        if (request.kind === "status") return { error: null, suggestions: [], nativeInput: true, portal: { state: "notUsed" } };
        throw new Error(`Unexpected ${request.kind}`);
      },
    });
    renderPage({ platform, wayland: false });
    return calls;
  }

  afterEach(() => rememberWorkspaceIds([]));

  it("sets the window's Workspace, the Landing Workspace and the layouts by ID while Nimble manages windows", async () => {
    const user = userEvent.setup();
    const calls = open({ supportsWorkspaces: true, managesWorkspaces: true });
    await loaded();
    await choose(user, within(settings()).getByLabelText("Landing Workspace"), "Mail");
    expect(within(settings()).getByText(/After a launch or switch, Nimble shows this Workspace/)).toBeInTheDocument();
    const layouts = within(await within(settings()).findByRole("region", { name: "Workspace layouts" }));
    expect(layouts.getAllByRole("combobox").map((choice) => choice.getAttribute("aria-label"))).toEqual(["Code layout", "Mail layout"]);
    await choose(user, layouts.getByRole("combobox", { name: "Code layout" }), "Tiles");
    await user.click(orderItem("Chat"));
    await choose(user, within(itemDetails()).getByLabelText("Workspace"), "Mail");
    expect(within(itemDetails()).getByText(/The window joins Mail/)).toBeInTheDocument();
    await waitFor(() => expect(lastSaved(calls)[0]).toMatchObject({
      landingDesk: "post",
      workspaceLayouts: { code: "tiles" },
      layouts: [{ platform, placements: [{ desk: "code" }, { desk: "post" }] }, macSetup],
    }), { timeout: 2000 });
  });

  it("keeps the controls and says runs leave Workspaces alone while management is off", async () => {
    const user = userEvent.setup();
    open({ supportsWorkspaces: true, managesWorkspaces: false });
    await loaded();
    expect(await within(settings()).findByRole("region", { name: "Workspace layouts" })).toBeInTheDocument();
    expect(within(settings()).getByText(/so runs leave the Workspace as it is/)).toBeInTheDocument();
    await user.click(orderItem("Editor"));
    expect(within(itemDetails()).getByText(/so the position below is used/)).toBeInTheDocument();
  });

  it("waits for the displays before it shows the layouts or says Workspaces are missing", async () => {
    open(null);
    await loaded();
    expect(within(settings()).queryByRole("region", { name: "Workspace layouts" })).not.toBeInTheDocument();
    expect(within(settings()).queryByText(/It can't on this computer/)).not.toBeInTheDocument();
  });

  it("leaves the layouts out where Nimble can't manage windows", async () => {
    open({ supportsWorkspaces: false, managesWorkspaces: false });
    await loaded();
    expect(within(settings()).getByText(/It can't on this computer/)).toBeInTheDocument();
    expect(within(settings()).queryByRole("region", { name: "Workspace layouts" })).not.toBeInTheDocument();
  });
});

it("launches a Bench once its new name is saved", async () => {
  const user = userEvent.setup();
  const calls = backend();
  renderPage();
  await user.click(await screen.findByRole("button", { name: "Client work. Rename" }));
  const field = within(inspector()).getByRole("textbox");
  await user.clear(field);
  await user.type(field, "Studio");
  await user.click(within(inspector()).getByRole("button", { name: "Launch" }));
  await waitFor(() => expect(requests(calls, "activate")).toHaveLength(1));
  expect(lastSaved(calls)[0].name).toBe("Studio");
});

it("drops a waiting Launch when the Bench changes again before it is saved", async () => {
  const user = userEvent.setup();
  let finish = () => {};
  const calls = backend({ saveWait: new Promise<void>((resolve) => { finish = resolve; }) });
  renderPage();
  await loaded();
  await user.click(orderItem("Figma"));
  const include = within(itemDetails()).getByRole("switch", { name: "Include Figma when this Bench runs" });
  await user.click(include);
  await user.click(within(inspector()).getByRole("button", { name: "Launch" }));
  await user.click(include);
  expect(await screen.findByText("Client work changed, so it didn't run. Choose Launch again when you're ready.")).toBeVisible();
  finish();
  await waitFor(() => expect(requests(calls, "save")).toHaveLength(2));
  await within(inspector()).findByText("Saved");
  expect(requests(calls, "activate")).toEqual([]);
});
