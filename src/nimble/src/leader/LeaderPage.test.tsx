import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { leaveClickedButtonsUnfocused } from "../test/webkitFocus";
import { replaceText } from "../test/replaceText";
import { resetSettings } from "../runtime/settingStore";
import { useState } from "react";
import { beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { HostContext, type Host } from "../app/platform";
import { ToastProvider } from "../app/toasts";
import { unavailableTargets } from "../runtime/types";
import type { WorkspaceSnapshot } from "../live-workspaces/api";
import type { Snippet } from "../snippets/api";
import { choose } from "../test/choose";
import { mockCommands } from "../test/mockCommands";
import type { Profile } from "../workspace/api";
import { WorkspacesContext, type Workspaces } from "../workspace/useWorkspaces";
import LeaderPage, { type LeaderFocus } from "./LeaderPage";
import type { Leader, LeaderConfig, LeaderStatus, MenuItem } from "./types";
import { LeadersContext, type Leaders } from "./useLeaders";

const slack: MenuItem = {
  type: "action",
  key: "a",
  action: { id: "slack", label: "Slack", targets: { ...unavailableTargets(), linux: { type: "url", url: "https://slack.com" } } },
};
const term: MenuItem = {
  type: "action",
  key: "t",
  action: { id: "term", label: "Terminal", targets: { ...unavailableTargets(), linux: { type: "app", app: { kind: "desktopId", id: "term.desktop" } } } },
};
const empty: MenuItem = { type: "submenu", key: "e", label: "Empty", items: [] };
const tools: MenuItem = { type: "submenu", key: "m", label: "Tools", items: [term, empty] };
const desk: MenuItem = { type: "workspace", key: "d", label: "Launch Desk", profileId: "desk", mode: "activate" };

const main: Leader = {
  id: "main",
  name: "Main",
  trigger: { key: "Control+Alt+Space", mode: "shortcut", holdMs: 300 },
  helpMode: "delayed",
  helpDelayMs: 2000,
  items: [slack, tools, desk],
};
const code: Leader = { ...main, id: "code", name: "Code", trigger: { key: "", mode: "shortcut", holdMs: 300 }, items: [] };

const status: LeaderStatus = { error: null, suggestions: [], nativeInput: true, portal: { state: "notUsed" } };
const deskProfile: Profile = { id: "desk", name: "Desk", items: [] };

interface Options {
  config?: LeaderConfig | null;
  focus?: LeaderFocus | null;
  profiles?: Profile[];
  host?: Host;
  leaderStatus?: LeaderStatus;
  outside?: LeaderConfig;
  recoveredFrom?: string | null;
  unsaved?: boolean;
  error?: string | null;
  live?: WorkspaceSnapshot;
  snippets?: Snippet[];
}

function show({ config = { leaders: [main, code] }, focus = null, profiles = [deskProfile], host = { platform: "linux", wayland: false }, leaderStatus = status, outside, recoveredFrom = null, unsaved = false, live, error = null, snippets = [] }: Options = {}) {
  const calls = mockCommands({
    leader_request: () => null,
    snippets_request: () => ({ snippets, recoveredFrom: null }),
    ...(live && { live_workspace_request: ({ request }) => request.kind === "status" ? live.status : live }),
    runtime_request: ({ request }) => {
      if (request.kind === "permissions") return { accessibility: "allowed", inputMonitoring: "allowed" };
      if (request.kind === "setSetting") return null;
      throw new Error(`Unexpected ${request.kind}`);
    },
  });
  const edits = vi.fn<(next: LeaderConfig) => void>();
  const reload = vi.fn();
  const workspaces: Workspaces = { snapshot: null, profiles, error: null, save: { state: "saved" }, change: () => {}, reload: async () => null, retry: () => {}, discard: async () => {}, hiddenRun: null, hideRun: () => {} };

  function Harness() {
    const [base, setBase] = useState(config);
    const [draft, setDraft] = useState(unsaved && config ? { ...config } : config);
    const leaders: Leaders = {
      config: draft,
      saved: base,
      status: leaderStatus,
      dirty: !!draft && draft !== base,
      saving: false,
      changedOutside: false,
      error,
      recoveredFrom,
      edit: (next) => {
        setDraft(next);
        edits(next);
      },
      save: async () => true,
      discard: () => setDraft(base),
      reload,
    };
    return (
      <HostContext.Provider value={host}>
        <WorkspacesContext.Provider value={workspaces}>
          <LeadersContext.Provider value={leaders}>
            <ToastProvider>
              <main><LeaderPage focus={focus} /></main>
              {outside && (
                <button type="button" onClick={() => {
                  setBase(outside);
                  setDraft(outside);
                }}>
                  Reload from disk
                </button>
              )}
            </ToastProvider>
          </LeadersContext.Provider>
        </WorkspacesContext.Provider>
      </HostContext.Provider>
    );
  }

  const view = render(<Harness />);
  const latest = () => edits.mock.lastCall?.[0].leaders ?? [];
  return { ...view, Harness, calls, edits, latest, reload };
}

it("says why the leaders could not be opened and tries again", async () => {
  const user = userEvent.setup();
  const { reload } = show({ config: null, error: "settings.toml: line 4, column 9: unknown variant `press`" });
  expect(screen.getByText(/unknown variant `press`/)).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Try again" }));
  expect(reload).toHaveBeenCalledOnce();
});

it("explains a refused shortcut on the leader that uses it", () => {
  const other: Leader = { ...code, trigger: { ...code.trigger, key: "Control+Alt+KeyK" } };
  show({ config: { leaders: [main, other] }, leaderStatus: { ...status, error: "Could not use Ctrl+Alt+Space.", refused: ["main"] } });
  expect(rowOf("Main")).toHaveTextContent("Could not use Ctrl+Alt+Space.");
  expect(rowOf("Code")).not.toHaveTextContent("Could not use Ctrl+Alt+Space.");
});

describe("Hyper shortcuts", () => {
  const host: Host = { platform: "macos", wayland: false };
  const hyperStatus: LeaderStatus = { ...status, hyper: { supported: true, enabled: true, active: true, error: null } };
  const hyper: Leader = { ...code, id: "hyper", name: "Hyper shortcuts", trigger: { key: "Hyper", mode: "hyper", holdMs: 300 } };

  it("creates a Hyper group from the sidebar and assigns a key without recording a chord", async () => {
    const user = userEvent.setup();
    const { latest } = show({ host, leaderStatus: hyperStatus });
    await user.click(screen.getByLabelText("Hyper Key, no shortcuts yet. Click to assign keys."));
    expectLeader("Hyper Key");
    await user.click(within(map()).getByLabelText("Hyper + Q, free"));
    await user.click(screen.getByRole("menuitem", { name: "Open website" }));
    await replaceText(user, within(inspector()).getByLabelText("Label"), "Search");
    expect(latest()).toHaveLength(3);
    expect(latest()[2]).toMatchObject({ name: "Hyper Key", trigger: { mode: "hyper" }, items: [{ key: "q", action: { label: "Search" } }] });
    expect(within(map()).getByLabelText("Hyper + Q, Website, Search")).toBeInTheDocument();
  });

  it("uses ordinary key labels for Hyper shortcuts on the map and in the tree", () => {
    show({ host, leaderStatus: hyperStatus, config: { leaders: [{ ...hyper, items: [slack] }] } });
    expect(within(map()).getByLabelText("Hyper + Q, free")).toHaveTextContent(/^Q$/);
    expect(within(map()).getByLabelText("Hyper + F12, free")).toHaveTextContent(/^F12$/);
    expect(within(map()).getByLabelText(/^Hyper \+ A,/)).toHaveTextContent(/^ASlack$/);
    expect(within(tree()).getByText("a", { selector: "kbd" })).toHaveTextContent(/^a$/);
  });

  it("shares the selected keyboard between leaders and Hyper, including explicit changes and reopening", async () => {
    const user = userEvent.setup();
    const config = { leaders: [main, hyper] };
    resetSettings({ keyboard: "macbook" });
    show({ host, leaderStatus: hyperStatus, config });
    expect(screen.getByLabelText("Keyboard: MacBook keyboard")).toBeInTheDocument();

    await user.click(rowOf("Hyper Key"));
    expect(screen.getByLabelText("Keyboard: MacBook keyboard")).toBeInTheDocument();
    expect(within(map()).queryByLabelText(/^Hyper \+ Num 5,/)).not.toBeInTheDocument();

    await user.click(screen.getByLabelText("Keyboard: MacBook keyboard"));
    await user.click(screen.getByRole("menuitemradio", { name: /^Magic Keyboard.*Function row/ }));
    expect(screen.getByLabelText("Keyboard: Magic Keyboard")).toBeInTheDocument();
    await user.click(rowOf("Main"));
    expect(screen.getByLabelText("Keyboard: Magic Keyboard")).toBeInTheDocument();
    await user.click(rowOf("Hyper Key"));
    expect(screen.getByLabelText("Keyboard: Magic Keyboard")).toBeInTheDocument();

    cleanup();
    show({ host, leaderStatus: hyperStatus, config, focus: { leaderId: "hyper" } });
    expect(screen.getByLabelText("Keyboard: Magic Keyboard")).toBeInTheDocument();
  });

  it("opens existing Hyper assignments from the physical Hyper key and keeps ordinary menu keys inside a submenu", async () => {
    const user = userEvent.setup();
    const { edits } = show({ host, leaderStatus: hyperStatus, config: { leaders: [main, { ...hyper, items: [tools] }] } });
    await user.click(within(map()).getByLabelText(/Caps Lock.*Hyper/));
    await user.dblClick(within(map()).getByLabelText("Hyper + M, Menu, Tools"));
    expect(within(map()).getByLabelText("T, App, Terminal")).toBeInTheDocument();
    expect(edits).not.toHaveBeenCalled();
  });

  it("keeps assignments in the sidebar and preserves them when closing Hyper settings", async () => {
    const user = userEvent.setup();
    const { edits } = show({ host, leaderStatus: hyperStatus, config: { leaders: [main, hyper] } });
    expect(screen.queryByRole("button", { name: /^Hyper key,/ })).not.toBeInTheDocument();
    expect(rowOf("Hyper Key")).toHaveTextContent("CapsHyper KeyNo shortcuts yet");
    await user.click(screen.getByRole("button", { name: "Configure Hyper key" }));
    expect(screen.queryByRole("button", { name: "Assign shortcuts" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Done" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expectLeader("Main");
    await user.click(rowOf("Hyper Key"));
    expectLeader("Hyper Key");
    expect(within(inspector()).queryByRole("heading", { name: "Hyper shortcuts" })).not.toBeInTheDocument();
    expect(edits).not.toHaveBeenCalled();
  });

  it("keeps assignments when Hyper is off or unsupported", () => {
    show({ config: { leaders: [hyper] } });
    expect(rowOf("Hyper Key")).toHaveTextContent("Hyper is not active on this computer. Your shortcuts are kept.");
    expectLeader("Hyper Key");
    expect(screen.queryByRole("button", { name: "Configure Hyper key" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Edit Hyper Key" })).not.toBeInTheDocument();
    cleanup();

    show({ host, leaderStatus: hyperStatus, config: { leaders: [hyper] } });
    expect(rowOf("Hyper Key")).not.toHaveTextContent("Hyper is not active");
  });

  it("shows the leader error on the Hyper shortcuts row when Hyper is the only group", () => {
    const error = "Hyper + Q is already used by another app.";
    show({ host, leaderStatus: { ...hyperStatus, error }, config: { leaders: [{ ...hyper, items: [slack] }] } });
    expect(within(rowOf("Hyper Key")).getByRole("alert")).toHaveTextContent(error);
    cleanup();

    show({ host, leaderStatus: hyperStatus, config: { leaders: [hyper] } });
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });
});

const map = () => screen.getByRole("group", { name: "Keys in this menu" });
const tree = () => screen.getByRole("region", { name: "Menu tree" });
const inspector = () => screen.getByRole("complementary", { name: "Inspector" });
const crumbs = () => screen.getByRole("navigation", { name: "Menu path" });
const here = () => within(crumbs()).getByRole("button", { current: "location" });
const dialog = () => screen.getByRole("dialog");
const rowOf = (name: string) => within(screen.getByRole("list", { name: "Leaders" })).getByRole("button", { name: new RegExp(`^(?!Edit |.*Workspace shortcuts).*${name}`) });
const expectLeader = (name: string) => {
  expect(rowOf(name)).toHaveAttribute("aria-current", "true");
  expect(within(inspector()).getByText("Pick a key")).toBeInTheDocument();
  expect(within(inspector()).queryByRole("button", { name: "Edit leader" })).not.toBeInTheDocument();
};

beforeEach(() => {
  resetSettings();
  resetSettings();
});

describe("LeaderPage", () => {
  it("waits for the leaders to load", () => {
    show({ config: null });
    expect(screen.getByText("Loading Leader Cuts…")).toBeInTheDocument();
  });

  it("says when leaders.toml is broken and its last good copy is shown", () => {
    show({ recoveredFrom: "leaders.toml has a mistake on line 9, column 10: invalid string." });
    expect(screen.getByText(/Opened the last good copy of your configuration/)).toHaveTextContent("leaders.toml has a mistake on line 9");
  });

  it("shows file names as code and has no Open in editor button", () => {
    show({ recoveredFrom: "leaders.toml has a mistake on line 9, column 10: invalid string.", unsaved: true });
    expect(screen.getByText("leaders.toml", { selector: "code" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Open in editor" })).not.toBeInTheDocument();
  });

  it("starts with no leaders, adds one and fills it from an idea", async () => {
    const user = userEvent.setup();
    const { latest } = show({ config: { leaders: [] }, profiles: [] });
    expect(screen.getByText("No leaders yet")).toBeInTheDocument();
    expect(screen.getByText(/such as Ctrl\+Alt\+Space, that opens a menu/)).toBeInTheDocument();

    await user.click(screen.getByText("Add leader", { selector: "button" }));
    expect(within(dialog()).getByLabelText("Leader name")).toHaveValue("Leader 1");
    expect(within(dialog()).getByLabelText("Leader name")).toHaveFocus();
    await user.click(within(dialog()).getByRole("button", { name: "Add leader" }));
    expect(await screen.findByText("Added Leader 1")).toBeInTheDocument();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expectLeader("Leader 1");
    expect(screen.getByRole("heading", { name: "What should Leader 1 do?" })).toBeInTheDocument();

    const workspaces = screen.getByRole("button", { name: /^Benches/ });
    expect(workspaces).toBeDisabled();
    expect(workspaces).toHaveTextContent("Make a Bench first, then give each one a key here.");

    await user.click(screen.getByRole("button", { name: /^Links/ }));
    expect(await screen.findByText("Links filled with 3 keys. Change any of them.")).toBeInTheDocument();
    expect(latest()[0]).toMatchObject({ name: "Links", items: [{ key: "g" }, { key: "c" }, { key: "m" }] });
    expect(within(inspector()).getByRole("button", { name: "Key g. Click, then press a new key." })).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: /What should/ })).not.toBeInTheDocument();
  });

  it("offers Right ⌘ as the example leader on macOS", () => {
    show({ config: { leaders: [] }, host: { platform: "macos", wayland: false } });
    expect(screen.getByText(/such as Right ⌘, that opens a menu/)).toBeInTheDocument();
  });

  it("lists the leaders, selects one and fills a named leader without renaming it", async () => {
    const user = userEvent.setup();
    const { latest } = show();
    const mainRow = rowOf("Main");
    expect(mainRow).toHaveAttribute("aria-current", "true");
    expect(mainRow).toHaveTextContent("Shortcut · 5 items");
    const codeRow = rowOf("Code");
    expect(codeRow).toHaveTextContent("No key yet · empty");
    expect(codeRow).toHaveTextContent("—");

    await user.click(codeRow);
    expect(codeRow).toHaveAttribute("aria-current", "true");
    expectLeader("Code");
    expect(screen.getByText("Code menu")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /^Projects/ }));
    expect(await screen.findByText("Code filled with 1 key. Change any of them.")).toBeInTheDocument();
    expect(latest()[1]).toMatchObject({ name: "Code", items: [{ type: "submenu", key: "p", label: "My project" }] });
    expect(within(inspector()).getByRole("button", { name: /^Key p/ })).toBeInTheDocument();

    await user.click(rowOf("Main"));
    expectLeader("Main");
  });

  it("fills a benches idea from the saved benches", async () => {
    const user = userEvent.setup();
    const { latest } = show({ config: { leaders: [{ ...main, name: "Leader 2", items: [] }] } });
    await user.click(screen.getByRole("button", { name: /^Benches/ }));
    expect(await screen.findByText("Benches filled with 1 key. Change any of them.")).toBeInTheDocument();
    expect(latest()[0]).toMatchObject({ name: "Benches", items: [{ type: "workspace", key: "d", profileId: "desk" }] });
  });

  it("flags two leaders on one key", () => {
    show({ config: { leaders: [main, { ...code, trigger: main.trigger }] } });
    expect(screen.getAllByLabelText("Another leader uses the same key")).toHaveLength(2);
  });

  it("adds an item on a free key of the keyboard map", async () => {
    const user = userEvent.setup();
    const { latest } = show();
    await user.click(within(map()).getByLabelText("Q, free"));
    const add = screen.getByRole("menu", { name: "Add on q" });
    await user.click(within(add).getByRole("menuitem", { name: "Open website" }));
    expect(screen.queryByRole("menu", { name: "Add on q" })).not.toBeInTheDocument();
    expect(latest()[0].items).toHaveLength(4);
    expect(latest()[0].items[3]).toMatchObject({ type: "action", key: "q", action: { label: "Open website", targets: { linux: { type: "url", url: "" } } } });
    expect(within(map()).getByLabelText("Q, Website, Open website")).toHaveAttribute("aria-pressed", "true");
    expect(within(inspector()).getByLabelText("Label")).toHaveValue("Open website");
    expect(within(map()).getByLabelText("Q, Website, Open website")).toHaveFocus();
  });

  it("adds to the menu on the map when another menu is selected", async () => {
    const user = userEvent.setup();
    const { latest } = show();
    await user.click(within(map()).getByLabelText("M, Menu, Tools"));
    await user.click(within(map()).getByLabelText("Q, free"));
    await user.click(screen.getByRole("menuitem", { name: "Open website" }));
    expect(latest()[0].items[1]).toEqual(tools);
    expect(latest()[0].items[3]).toMatchObject({ type: "action", key: "q", action: { label: "Open website" } });
    expect(within(map()).getByLabelText("Q, Website, Open website")).toHaveAttribute("aria-pressed", "true");
  });

  it("selects a typed key, opens a menu and goes back up with ⌫ and the breadcrumbs", async () => {
    const user = userEvent.setup();
    show();
    await user.click(within(map()).getByLabelText("A, Website, Slack"));
    expect(within(inspector()).getByLabelText("Label")).toHaveValue("Slack");
    expect(within(tree()).getByRole("button", { name: "Slack" })).toHaveAttribute("aria-current", "true");

    await user.dblClick(within(map()).getByLabelText("M, Menu, Tools"));
    expect(here()).toHaveTextContent("Tools");
    expect(within(map()).getByLabelText("T, App, Terminal")).toBeInTheDocument();
    expect(within(inspector()).getByLabelText("Label")).toHaveValue("Tools");
    expect(within(tree()).getByRole("button", { name: "Add to Tools" })).toBeInTheDocument();

    const label = within(inspector()).getByLabelText("Label");
    label.focus();
    await user.keyboard("{Home}{Backspace}");
    label.blur();
    expect(here()).toHaveTextContent("Tools");

    await user.keyboard("{Backspace}");
    expect(here()).toHaveTextContent("Main");
    expectLeader("Main");
    await user.keyboard("{Backspace}");
    expect(here()).toHaveTextContent("Main");

    await user.click(within(tree()).getByRole("button", { name: "Terminal" }));
    expect(here()).toHaveTextContent("Tools");
    expect(within(inspector()).getByLabelText("Label")).toHaveValue("Terminal");
    expect(within(tree()).getByRole("button", { name: "Add to Tools" })).toBeInTheDocument();
    await user.click(within(crumbs()).getByRole("button", { name: "Main" }));
    expect(here()).toHaveTextContent("Main");
    expectLeader("Main");
  });

  it("opens a menu from the item inspector", async () => {
    const user = userEvent.setup();
    show();
    await user.click(within(tree()).getByRole("button", { name: "Tools" }));
    await user.click(within(inspector()).getByRole("button", { name: "Open menu" }));
    expect(here()).toHaveTextContent("Tools");
    expect(within(inspector()).getByLabelText("Label")).toHaveValue("Tools");
  });

  it("opens on a focused item, says when a menu is empty and goes up with ⌫", async () => {
    const user = userEvent.setup();
    show({ focus: { leaderId: "main", keys: ["m", "e", "x"] } });
    expect(here()).toHaveTextContent("Empty");
    expect(within(inspector()).getByText("Pick a key")).toBeInTheDocument();
    expect(within(inspector()).getByText("This menu is empty.")).toBeInTheDocument();
    await user.keyboard("{Backspace}");
    expect(here()).toHaveTextContent("Tools");
    expect(within(inspector()).getByLabelText("Label")).toHaveValue("Empty");
  });

  it("opens on a leader's item from a focus", async () => {
    const user = userEvent.setup();
    show({ focus: { leaderId: "main", keys: ["m", "t"] } });
    expect(here()).toHaveTextContent("Tools");
    expect(within(inspector()).getByLabelText("Label")).toHaveValue("Terminal");
    await user.keyboard("{Backspace}");
    expect(here()).toHaveTextContent("Main");
    expect(within(inspector()).getByLabelText("Label")).toHaveValue("Tools");
  });

  it("selects, collapses and reorders the tree", async () => {
    const user = userEvent.setup();
    const { latest } = show();
    await user.click(within(tree()).getByRole("button", { name: "Slack" }));
    expect(within(inspector()).getByLabelText("Label")).toHaveValue("Slack");

    await user.click(within(tree()).getByRole("button", { name: "Collapse Tools" }));
    expect(within(tree()).queryByRole("button", { name: "Terminal" })).not.toBeInTheDocument();
    await user.click(within(tree()).getByRole("button", { name: "Expand Tools" }));
    expect(within(tree()).getByRole("button", { name: "Terminal" })).toBeInTheDocument();

    await user.click(within(tree()).getByRole("button", { name: "Collapse Tools" }));
    await user.dblClick(within(map()).getByLabelText("M, Menu, Tools"));
    expect(within(tree()).getByRole("button", { name: "Terminal" })).toBeInTheDocument();
    await user.click(within(crumbs()).getByRole("button", { name: "Main" }));

    const grip = within(tree()).getByRole("button", { name: "Move Slack. Use the arrow keys." });
    grip.focus();
    await user.keyboard("{ArrowUp}");
    expect(latest()).toEqual([]);
    await user.click(within(tree()).getByRole("button", { name: "Slack" }));
    grip.focus();
    await user.keyboard("{ArrowDown}");
    expect(latest()[0].items.map((item) => item.key)).toEqual(["m", "a", "d"]);
    expect(within(inspector()).getByLabelText("Label")).toHaveValue("Slack");

    within(tree()).getByRole("button", { name: "Move Launch Desk. Use the arrow keys." }).focus();
    await user.keyboard("{ArrowUp}");
    expect(latest()[0].items.map((item) => item.key)).toEqual(["m", "d", "a"]);
    expect(within(inspector()).getByLabelText("Label")).toHaveValue("Slack");

    await user.click(within(tree()).getByRole("button", { name: "Leader key" }));
    expectLeader("Main");
    expect(within(dialog()).getByRole("button", { name: /Main leader key/ })).toHaveFocus();
    await user.click(within(dialog()).getByRole("button", { name: "Cancel" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("adds items from the Add menu at the top and inside a menu", async () => {
    const user = userEvent.setup();
    const { latest } = show();
    const add = () => within(tree()).getByRole("button", { name: /^Add( to .*)?$/ });
    await user.click(add());
    expect(add()).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByRole("menuitem", { name: /^Action/ })).toHaveFocus();
    await user.keyboard("{ArrowDown}");
    expect(screen.getByRole("menuitem", { name: /^Bench/ })).toHaveFocus();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("menuitem", { name: /^Action/ })).not.toBeInTheDocument();
    expect(add()).toHaveFocus();
    await user.keyboard("{Enter}");
    expect(add()).toHaveAttribute("aria-expanded", "true");
    await user.keyboard("{Escape}");
    expect(add()).toHaveAttribute("aria-expanded", "false");
    expect(add()).toHaveFocus();
    await user.keyboard("{Enter}");
    await user.tab();
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();

    await user.click(add());
    fireEvent.mouseDown(screen.getByRole("menuitem", { name: /^Menu/ }));
    expect(screen.getByRole("menuitem", { name: /^Menu/ })).toBeInTheDocument();
    await user.click(document.body);
    expect(screen.queryByRole("menuitem", { name: /^Menu/ })).not.toBeInTheDocument();

    await user.click(add());
    await user.click(screen.getByRole("menuitem", { name: /^Menu/ }));
    expect(latest()[0].items[3]).toEqual({ type: "submenu", key: "b", autoLabel: true, label: "New menu", items: [] });
    expect(within(inspector()).getByLabelText("Label")).toHaveValue("New menu");

    await user.click(within(tree()).getByRole("button", { name: "Add to New menu" }));
    await user.click(screen.getByRole("menuitem", { name: /^Bench/ }));
    expect(latest()[0].items[3]).toMatchObject({ key: "b", items: [{ type: "workspace", key: "a", profileId: "", mode: "activate" }] });
    expect(here()).toHaveTextContent("New menu");
    expect(within(inspector()).getByRole("combobox", { name: "Bench" })).toHaveTextContent("Choose a Bench…");
  });

  it("closes the Add menu with Esc after a mouse click on macOS", async () => {
    onTestFinished(leaveClickedButtonsUnfocused());
    const user = userEvent.setup();
    show();
    await user.click(within(tree()).getByRole("button", { name: "Add" }));
    expect(screen.getByRole("menuitem", { name: /^Action/ })).toHaveFocus();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    expect(within(tree()).getByRole("button", { name: "Add" })).toHaveFocus();
  });

  it("says when a menu has no free key", async () => {
    const user = userEvent.setup();
    const keys = [..."abcdefghijklmnopqrstuvwxyz0123456789"];
    const full: Leader = { ...main, items: keys.map((key) => ({ ...desk, key })) };
    const { edits } = show({ config: { leaders: [full] } });
    await user.click(within(tree()).getByRole("button", { name: "Add" }));
    await user.click(screen.getByRole("menuitem", { name: /^Action/ }));
    expect(await screen.findByText("This menu has no free key. Change a key or add a menu.")).toBeInTheDocument();
    expect(edits).not.toHaveBeenCalled();
  });

  it("changes an item's key and deletes items", async () => {
    const user = userEvent.setup();
    const { latest } = show();
    await user.click(within(tree()).getByRole("button", { name: "Slack" }));
    await user.click(within(inspector()).getByRole("button", { name: /^Key a/ }));
    await user.keyboard("z");
    expect(latest()[0].items[0]).toMatchObject({ key: "z", action: { label: "Slack" } });
    expect(within(inspector()).getByRole("button", { name: /^Key z/ })).toBeInTheDocument();

    await replaceText(user, within(inspector()).getByLabelText("Label"), "Chat");
    expect(latest()[0].items[0]).toMatchObject({ key: "z", action: { label: "Chat" } });

    await user.click(within(inspector()).getByRole("button", { name: "Delete…" }));
    await user.click(within(inspector()).getByRole("button", { name: "Delete" }));
    expect(await screen.findByText("Deleted Chat")).toBeInTheDocument();
    expect(within(map()).getByLabelText("Z, free")).toHaveFocus();
    expect(latest()[0].items.map((item) => item.key)).toEqual(["m", "d"]);
    expectLeader("Main");

    await user.click(within(tree()).getByRole("button", { name: "Terminal" }));
    await user.click(within(inspector()).getByRole("button", { name: "Delete…" }));
    await user.click(within(inspector()).getByRole("button", { name: "Delete" }));
    expect(latest()[0].items[0]).toMatchObject({ key: "m", items: [{ key: "e" }] });
    expect(within(map()).getByLabelText("T, free")).toHaveFocus();
    expect(within(inspector()).getByLabelText("Label")).toHaveValue("Tools");
  });

  it("refuses a key another item uses and keeps the item selected", async () => {
    const user = userEvent.setup();
    const { edits, latest } = show();
    await user.click(within(tree()).getByRole("button", { name: "Launch Desk" }));
    await user.click(within(inspector()).getByRole("button", { name: /^Key d/ }));
    await user.keyboard("a");
    expect(within(inspector()).getByRole("alert")).toHaveTextContent("Another item in this menu already uses “a”. Press a different key.");
    expect(within(inspector()).getByLabelText("Label")).toHaveValue("Launch Desk");
    expect(edits).not.toHaveBeenCalled();
    await user.keyboard("x");
    expect(within(inspector()).queryByRole("alert")).not.toBeInTheDocument();
    expect(latest()[0].items.map(({ key }) => key)).toEqual(["a", "m", "x"]);
  });

  it("goes back to the menu above when the open menu is deleted", async () => {
    const user = userEvent.setup();
    const { latest } = show();
    await user.dblClick(within(map()).getByLabelText("M, Menu, Tools"));
    await user.click(within(inspector()).getByRole("button", { name: "Delete…" }));
    await user.click(within(inspector()).getByRole("button", { name: "Delete with 2 items" }));
    expect(latest()[0].items).toEqual([slack, desk]);
    expect(here()).toHaveTextContent("Main");
    expect(within(map()).getByLabelText("A, Website, Slack")).toBeInTheDocument();
  });

  it("goes back to the menu above when the open menu is gone after a reload", async () => {
    const user = userEvent.setup();
    show({ outside: { leaders: [{ ...main, items: [slack] }] } });
    await user.dblClick(within(map()).getByLabelText("M, Menu, Tools"));
    await user.click(screen.getByRole("button", { name: "Reload from disk" }));
    expect(here()).toHaveTextContent("Main");
    expect(within(map()).getByLabelText("A, Website, Slack")).toBeInTheDocument();
  });

  it("stays in the open menu when its own key changes", async () => {
    const user = userEvent.setup();
    const { latest } = show();
    await user.dblClick(within(map()).getByLabelText("M, Menu, Tools"));
    await user.click(within(inspector()).getByRole("button", { name: /^Key m\./ }));
    await user.keyboard("z");
    expect(latest()[0].items[1]).toMatchObject({ key: "z", label: "Tools" });
    expect(here()).toHaveTextContent("Tools");
    expect(within(map()).getByLabelText("T, App, Terminal")).toBeInTheDocument();
  });

  it("saves optional leader descriptions through Add and Edit, shows them below the name, and handles cancel and reload", async () => {
    const user = userEvent.setup();
    const added: MenuItem = { ...term, key: "z" };
    const { latest } = show({
      config: { leaders: [main, { ...code, trigger: main.trigger }] },
      outside: { leaders: [{ ...main, items: [...main.items, added] }, { ...code, trigger: main.trigger }] },
    });

    await user.click(screen.getByText("Add leader", { selector: "button" }));
    await replaceText(user, within(dialog()).getByLabelText("Leader name"), "Work");
    await replaceText(user, within(dialog()).getByLabelText("Description"), "  Daily tools and docs  ");
    await user.click(within(dialog()).getByRole("button", { name: "Add leader" }));
    expect(await screen.findByText("Added Work")).toBeInTheDocument();
    expect(latest()[2]).toMatchObject({ name: "Work", description: "Daily tools and docs" });
    const workRow = rowOf("Work");
    expect(workRow).toHaveTextContent("Daily tools and docs");
    expect(workRow).toHaveTextContent("No key yet · empty");
    expect(workRow).toHaveTextContent("—");

    await user.click(within(screen.getByRole("list", { name: "Leaders" })).getByRole("button", { name: "Edit Main" }));
    await replaceText(user, within(dialog()).getByLabelText("Description"), "Primary apps");
    await user.click(screen.getByText("Reload from disk", { selector: "button" }));
    await user.click(within(dialog()).getByRole("button", { name: "Done" }));
    expect(latest()[0]).toMatchObject({ name: "Main", description: "Primary apps" });
    expect(latest()[0].items.map((item) => item.key)).toEqual(["a", "m", "d", "z"]);
    const mainRow = rowOf("Main");
    expect(mainRow).toHaveTextContent("Primary apps");
    expect(mainRow).toHaveTextContent("Shortcut · 6 items");
    expect(within(mainRow).getByLabelText("Another leader uses the same key")).toBeInTheDocument();

    await user.click(within(screen.getByRole("list", { name: "Leaders" })).getByRole("button", { name: "Edit Main" }));
    await replaceText(user, within(dialog()).getByLabelText("Description"), "Unsaved note");
    await user.click(within(dialog()).getByRole("button", { name: "Cancel" }));
    expect(rowOf("Main")).toHaveTextContent("Primary apps");
    expect(rowOf("Main")).not.toHaveTextContent("Unsaved note");

    await user.click(within(screen.getByRole("list", { name: "Leaders" })).getByRole("button", { name: "Edit Main" }));
    await replaceText(user, within(dialog()).getByLabelText("Description"), "   ");
    await user.click(within(dialog()).getByRole("button", { name: "Done" }));
    expect(latest()[0].description).toBeUndefined();
    expect(rowOf("Main")).not.toHaveTextContent("Primary apps");
  });

  it("does not mark a described leader dirty when Done is clicked with no changes", async () => {
    const user = userEvent.setup();
    const described: Leader = {
      id: "main",
      name: "Main",
      description: "Daily apps",
      trigger: { key: "Control+Alt+Space", mode: "shortcut", holdMs: 300 },
      helpMode: "delayed",
      helpDelayMs: 2000,
      items: [slack],
    };
    const { edits } = show({ config: { leaders: [described] } });
    await user.click(within(screen.getByRole("list", { name: "Leaders" })).getByRole("button", { name: "Edit Main" }));
    expect(within(dialog()).getByRole("button", { name: "Try it" })).toBeEnabled();
    await user.click(within(dialog()).getByRole("button", { name: "Done" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(edits).not.toHaveBeenCalled();

    await user.click(within(screen.getByRole("list", { name: "Leaders" })).getByRole("button", { name: "Edit Main" }));
    await replaceText(user, within(dialog()).getByLabelText("Description"), "Changed");
    expect(within(dialog()).getByRole("button", { name: "Try it" })).toBeDisabled();
    await replaceText(user, within(dialog()).getByLabelText("Description"), "Daily apps");
    expect(within(dialog()).getByRole("button", { name: "Try it" })).toBeEnabled();
    await user.click(within(dialog()).getByRole("button", { name: "Done" }));
    expect(edits).not.toHaveBeenCalled();
  });

  it("renames a leader in its dialogue, lets you try it only while saved, and removes it", async () => {
    const user = userEvent.setup();
    const { calls, latest } = show();
    expectLeader("Main");
    await user.click(within(screen.getByRole("list", { name: "Leaders" })).getByRole("button", { name: "Edit Main" }));
    expect(within(dialog()).getByRole("button", { name: "Try it" })).toBeEnabled();
    await user.click(within(dialog()).getByRole("button", { name: "Try it" }));
    await waitFor(() => expect(calls).toContainEqual({ cmd: "leader_request", payload: { request: { kind: "open", leaderId: "main" } } }));

    await replaceText(user, within(dialog()).getByLabelText("Leader name"), "Apps");
    expect(latest()).toEqual([]);
    expect(within(dialog()).getByRole("button", { name: "Try it" })).toBeDisabled();
    await user.click(within(dialog()).getByRole("button", { name: "Done" }));
    expect(latest()[0].name).toBe("Apps");
    expect(rowOf("Apps")).toBeInTheDocument();

    await user.click(within(screen.getByRole("list", { name: "Leaders" })).getByRole("button", { name: "Edit Apps" }));
    expect(within(dialog()).getByRole("button", { name: "Try it" })).toBeDisabled();
    await user.click(within(dialog()).getByRole("button", { name: "Remove leader…" }));
    await user.click(within(dialog()).getByRole("button", { name: "Remove" }));
    expect(await screen.findByText("Removed Apps")).toBeInTheDocument();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Leader Cuts" })).toHaveFocus();
    expect(latest().map((leader) => leader.id)).toEqual(["code"]);
    expectLeader("Code");
  });

  it("edits another leader from its row without switching, and needs a name to confirm", async () => {
    const user = userEvent.setup();
    const { latest } = show();
    await user.click(within(screen.getByRole("list", { name: "Leaders" })).getByRole("button", { name: "Edit Code" }));
    expect(within(dialog()).getByLabelText("Leader name")).toHaveValue("Code");
    await replaceText(user, within(dialog()).getByLabelText("Leader name"), " ");
    expect(within(dialog()).getByText("Name this leader.")).toBeInTheDocument();
    expect(within(dialog()).getByRole("button", { name: "Done" })).toBeDisabled();
    await replaceText(user, within(dialog()).getByLabelText("Leader name"), "Editor");
    await user.click(within(dialog()).getByRole("button", { name: "Done" }));
    expect(latest().map((leader) => leader.name)).toEqual(["Main", "Editor"]);
    expectLeader("Main");
  });

  it("cancels the dialogue without changing anything and gives focus back", async () => {
    const user = userEvent.setup();
    const { edits } = show();
    const editCode = within(screen.getByRole("list", { name: "Leaders" })).getByRole("button", { name: "Edit Code" });
    editCode.focus();
    await user.click(editCode);
    await replaceText(user, within(dialog()).getByLabelText("Leader name"), "Changed");
    await user.click(within(dialog()).getByRole("button", { name: "Cancel" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(editCode).toHaveFocus();

    await user.click(editCode);
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    await user.click(screen.getByText("Add leader", { selector: "button" }));
    expect(within(dialog()).queryByRole("button", { name: "Remove leader…" })).not.toBeInTheDocument();
    await user.click(within(dialog()).getByRole("button", { name: "Close" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(edits).not.toHaveBeenCalled();
    expect(screen.getAllByRole("button", { name: /^Edit (Main|Code)$/ })).toHaveLength(2);
  });

  it("records Hold Tab in the dialogue, keeps focus on the key and ends recording on cancel", async () => {
    const user = userEvent.setup();
    const { calls, latest } = show();
    await user.click(within(screen.getByRole("list", { name: "Leaders" })).getByRole("button", { name: "Edit Main" }));
    await user.click(within(dialog()).getByRole("radio", { name: "Hold" }));
    const key = within(dialog()).getByRole("button", { name: /Main leader key/ });

    fireEvent.keyDown(key, { code: "Tab", key: "Tab" });
    fireEvent.keyUp(key, { code: "Tab", key: "Tab" });
    expect(within(dialog()).getByRole("button", { name: /Main leader key: Hold Ctrl\+Alt\+Space/ })).toBeInTheDocument();

    await user.click(key);
    const listening = await within(dialog()).findByRole("button", { name: /^Listening/ });
    expect(listening).toHaveFocus();
    fireEvent.keyDown(listening, { code: "Tab", key: "Tab" });
    expect(within(dialog()).getByRole("button", { name: "Main leader key: Hold Tab. Click, then press a key." })).toHaveFocus();
    expect(within(dialog()).getByRole("button", { name: "Tab" })).toHaveAttribute("aria-pressed", "true");
    await waitFor(() => expect(calls).toContainEqual({ cmd: "leader_request", payload: { request: { kind: "recordTrigger", enabled: false } } }));
    await user.click(within(dialog()).getByRole("button", { name: "Done" }));
    expect(latest()[0].trigger).toEqual({ key: "Tab", mode: "hold", holdMs: 300 });
    expect(rowOf("Main")).toHaveTextContent("Hold 0.3 s");

    await user.click(within(screen.getByRole("list", { name: "Leaders" })).getByRole("button", { name: "Edit Main" }));
    await user.click(within(dialog()).getByRole("button", { name: /Main leader key/ }));
    fireEvent.keyDown(await within(dialog()).findByRole("button", { name: /^Listening/ }), { code: "Escape", key: "Escape" });
    expect(dialog()).toBeInTheDocument();
    const before = calls.filter(({ payload }) => JSON.stringify(payload).includes('"enabled":false')).length;
    await user.click(within(dialog()).getByRole("button", { name: /Main leader key/ }));
    await within(dialog()).findByRole("button", { name: /^Listening/ });
    await user.click(within(dialog()).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(calls.filter(({ payload }) => JSON.stringify(payload).includes('"enabled":false')).length).toBeGreaterThan(before));
    expect(latest()[0].trigger.key).toBe("Tab");
  });

  it("keeps a reload from disk when the dialogue confirms over it", async () => {
    const user = userEvent.setup();
    const added: MenuItem = { ...term, key: "z" };
    const { latest } = show({ outside: { leaders: [{ ...main, items: [...main.items, added] }, code] } });
    await user.click(within(screen.getByRole("list", { name: "Leaders" })).getByRole("button", { name: "Edit Main" }));
    await replaceText(user, within(dialog()).getByLabelText("Leader name"), "Apps");
    await user.click(screen.getByText("Reload from disk", { selector: "button" }));
    await user.click(within(dialog()).getByRole("button", { name: "Done" }));
    expect(latest()[0]).toMatchObject({ name: "Apps", trigger: main.trigger });
    expect(latest()[0].items.map((item) => item.key)).toEqual(["a", "m", "d", "z"]);
  });

  it("says so when the leader being edited was removed outside Nimble", async () => {
    const user = userEvent.setup();
    const { edits } = show({ outside: { leaders: [code] } });
    await user.click(within(screen.getByRole("list", { name: "Leaders" })).getByRole("button", { name: "Edit Main" }));
    await replaceText(user, within(dialog()).getByLabelText("Leader name"), "Apps");
    await user.click(screen.getByText("Reload from disk", { selector: "button" }));
    await user.click(within(dialog()).getByRole("button", { name: "Done" }));
    expect(await screen.findByText("Main was removed outside Nimble, so your changes to it weren't kept.")).toBeInTheDocument();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(edits).not.toHaveBeenCalled();
  });

  it("draws no empty divider in the dialogue", async () => {
    const user = userEvent.setup();
    show();
    for (const open of ["Edit Main", "Add leader"]) {
      await user.click(screen.getAllByRole("button", { name: open })[0]);
      expect(within(dialog()).queryByRole("separator")).not.toBeInTheDocument();
      expect(within(dialog()).getByText("Key hints in this menu")).toBeInTheDocument();
      await user.click(within(dialog()).getByRole("button", { name: "Cancel" }));
    }
  });

  it("keeps ⌫ in the dialogue from walking the map", async () => {
    const user = userEvent.setup();
    show({ focus: { leaderId: "main", keys: ["m", "t"] } });
    expect(here()).toHaveTextContent("Tools");
    await user.click(within(screen.getByRole("list", { name: "Leaders" })).getByRole("button", { name: "Edit Main" }));
    await user.keyboard("{Backspace}");
    expect(here()).toHaveTextContent("Tools");
  });

  it("doesn't add a shortcut leader on a plain key", async () => {
    const user = userEvent.setup();
    show();
    await user.click(screen.getByRole("button", { name: "Add leader" }));
    await user.click(within(dialog()).getByRole("radio", { name: "Shortcut" }));
    await user.click(within(dialog()).getByRole("button", { name: "Change shortcut" }));
    fireEvent.keyDown(await within(dialog()).findByRole("button", { name: /^Listening/ }), { key: "k", code: "KeyK" });
    expect(within(dialog()).getByRole("alert")).toHaveTextContent("As a shortcut, K would stop working in every app.");
    fireEvent.keyUp(window, { key: "k", code: "KeyK" });
    fireEvent.keyDown(within(dialog()).getByRole("button", { name: /^Listening/ }), { key: "k", code: "KeyK", ctrlKey: true });
    expect(within(dialog()).queryByRole("alert")).not.toBeInTheDocument();
    expect(within(dialog()).getByRole("button", { name: "Add leader" })).toBeEnabled();
  });

  it("chooses Tab directly for a new Tap leader", async () => {
    const user = userEvent.setup();
    const { latest } = show();
    await user.click(screen.getByText("Add leader", { selector: "button" }));
    expect(within(dialog()).queryByRole("group", { name: "Or choose a key" })).not.toBeInTheDocument();
    await user.click(within(dialog()).getByRole("radio", { name: "Tap" }));
    await user.click(within(within(dialog()).getByRole("group", { name: "Or choose a key" })).getByRole("button", { name: "Tab" }));
    await user.click(within(dialog()).getByRole("button", { name: "Add leader" }));
    expect(await screen.findByText("Added Leader 3")).toBeInTheDocument();
    expect(latest()[2]).toMatchObject({ name: "Leader 3", trigger: { key: "Tab", mode: "tap" } });
  });
});

it.each([
  { key: "capsLock", quickPress: "escape" },
  { key: "rightControl", quickPress: "none" },
] as const)("shows a saved Caps Lock Tap leader as inactive with Hyper on $key and Quick Press $quickPress", (config) => {
  const caps: Leader = { ...main, trigger: { key: "CapsLock", mode: "tap", holdMs: 300 } };
  show({ config: { leaders: [caps] }, leaderStatus: {
    ...status, hyper: { supported: true, enabled: true, active: true, error: null, ...config },
  } });
  const row = rowOf("Main");
  const reason = "To tap Caps Lock for a leader, choose Caps Lock as the Hyper Key and set Quick Press to Does Nothing.";
  expect(row).toHaveTextContent(reason);
  expect(within(row).getByTitle(reason)).toHaveClass("off");
});

it.each(["windows", "linux"] as const)("shows Hyper configuration on %s when the native backend supports it", async (platform) => {
  const user = userEvent.setup();
  show({ host: { platform, wayland: false }, leaderStatus: {
    ...status, hyper: { supported: true, enabled: false, active: false, error: null },
  } });
  await user.click(screen.getByRole("button", { name: "Configure Hyper key" }));
  await user.click(within(screen.getByRole("dialog", { name: "Configure Hyper key" })).getByRole("combobox", { name: "Hyper Key" }));
  expect(within(screen.getByRole("listbox")).getByRole("option", {
    name: platform === "windows" ? "Right Win" : "Right Super",
  })).toBeInTheDocument();
});

it("keeps shared Hyper assignments while hiding key setup on Wayland", () => {
  const hyper: Leader = { ...main, id: "hyper", name: "Hyper shortcuts", trigger: { mode: "hyper", key: "Hyper", holdMs: 300 } };
  show({ host: { platform: "linux", wayland: true }, config: { leaders: [hyper] }, leaderStatus: {
    ...status, hyper: { supported: false, enabled: true, active: false, error: null },
  } });
  expect(rowOf("Hyper Key")).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Configure Hyper key" })).not.toBeInTheDocument();
});

it("opens Hyper settings independently of adding a leader, hides it when unsupported, and shows a keycap row when configured", async () => {
  const user = userEvent.setup();
  show({ host: { platform: "linux", wayland: false } });
  expect(screen.queryByRole("button", { name: /Hyper/ })).not.toBeInTheDocument();
  cleanup();

  show({ host: { platform: "macos", wayland: false }, config: { leaders: [] }, leaderStatus: {
    ...status, hyper: { supported: true, enabled: false, active: false, error: null },
  } });
  await user.click(screen.getByRole("button", { name: "Configure Hyper key" }));
  const hyper = screen.getByRole("dialog", { name: "Configure Hyper key" });
  expect(within(hyper).getByRole("combobox", { name: "Hyper Key" })).toBeInTheDocument();
  await user.click(within(hyper).getByRole("button", { name: "Cancel" }));
  await user.click(screen.getByText("Add leader", { selector: "button" }));
  expect(within(screen.getByRole("dialog", { name: "Add leader" })).queryByRole("switch", { name: /Hyper/ })).toBeNull();
  cleanup();

  show({ host: { platform: "macos", wayland: false }, leaderStatus: {
    ...status,
    hyper: { supported: true, enabled: true, key: "rightOption", quickPress: "escape", includeShift: false, active: true, error: null },
  } });
  await user.click(within(tree()).getByRole("button", { name: "Slack" }));
  expect(within(inspector()).getByLabelText("Label")).toHaveValue("Slack");
  const activeRow = rowOf("Hyper Key");
  expect(activeRow).toHaveTextContent("Right ⌥Hyper KeyNo shortcuts yet");
  expect(within(activeRow).getByTitle("Hyper key: Right ⌥ · ⌃⌥⌘ · Quick press: Escape")).toBeInTheDocument();
  expect(within(activeRow).getByTitle("Hyper key is active")).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Configure Hyper key" }));
  expect(screen.getByRole("dialog", { name: "Configure Hyper key" })).toBeInTheDocument();
  await user.click(within(dialog()).getByRole("button", { name: "Cancel" }));
  expect(rowOf("Main")).toHaveAttribute("aria-current", "true");
  expect(within(inspector()).getByLabelText("Label")).toHaveValue("Slack");
  cleanup();

  show({ host: { platform: "macos", wayland: false }, leaderStatus: {
    ...status,
    nativeInput: false,
    hyper: { supported: true, enabled: true, key: "capsLock", quickPress: "none", includeShift: true, active: false, error: null },
  } });
  const attentionRow = rowOf("Hyper Key");
  expect(attentionRow).toHaveTextContent("CapsHyper KeyNo shortcuts yet");
  expect(attentionRow).toHaveTextContent("Needs Accessibility and Input Monitoring.");
  expect(within(attentionRow).getByLabelText("Hyper key needs attention")).toBeInTheDocument();
  cleanup();

  const group: Leader = { ...main, id: "hyper", name: "Hyper shortcuts", trigger: { key: "Hyper", mode: "hyper", holdMs: 300 } };
  show({ host: { platform: "macos", wayland: false }, config: { leaders: [group] }, leaderStatus: {
    ...status,
    nativeInput: false,
    hyper: { supported: true, enabled: true, key: "capsLock", quickPress: "none", includeShift: true, active: false, error: null },
  } });
  expect(rowOf("Hyper Key")).toHaveTextContent("CapsHyper Key5 shortcuts");
  expect(rowOf("Hyper Key")).toHaveTextContent("Needs Accessibility and Input Monitoring.");
  expect(screen.getAllByRole("button", { name: "Configure Hyper key" })).toHaveLength(1);
});

it("resizes the panels independently, defaults inspector to centred and remembers explicit widths", async () => {
  const user = userEvent.setup();
  localStorage.clear();
  show();
  const left = screen.getByRole("separator", { name: "Resize leaders" });
  const right = screen.getByRole("separator", { name: "Resize inspector" });
  expect(left).toHaveAttribute("aria-valuenow", "300");
  expect(right).toHaveAttribute("aria-valuenow", "507");
  expect(localStorage.getItem("nimble.leaderCuts.inspectorWidth")).toBeNull();

  left.focus();
  await user.keyboard("{ArrowRight}");
  right.focus();
  await user.keyboard("{ArrowLeft}");
  expect(left).toHaveAttribute("aria-valuenow", "316");
  expect(right).toHaveAttribute("aria-valuenow", "523");
  expect(localStorage.getItem("nimble.leaderCuts.inspectorWidth")).toBe("523");
  expect(localStorage.getItem("nimble.leaderCuts.inspectorWidthCustom")).toBe("true");
  left.focus();
  await user.keyboard("{Home}");
  expect(left).toHaveAttribute("aria-valuenow", "190");
  await user.dblClick(left);
  await user.dblClick(right);
  expect(left).toHaveAttribute("aria-valuenow", "300");
  expect(right).toHaveAttribute("aria-valuenow", "507");
  expect(localStorage.getItem("nimble.leaderCuts.inspectorWidth")).toBeNull();
  expect(localStorage.getItem("nimble.leaderCuts.inspectorWidthCustom")).toBeNull();
});

it("gives the keyboard map more of the page with the splitter under it, and remembers it", async () => {
  const user = userEvent.setup();
  localStorage.clear();
  show();
  const split = screen.getByRole("separator", { name: "Resize keyboard map" });
  const page = split.parentElement;
  expect(page?.style.getPropertyValue("--band")).toBe("0.65");
  split.focus();
  await user.keyboard("{Shift>}{ArrowDown}{/Shift}");
  expect(split).toHaveAttribute("aria-valuenow", "73");
  expect(page?.style.getPropertyValue("--band")).toBe("0.73");
  expect(localStorage.getItem("nimble.leaderCuts.mapHeight")).toBe("0.73");
  cleanup();
  show();
  expect(screen.getByRole("separator", { name: "Resize keyboard map" })).toHaveAttribute("aria-valuenow", "73");
});

it("folds the Details column to a rail and remembers it", async () => {
  const user = userEvent.setup();
  localStorage.clear();
  show();
  await user.click(screen.getByRole("button", { name: "Hide details" }));
  expect(screen.queryByRole("complementary", { name: "Inspector" })).toBeNull();
  expect(screen.queryByRole("separator", { name: "Resize inspector" })).toBeNull();
  expect(localStorage.getItem("nimble.leaderCuts.inspectorFolded")).toBe("true");
  expect(screen.getByRole("button", { name: "Show details" })).toHaveFocus();
  cleanup();

  show();
  const rail = screen.getByRole("button", { name: "Show details" });
  expect(rail).toHaveAttribute("aria-expanded", "false");
  expect(rail).not.toHaveFocus();
  await user.click(rail);
  expect(screen.getByRole("button", { name: "Hide details" })).toHaveFocus();
  expect(screen.getByRole("complementary", { name: "Inspector" })).toBeInTheDocument();
  expect(screen.getByRole("separator", { name: "Resize inspector" })).toBeInTheDocument();
  expect(localStorage.getItem("nimble.leaderCuts.inspectorFolded")).toBe("false");
});

it("opens with the centred default width and an open Details column when storage fails", async () => {
  const user = userEvent.setup();
  const read = vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
    throw new Error("blocked");
  });
  const write = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
    throw new Error("blocked");
  });
  show();
  expect(screen.getByRole("separator", { name: "Resize inspector" })).toHaveAttribute("aria-valuenow", "507");
  await user.click(screen.getByRole("button", { name: "Hide details" }));
  expect(screen.getByRole("button", { name: "Show details" })).toBeInTheDocument();
  read.mockRestore();
  write.mockRestore();
});

it("keeps autosave out of the leaders column, stays quiet when clean and respects the autosave preference", async () => {
  const user = userEvent.setup();
  show();
  expect(screen.queryByRole("switch", { name: "Save changes automatically" })).not.toBeInTheDocument();
  expect(screen.queryByText("Saved")).not.toBeInTheDocument();
  expect(screen.queryByText("Saving…")).not.toBeInTheDocument();
  await user.click(screen.getByText("Add leader", { selector: "button" }));
  await user.click(within(dialog()).getByRole("button", { name: "Add leader" }));
  expect(await screen.findByText("Added Leader 3")).toBeInTheDocument();
  expect(screen.queryByText("Saving…")).not.toBeInTheDocument();
  cleanup();

  resetSettings({ autosave: false });
  show();
  await user.click(screen.getByText("Add leader", { selector: "button" }));
  await user.click(within(dialog()).getByRole("button", { name: "Add leader" }));
  expect(await screen.findByText("Added Leader 3. Save to keep it.")).toBeInTheDocument();
  await user.click(within(screen.getByRole("list", { name: "Leaders" })).getByRole("button", { name: "Edit Leader 3" }));
  await user.click(within(dialog()).getByRole("button", { name: "Remove leader…" }));
  await user.click(within(dialog()).getByRole("button", { name: "Remove" }));
  expect(await screen.findByText("Removed Leader 3. Save to keep it removed.")).toBeInTheDocument();
});

it("copies a key into a free key and cuts one to paste in another menu", async () => {
  const user = userEvent.setup();
  const { latest } = show({ host: { platform: "macos", wayland: false } });
  await user.click(within(map()).getByLabelText(/^A, \w+, Slack/));
  await user.keyboard("{Meta>}c{/Meta}");
  expect(await screen.findByText("Copied Slack")).toBeInTheDocument();
  await user.click(within(map()).getByLabelText("B, free"));
  await user.click(within(screen.getByRole("menu", { name: "Add on b" })).getByRole("menuitem", { name: "Paste Slack" }));
  const pastedSlack = latest()[0].items.find((item) => item.key === "b");
  expect(pastedSlack).toMatchObject({ type: "action", action: { label: "Slack" } });
  expect(pastedSlack?.type === "action" && pastedSlack.action.id).not.toBe(slack.type === "action" && slack.action.id);
  expect(within(inspector()).getByLabelText("Label")).toHaveValue("Slack");

  await user.pointer({ keys: "[MouseRight]", target: within(map()).getByLabelText(/^B, \w+, Slack/) });
  await user.click(within(screen.getByRole("menu", { name: "Key b" })).getByRole("menuitem", { name: /Cut/ }));
  expect(latest()[0].items.some((item) => item.key === "b")).toBe(false);
  await user.dblClick(within(map()).getByLabelText(/^M, Menu, Tools/));
  await user.keyboard("{Meta>}v{/Meta}");
  const inTools = latest()[0].items.find((item) => item.key === "m");
  expect(inTools?.type === "submenu" && inTools.items.map((item) => item.key)).toEqual(["t", "e", "b"]);

  await user.pointer({ keys: "[MouseRight]", target: within(map()).getByLabelText(/^T, \w+, Terminal/) });
  await user.click(within(screen.getByRole("menu", { name: "Key t" })).getByRole("menuitem", { name: "Paste Slack" }));
  expect(screen.getByText("Replaced Terminal with Slack")).toBeInTheDocument();
  let tools = latest()[0].items.find((item) => item.key === "m");
  expect(tools?.type === "submenu" && tools.items.map((item) => `${item.key} ${item.type === "action" ? item.action.label : item.label}`)).toEqual(["t Slack", "e Empty", "b Slack"]);
  await user.pointer({ keys: "[MouseRight]", target: within(map()).getByLabelText(/^E, Menu, Empty/) });
  await user.click(within(screen.getByRole("menu", { name: "Key e" })).getByRole("menuitem", { name: "Delete" }));
  expect(await screen.findByText(/^Deleted Empty/)).toBeInTheDocument();
  tools = latest()[0].items.find((item) => item.key === "m");
  expect(tools?.type === "submenu" && tools.items.map((item) => item.key)).toEqual(["t", "b"]);
});

it("keeps a key's menu on the cut it was opened for when ⌫ is pressed", async () => {
  const user = userEvent.setup();
  const deep: Leader = { ...main, items: [slack, { type: "submenu", key: "m", label: "Tools", items: [{ ...desk, key: "a" }] }] };
  const { latest } = show({ config: { leaders: [deep] } });
  await user.dblClick(within(map()).getByLabelText(/^M, Menu, Tools/));
  await user.pointer({ keys: "[MouseRight]", target: within(map()).getByLabelText(/^A, Launch, Launch Desk/) });
  await user.keyboard("{Backspace}");
  await user.click(within(screen.getByRole("menu", { name: "Key a" })).getByRole("menuitem", { name: "Delete" }));
  expect(latest()[0].items).toEqual([slack, { type: "submenu", key: "m", label: "Tools", items: [] }]);
});

it("says so when a paste has no free key left in the menu", async () => {
  const user = userEvent.setup();
  const keys = [..."abcdefghijklmnopqrstuvwxyz0123456789"];
  const full: Leader = { ...main, items: keys.map((key) => ({ type: "workspace", key, label: `Desk ${key}`, profileId: "desk", mode: "activate" })) };
  const { latest } = show({ host: { platform: "macos", wayland: false }, config: { leaders: [full] } });
  await user.pointer({ keys: "[MouseRight]", target: within(map()).getByLabelText(/^A, Launch, Desk a/) });
  await user.click(within(screen.getByRole("menu", { name: "Key a" })).getByRole("menuitem", { name: /Copy/ }));
  await user.keyboard("{Meta>}v{/Meta}");
  expect(await screen.findByText("This menu has no free key. Change a key or add a menu.")).toBeInTheDocument();
  expect(latest()).toEqual([]);
});

it("drags a key on the map to move it or swap it with another", () => {
  const { latest } = show();
  const drag = (from: RegExp, target: HTMLElement) => {
    document.elementFromPoint = () => target;
    fireEvent.pointerDown(within(map()).getByRole("button", { name: from }), { button: 0, isPrimary: true, clientX: 0, clientY: 0, pointerId: 1 });
    fireEvent.pointerMove(window, { clientX: 40, clientY: 0, pointerId: 1 });
    fireEvent.pointerUp(window, { clientX: 40, clientY: 0, pointerId: 1 });
  };
  drag(/^A, \w+, Slack/, within(map()).getByLabelText("Z, free"));
  expect(latest()[0].items.map((item) => item.key)).toEqual(["z", "m", "d"]);
  expect(screen.getByText("Moved Slack to z")).toBeInTheDocument();
  expect(within(inspector()).getByLabelText("Label")).toHaveValue("Slack");
  drag(/^Z, \w+, Slack/, within(map()).getByLabelText(/^D, Launch, Launch Desk/));
  expect(latest()[0].items.map((item) => `${item.key} ${item.type}`)).toEqual(["d action", "m submenu", "z workspace"]);
  expect(screen.getByText("Swapped Slack and Launch Desk")).toBeInTheDocument();
});

it("puts both splitters back with a double press", async () => {
  const user = userEvent.setup();
  localStorage.clear();
  show();
  const left = screen.getByRole("separator", { name: "Resize leaders" });
  const split = screen.getByRole("separator", { name: "Resize keyboard map" });
  left.focus();
  await user.keyboard("{End}");
  split.focus();
  await user.keyboard("{End}");
  expect(left).not.toHaveAttribute("aria-valuenow", "300");
  for (const handle of [left, split]) {
    fireEvent.pointerDown(handle, { button: 0, isPrimary: true, clientX: 5, clientY: 5, pointerId: 1 });
    fireEvent.lostPointerCapture(handle, { pointerId: 1 });
    fireEvent.pointerDown(handle, { button: 0, isPrimary: true, clientX: 5, clientY: 5, pointerId: 1 });
  }
  expect(left).toHaveAttribute("aria-valuenow", "300");
  expect(split).toHaveAttribute("aria-valuenow", "65");

  const right = screen.getByRole("separator", { name: "Resize inspector" });
  right.focus();
  await user.keyboard("{Home}");
  expect(localStorage.getItem("nimble.leaderCuts.inspectorWidth")).not.toBeNull();
  fireEvent.pointerDown(right, { button: 0, isPrimary: true, clientX: 5, clientY: 5, pointerId: 1 });
  fireEvent.lostPointerCapture(right, { pointerId: 1 });
  fireEvent.pointerDown(right, { button: 0, isPrimary: true, clientX: 5, clientY: 5, pointerId: 1 });
  expect(right).toHaveAttribute("aria-valuenow", "507");
  expect(localStorage.getItem("nimble.leaderCuts.inspectorWidth")).toBeNull();
});

it("edits the Workspace key from the gear on its row", async () => {
  const user = userEvent.setup();
  show({
    host: { platform: "macos", wayland: false },
    live: {
      folder: "/test/nimble", revision: "r1", upgraded: false, upgradeError: null, problem: null, notice: null, benches: [], workspaces: [], overlay: "",
      tiling: { shortcuts: { direct: { "Alt+4": "workspace-switch Mail" } } }, leaderKeys: [{ name: "Launcher", key: "Control+4" }], status: { ownership: "manager", displays: [] },
    },
  });
  await user.click(await screen.findByRole("button", { name: "Edit Workspace key" }));
  const dialog = within(screen.getByRole("dialog", { name: "Edit Workspace key" }));
  const pick = (option: string) => choose(user, dialog.getByRole("combobox", { name: "Workspace key" }), option);
  await pick("Control (⌃)");
  expect(dialog.getByRole("alert")).toHaveTextContent("Launcher");
  expect(dialog.getByRole("button", { name: "Done" })).toBeDisabled();
  await pick("Disabled");
  await user.click(dialog.getByRole("button", { name: "Done" }));
  expect(screen.getByRole("button", { name: /Workspace shortcuts/ })).toHaveTextContent("Off");
});

it.each<Host["platform"]>(["windows", "linux"])("offers Opens on for an app cut on %s only where Nimble can manage windows", async (platform) => {
  const user = userEvent.setup();
  const app = platform === "windows" ? { kind: "exe", path: "C:/Apps/Terminal.exe" } as const : { kind: "desktopId", id: "term.desktop" } as const;
  const item: MenuItem = { type: "action", key: "t", action: { id: "term", label: "Terminal", targets: { ...unavailableTargets(), [platform]: { type: "app", app } } } };
  const row = (id: string, name: string) => ({ id, name, color: "blue", displays: [], enter: [], leave: [], keys: [], benches: [], commands: [] });
  const live = (management: boolean): WorkspaceSnapshot => ({
    folder: "/test/nimble", revision: "r1", upgraded: false, upgradeError: null, problem: null, notice: null, benches: [], overlay: "", tiling: null, leaderKeys: [],
    workspaces: [row("code", "Code"), row("mail", "Post")], status: { ownership: management ? "manager" : "unsupported", displays: [], capabilities: { management } },
  });
  const options = { host: { platform, wayland: false }, config: { leaders: [{ ...main, items: [item] }] }, focus: { leaderId: "main", keys: ["t"] } };
  const { latest } = show({ ...options, live: live(true) });
  await choose(user, await within(inspector()).findByRole("combobox", { name: "Opens on" }), "Post");
  expect(latest()[0].items).toEqual([{ ...item, opensOn: "mail" }]);
  cleanup();
  show({ ...options, live: live(false) });
  await screen.findAllByText("Terminal");
  expect(within(inspector()).queryByRole("combobox", { name: "Opens on" })).not.toBeInTheDocument();
});

describe("Shortcuts", () => {
  const leadersIn = async (user: ReturnType<typeof userEvent.setup>) => {
    const panel = screen.getByRole("dialog", { name: "Shortcuts" });
    await user.type(within(panel).getByRole("combobox"), "example.com{Enter}");
    return within(panel).queryAllByRole("radio").map((radio) => radio.textContent);
  };
  const hyperStatus: LeaderStatus = { ...status, hyper: { supported: true, enabled: true, active: true, error: null } };

  it("creates a Main leader first when there is none", async () => {
    const user = userEvent.setup();
    const { latest } = show({ config: { leaders: [] } });
    await user.click(screen.getByRole("button", { name: "Shortcuts" }));
    expect(latest().map(({ name }) => name)).toEqual(["Main"]);
    await user.type(screen.getByRole("combobox", { name: /^Search apps/ }), "example.com{Enter}e");
    expect(latest()[0].items).toMatchObject([{ key: "e", action: { label: "example.com" } }]);
  });

  it("offers Hyper only when this computer supports it and it is set up", async () => {
    const user = userEvent.setup();
    const host: Host = { platform: "macos", wayland: false };
    show({ host, leaderStatus: hyperStatus });
    await user.click(screen.getByRole("button", { name: "Shortcuts" }));
    expect(await leadersIn(user)).toEqual([expect.stringMatching(/Main$/), expect.stringMatching(/Code$/), "Hyper"]);
    cleanup();
    show({ host, leaderStatus: { ...status, hyper: { supported: true, enabled: false, active: false, error: null } } });
    await user.click(screen.getByRole("button", { name: "Shortcuts" }));
    expect(await leadersIn(user)).toHaveLength(2);
  });
});

describe("recording a new key for an item", () => {
  it("keeps focus on the key button", async () => {
    const user = userEvent.setup();
    show();
    await user.click(within(map()).getByLabelText(/Slack/));
    await user.click(within(inspector()).getByRole("button", { name: "Key a. Click, then press a new key." }));
    await user.keyboard("z");
    await waitFor(() => expect(within(inspector()).getByRole("button", { name: "Key z. Click, then press a new key." })).toHaveFocus());
  });

  it("drops a refusal when Escape stops listening", async () => {
    const user = userEvent.setup();
    show();
    await user.click(within(map()).getByLabelText(/Slack/));
    await user.click(within(inspector()).getByRole("button", { name: "Key a. Click, then press a new key." }));
    await user.keyboard("m");
    expect(within(inspector()).getByRole("alert")).toHaveTextContent("already uses");
    await user.keyboard("{Escape}");
    expect(within(inspector()).queryByRole("alert")).toBeNull();
  });
});

describe("snippet cuts", () => {
  const saved: Snippet[] = [{ name: "Email address", text: "me@example.com", apps: [] }, { name: "Home address", text: "14 Long Street", apps: [] }];
  const inspector = () => screen.getByRole("complementary", { name: "Inspector" });

  it("adds a key that pastes the snippet you choose", async () => {
    const user = userEvent.setup();
    const { latest } = show({ snippets: saved });
    await user.click(screen.getByRole("button", { name: "Add" }));
    await user.click(screen.getByRole("menuitem", { name: /^Paste a snippet/ }));
    expect(await within(inspector()).findByRole("combobox", { name: "Find a snippet" })).toHaveFocus();
    await user.keyboard("home{Enter}");
    expect(latest()[0].items[3]).toEqual({ type: "snippet", key: "h", autoLabel: true, label: "Home address", snippet: "Home address" });
    expect(latest()[0].items.slice(0, 3)).toEqual(main.items);
    expect(within(inspector()).getByRole("button", { name: "Change snippet" })).toHaveFocus();
    expect(within(inspector()).getByRole("button", { name: /^Key h\./ })).toBeInTheDocument();
    await user.keyboard("{Enter}email{Enter}");
    expect(latest()[0].items[3]).toMatchObject({ key: "h", snippet: "Email address" });
  });

  it("takes the next letter of the name when the first is in use, inside a submenu too", async () => {
    const user = userEvent.setup();
    const taken: MenuItem = { type: "snippet", key: "h", label: "Mine", snippet: "Email address" };
    const { latest } = show({ snippets: saved, config: { leaders: [{ ...main, items: [{ type: "submenu", key: "t", label: "Text", items: [taken] }] }] } });
    await user.click(within(tree()).getByRole("button", { name: "Text" }));
    await user.click(screen.getByRole("button", { name: /^Add to Text/ }));
    await user.click(screen.getByRole("menuitem", { name: /^Paste a snippet/ }));
    await within(inspector()).findByRole("combobox", { name: "Find a snippet" });
    await user.keyboard("home{Enter}");
    expect(latest()[0].items).toEqual([{ type: "submenu", key: "t", label: "Text", items: [taken, { type: "snippet", key: "o", autoLabel: true, label: "Home address", snippet: "Home address" }] }]);
  });

  it.each([["another key", "q"], ["the same key", "b"]])("keeps a key set by hand to %s", async (_, key) => {
    const user = userEvent.setup();
    const { latest } = show({ snippets: saved });
    await user.click(screen.getByRole("button", { name: "Add" }));
    await user.click(screen.getByRole("menuitem", { name: /^Paste a snippet/ }));
    await user.click(within(inspector()).getByRole("button", { name: /^Key b\./ }));
    await user.keyboard(key);
    await user.click(await within(inspector()).findByRole("combobox", { name: "Find a snippet" }));
    await user.keyboard("home{Enter}");
    expect(latest()[0].items[3]).toMatchObject({ key, snippet: "Home address" });
  });

  it("keeps the key a snippet was added on from the map", async () => {
    const user = userEvent.setup();
    const { latest } = show({ snippets: saved });
    await user.click(screen.getByRole("button", { name: "X, free" }));
    await user.click(screen.getByRole("menuitem", { name: /^Paste a snippet/ }));
    await within(inspector()).findByRole("combobox", { name: "Find a snippet" });
    await user.keyboard("home{Enter}");
    expect(latest()[0].items[3]).toMatchObject({ key: "x", snippet: "Home address" });
  });

  it("holds the warning for a new cut until its chooser closes without a choice", async () => {
    const user = userEvent.setup();
    show({ snippets: saved });
    await user.click(screen.getByRole("button", { name: "Add" }));
    await user.click(screen.getByRole("menuitem", { name: /^Paste a snippet/ }));
    const find = await within(inspector()).findByRole("combobox", { name: "Find a snippet" });
    expect(screen.queryByText(/^Not saved/)).toBeNull();
    await user.keyboard("zz{Escape}");
    expect(find).toHaveValue("");
    expect(screen.queryByText(/^Not saved/)).toBeNull();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("combobox", { name: "Find a snippet" })).toBeNull();
    expect(screen.getByText("Not saved. Choose a snippet for this key.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Choose a snippet" })).toHaveFocus();
    await user.keyboard("{Enter}");
    expect(await screen.findByRole("combobox", { name: "Find a snippet" })).toHaveFocus();
    expect(screen.queryByText(/^Not saved/)).toBeNull();
    await user.keyboard("{Enter}");
    expect(within(inspector()).getByRole("textbox", { name: "Label" })).toHaveValue("Email address");
    expect(screen.queryByText(/^Not saved/)).toBeNull();
  });

  it("warns about a new cut once the user moves on without choosing", async () => {
    const user = userEvent.setup();
    show({ snippets: saved });
    await user.click(screen.getByRole("button", { name: "Add" }));
    await user.click(screen.getByRole("menuitem", { name: /^Paste a snippet/ }));
    await within(inspector()).findByRole("combobox", { name: "Find a snippet" });
    await user.click(within(inspector()).getByRole("textbox", { name: "Label" }));
    expect(screen.getByText("Not saved. Choose a snippet for this key.")).toBeInTheDocument();
    expect(screen.getByRole("listbox", { name: "Saved snippets" })).toBeInTheDocument();
  });

  it("opens the chooser without a warning when a key is changed to paste a snippet", async () => {
    const user = userEvent.setup();
    show({ snippets: saved, config: { leaders: [{ ...main, items: [{ type: "snippets", key: "s", label: "Snippets" }] }] } });
    await user.click(within(tree()).getByRole("button", { name: "Snippets" }));
    await choose(user, within(inspector()).getByRole("combobox", { name: "Does" }), "Paste a snippet");
    expect(await screen.findByRole("combobox", { name: "Find a snippet" })).toHaveFocus();
    expect(screen.queryByText(/^Not saved/)).toBeNull();
  });

  it("arrives with the wanted cut added, selected and ready for another key", async () => {
    const user = userEvent.setup();
    const { latest, edits } = show({ snippets: saved, focus: { add: { kind: "snippet", snippet: "Email address" } } });
    expect(edits).toHaveBeenCalledOnce();
    expect(latest().map(({ items }) => items.length)).toEqual([4, 0]);
    const cap = within(inspector()).getByRole("button", { name: /^Key [a-z]\./ });
    expect(cap).toHaveFocus();
    await user.click(cap);
    await user.keyboard("q");
    expect(latest()[0].items[3]).toEqual({ type: "snippet", key: "q", autoLabel: true, label: "Email address", snippet: "Email address" });
  });

  it("selects the cut that is already there instead of adding another", () => {
    const own: MenuItem = { type: "snippets", key: "x", label: "My text" };
    const { edits } = show({ config: { leaders: [main, { ...code, items: [{ type: "submenu", key: "t", label: "Text", items: [own] }] }] }, focus: { add: { kind: "snippets" } } });
    expect(edits).not.toHaveBeenCalled();
    expect(within(inspector()).getByRole("textbox", { name: "Label" })).toHaveValue("My text");
  });

  it("adds a wanted cut only once, even after leaving and coming back", async () => {
    const user = userEvent.setup();
    const { edits, unmount, Harness } = show({ focus: { add: { kind: "snippets" } } });
    expect(edits).toHaveBeenCalledOnce();
    await user.click(within(inspector()).getByRole("button", { name: "Delete…" }));
    unmount();
    render(<Harness />);
    expect(edits).toHaveBeenCalledOnce();
    expect(screen.getByText("Pick a key")).toBeInTheDocument();
  });

  it("makes a leader for the wanted cut when there is none", () => {
    const { latest } = show({ config: { leaders: [] }, focus: { add: { kind: "snippets" } } });
    expect(latest()).toMatchObject([{ name: "Main", items: [{ type: "snippets", key: "s" }] }]);
  });
});
