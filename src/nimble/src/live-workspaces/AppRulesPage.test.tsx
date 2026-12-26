import { emit } from "@tauri-apps/api/event";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent, { type UserEvent } from "@testing-library/user-event";
import { replaceText } from "../test/replaceText";
import { beforeEach, describe, expect, it } from "vitest";
import { HostContext } from "../app/platform";
import type { Platform } from "../runtime/types";
import { CONFIG_CHANGED_EVENT } from "../runtime/api";
import { mockCommands, type CommandCall } from "../test/mockCommands";
import type { AppRule, AppRulesSnapshot, BuiltInGroup, InstalledApp, OpenWindow, PendingExclusionRelease, RuleChange } from "../workspace/api";
import { forgetInstalledApps } from "../workspace/apps";
import { sameRule } from "./ruleModel";
import type { Management, ManagementStatus, WorkspaceEdit, WorkspaceSnapshot } from "./api";
import WorkspacesPage from "./WorkspacesPage";

const APPS: InstalledApp[] = [
  { name: "Rider", app: { kind: "bundleId", id: "com.jetbrains.rider" } },
  { name: "Grab-it", app: { kind: "bundleId", id: "com.grabit.app" } },
  { name: "GarageBand", app: { kind: "bundleId", id: "com.apple.garageband10" } },
  { name: "OpenWhispr", app: { kind: "bundleId", id: "com.openwhispr.app" } },
  { name: "Calculator", app: { kind: "bundleId", id: "com.apple.calculator" } },
];

const openWindow = (id: string, app: string, title: string) => ({
  id, app: { kind: "bundleId" as const, id: app }, appName: APPS.find((known) => known.app.kind === "bundleId" && known.app.id === app)?.name ?? "", title, displayId: "d", rect: { x: 0, y: 0, width: 50, height: 50 },
});
const OPEN = [
  openWindow("window-1", "com.jetbrains.rider", "Settings"),
  openWindow("window-2", "com.jetbrains.rider", "Plugin Settings"),
  openWindow("window-3", "com.jetbrains.rider", "nimble – main.rs"),
  openWindow("window-4", "com.grabit.app", "Settings"),
];

const FINDER = "com.apple.finder";
const UNKNOWN = "com.example.unknown";
const bundleRequests = (calls: CommandCall[]) => calls.filter((call) => call.cmd === "workspace_request"
  && (call.payload as { request: { kind: string } }).request.kind === "bundleNames");

const builtin = { id: "built-in-uuid", name: "Built-in", primary: true, builtIn: true, workArea: { x: 0, y: 0, width: 100, height: 80 } };

const EXCLUSIONS: BuiltInGroup[] = [
  { id: "launchers", label: "Launchers", hint: "Apps that open other apps from a search box.", on: true, entries: [
    { id: "launchers.raycast", label: "Raycast", on: true },
    { id: "launchers.alfred", label: "Alfred", on: true },
  ] },
  { id: "fixed-size-windows", label: "Fixed-size windows", hint: "Windows with a title bar that can’t be resized.", on: true, entries: [] },
];

function switched(groups: BuiltInGroup[], id: string, on: boolean): BuiltInGroup[] {
  return groups.map((group) => ({
    ...group,
    on: group.id === id ? on : group.on,
    entries: group.entries.map((entry) => entry.id === id ? { ...entry, on } : entry),
  }));
}

function apply(rules: AppRulesSnapshot, change: RuleChange): AppRulesSnapshot {
  const gone = (rule: AppRule) => change.apps.some((app) => sameRule(app, rule)) || (change.remove ?? []).some((app) => sameRule(app, rule));
  const target = change.rule === "floatOnWorkspace" ? "float" : change.rule === "excludeFromManagement" ? "exclude" : null;
  const next = { ...rules, float: rules.float.filter((rule) => !gone(rule)), exclude: rules.exclude.filter((rule) => !gone(rule)) };
  if (!target && (change.workspace || change.width || change.height || change.minWidth || change.minHeight)) next.unlisted += 1;
  if (target) next[target] = [...next[target], ...change.apps.map((app) => ({ ...app, label: change.label ?? undefined }))];
  return { ...next, revision: `${rules.revision}+` };
}

function backend({ float = [], exclude = [], pending = [], problem = null, problems = [], last = APPS[0], managing = false, platform = "macos", loadError, workspaces = [], apps = APPS, open = OPEN, overlay = "OpenWhispr", unlisted = 0 }: {
  unlisted?: number;
  apps?: InstalledApp[];
  open?: OpenWindow[];
  overlay?: string;
  workspaces?: WorkspaceSnapshot["workspaces"];
  float?: AppRule[];
  exclude?: AppRule[];
  pending?: PendingExclusionRelease[];
  problem?: string | null;
  problems?: string[];
  last?: InstalledApp | null;
  managing?: boolean;
  platform?: Platform;
  loadError?: string;
} = {}) {
  let rules: AppRulesSnapshot = { folder: "/test/nimble", revision: "r1", problem, float, exclude, builtInExclusions: EXCLUSIONS, returnReopenedApps: true, pendingReleases: pending, problems, unlisted };
  let fail: string | null = null;
  const status: ManagementStatus = managing
    ? { ownership: "manager", enabled: true, paused: false, permission: true, workspaceMode: "isolated", displays: [builtin], workspaces: [], pendingExclusionReleases: pending }
    : { ownership: "disabled", permission: true, displays: [builtin] };
  let snapshot: WorkspaceSnapshot = {
    folder: "/test/nimble", revision: "r1", upgraded: false, upgradeError: null, problem: null, notice: null, benches: [],
    overlay, workspaces, status, tiling: null, leaderKeys: [],
  };
  const changes: RuleChange[] = [];
  const switches: { id: string; on: boolean }[] = [];
  const reopened: boolean[] = [];
  const edits: WorkspaceEdit[] = [];
  const manages: Management[] = [];
  const calls = mockCommands({
    live_workspace_request: ({ request }) => {
      switch (request.kind) {
        case "load": return snapshot;
        case "status": return snapshot.status;
        case "edit":
          if (fail) throw fail;
          edits.push(request.edit);
          if (request.edit.kind === "overlay") snapshot = { ...snapshot, overlay: request.edit.app };
          return snapshot;
        case "manage":
          manages.push(request.action);
          return snapshot;
        default: return null;
      }
    },
    workspace_request: ({ request }) => {
      switch (request.kind) {
        case "apps": return apps;
        case "bundleNames": return request.bundleIds.map((id) => id === FINDER ? "Finder" : null);
        case "appRules":
          if (loadError) throw loadError;
          return rules;
        case "lastApp": return last;
        case "openWindows": return { available: true, reason: null, displays: [], windows: open };
        case "saveAppRule":
          if (fail) throw fail;
          expect(request.basedOn).toBe(snapshot.revision);
          changes.push(request.change);
          rules = apply(rules, request.change);
          snapshot = { ...snapshot, revision: rules.revision };
          return rules;
        case "saveBuiltInExclusion":
          if (fail) throw fail;
          expect(request.basedOn).toBe(snapshot.revision);
          switches.push({ id: request.id, on: request.on });
          rules = { ...rules, builtInExclusions: switched(rules.builtInExclusions, request.id, request.on), revision: `${rules.revision}+` };
          snapshot = { ...snapshot, revision: rules.revision };
          return rules;
        case "saveReturnReopenedApps":
          if (fail) throw fail;
          expect(request.basedOn).toBe(snapshot.revision);
          reopened.push(request.on);
          rules = { ...rules, returnReopenedApps: request.on, revision: `${rules.revision}+` };
          snapshot = { ...snapshot, revision: rules.revision };
          return rules;
        default: return [];
      }
    },
  });
  return {
    calls, changes, switches, reopened, edits, manages,
    fail: (error: string | null) => { fail = error; },
    external: (next: Partial<AppRulesSnapshot>) => {
      rules = { ...rules, ...next, revision: "outside" };
      snapshot = { ...snapshot, revision: "outside" };
    },
    platform,
  };
}

async function openRules(user: UserEvent, platform: Platform = "macos") {
  render(<HostContext.Provider value={{ platform, wayland: false }}><WorkspacesPage /></HostContext.Provider>);
  await user.click((await screen.findAllByRole("button", { name: /App rules/ }))[0]);
  return await screen.findByRole("heading", { name: "App rules" });
}

const last = <T,>(items: T[]) => items[items.length - 1];
const list = () => screen.getByRole("list", { name: "App rules" });
const rows = () => within(list()).getAllByRole("listitem").map((row) => row.textContent);
const ruleButton = (name: string) => screen.getByRole("button", { name: new RegExp(`^${name}: .*Change rule$`) });

beforeEach(() => forgetInstalledApps());

describe("App rules", () => {
  it("lists rules with their IDs, counts and plain-language meanings", async () => {
    const user = userEvent.setup();
    backend({
      float: [{ bundleId: "com.jetbrains.rider" }, { appName: "Calculator" }],
      exclude: [{ bundleId: "com.grabit.app", label: "Grab-it" }, { bundleId: "com.grabit.helper", label: "Grab-it" }, { exe: "grab.exe" }],
    });
    await openRules(user);
    await waitFor(() => expect(rows()).toHaveLength(3));
    expect(screen.getByText("3 rules on this Mac. Apps without a rule use the Workspace layout.")).toBeInTheDocument();
    expect(screen.getByText("com.grabit.app · com.grabit.helper")).toBeInTheDocument();
    expect(screen.getByText("name: Calculator")).toBeInTheDocument();
    expect(ruleButton("Rider")).toHaveTextContent("Floats");
    expect(ruleButton("Grab-it")).toHaveTextContent("Excluded");
    expect(screen.getByText(/1 rule here is for another computer/)).toBeInTheDocument();
    await user.click(ruleButton("Rider"));
    expect(screen.getByText("Skips automatic placement. On macOS, you can still send its windows to another Workspace.")).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: "All 3" })).toBeChecked();
    expect(screen.getByRole("button", { name: /App rules.*3 rules/ })).toBeInTheDocument();
  });

  it("names missing bundles in one batch and leaves their stored rules alone", async () => {
    const user = userEvent.setup();
    const fake = backend({
      float: [{ bundleId: FINDER }, { bundleId: "com.apple.calculator", label: "com.apple.calculator" }, { bundleId: UNKNOWN }],
      exclude: [{ bundleId: FINDER, label: FINDER }],
    });
    await openRules(user);
    expect(await screen.findByRole("button", { name: "Finder: Floats. Change rule" })).toBeVisible();
    expect(screen.getByRole("button", { name: "Finder: Excluded. Change rule" })).toBeVisible();
    expect(within(list()).getAllByText("Fi")).toHaveLength(2);
    expect(ruleButton("Calculator")).toBeVisible();
    expect(within(list()).getByText(UNKNOWN, { selector: "strong" })).toBeVisible();
    expect(bundleRequests(fake.calls)).toEqual([
      { cmd: "workspace_request", payload: { request: { kind: "bundleNames", bundleIds: [FINDER, UNKNOWN] } } },
    ]);
    expect(fake.changes).toEqual([]);
  });

  it("keeps custom names and shared groups even when a label matches one member's bundle ID", async () => {
    const user = userEvent.setup();
    const fake = backend({
      float: [{ bundleId: FINDER, label: FINDER }, { bundleId: "com.example.helper", label: FINDER }],
      exclude: [{ bundleId: FINDER, label: "File browser" }],
    });
    await openRules(user);
    expect(await screen.findByText(FINDER + " · com.example.helper")).toBeVisible();
    expect(ruleButton("File browser")).toBeVisible();
    expect(within(list()).getByText(FINDER, { selector: "strong" })).toBeVisible();
    expect(bundleRequests(fake.calls)).toEqual([]);
  });

  it("resolves Finder on manual entry and leaves picker searches on the catalog", async () => {
    const user = userEvent.setup();
    const fake = backend({ last: null });
    await openRules(user);
    await user.click(screen.getByRole("button", { name: "Add rule" }));
    const search = screen.getByRole("searchbox", { name: "Search installed apps" });
    await replaceText(user, search, "finder");
    expect(await screen.findByText(/No installed app matches “finder”/)).toBeVisible();
    await replaceText(user, search, "calc");
    expect(await screen.findByRole("button", { name: /Calculator/ })).toBeVisible();
    expect(bundleRequests(fake.calls)).toEqual([]);
    await user.click(screen.getByRole("button", { name: "Can’t find it? Enter its bundle ID or name" }));
    await replaceText(user, screen.getByRole("textbox", { name: "ID or name" }), FINDER);
    await user.click(screen.getByRole("button", { name: "Choose" }));
    const rule = await screen.findByRole("dialog", { name: "Rule for Finder" });
    await user.click(within(rule).getByRole("radio", { name: /Float on its Workspace/ }));
    await user.click(within(rule).getByRole("button", { name: "Add rule" }));
    expect(await screen.findByRole("button", { name: "Finder: Floats. Change rule" })).toBeVisible();
    expect(within(list()).getByText("Fi")).toBeVisible();
    expect(fake.changes).toEqual([{ label: "Finder", apps: [{ bundleId: FINDER }], rule: "floatOnWorkspace" }]);
    expect(bundleRequests(fake.calls)).toEqual([
      { cmd: "workspace_request", payload: { request: { kind: "bundleNames", bundleIds: [FINDER] } } },
    ]);
  });

  it("filters by text and rule, and says when nothing matches", async () => {
    const user = userEvent.setup();
    backend({ float: [{ bundleId: "com.jetbrains.rider" }], exclude: [{ bundleId: "com.grabit.app" }] });
    await openRules(user);
    await waitFor(() => expect(rows()).toHaveLength(2));
    await user.click(screen.getByRole("radio", { name: "Excluded 1" }));
    expect(rows()).toEqual([expect.stringContaining("Grab-it")]);
    await replaceText(user, screen.getByRole("searchbox", { name: "Filter rules" }), "rider");
    expect(screen.getByText("No rules match.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Clear filter" }));
    expect(screen.getByRole("searchbox", { name: "Filter rules" })).toHaveFocus();
    expect(screen.getByRole("searchbox", { name: "Filter rules" })).toHaveValue("");
    expect(rows()).toHaveLength(2);
  });

  it("offers the app used last, then adds Float with plain consequences", async () => {
    const user = userEvent.setup();
    const fake = backend();
    await openRules(user);
    expect(await screen.findByRole("heading", { name: "No app rules yet" })).toBeVisible();
    expect(screen.queryByRole("searchbox", { name: "Filter rules" })).not.toBeInTheDocument();
    expect(screen.queryByRole("radio", { name: "All 0" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Add rule" }));
    const dialog = await screen.findByRole("dialog", { name: "Add rule" });
    await user.click(await within(dialog).findByRole("button", { name: "Choose Rider" }));
    const rule = await screen.findByRole("dialog", { name: "Rule for Rider" });
    await user.click(within(rule).getByText("What each rule means"));
    expect(within(rule).getByText("Exclude from management takes priority over Float on its Workspace and saved Bench placements.")).toBeVisible();
    expect(within(rule).getAllByRole("radio").map((radio) => radio.getAttribute("value"))).toEqual(["layout", "float", "exclude"]);
    expect(within(rule).getByRole("button", { name: "Add rule" })).toBeDisabled();
    expect(within(rule).getByText("Applies within a second. No window moves until management is on.")).toBeInTheDocument();
    await user.click(within(rule).getByRole("radio", { name: /Float on its Workspace/ }));
    expect(within(rule).getByRole("row", { name: /Bench places it/ })).toHaveTextContent("Keeps size");
    await user.click(within(rule).getByRole("button", { name: "Add rule" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(fake.changes).toEqual([{ label: "Rider", apps: [{ bundleId: "com.jetbrains.rider" }], rule: "floatOnWorkspace" }]);
    await waitFor(() => expect(ruleButton("Rider")).toHaveFocus());
    expect(screen.getByText("Rider: Floats.")).toBeInTheDocument();
  });

  it("adds a title pattern and kind, listing the open windows they match as you type", async () => {
    const user = userEvent.setup();
    const fake = backend();
    await openRules(user);
    await user.click(await screen.findByRole("button", { name: "Add rule" }));
    const dialog = await screen.findByRole("dialog", { name: "Add rule" });
    await user.click(await within(dialog).findByRole("button", { name: "Choose Rider" }));
    const rule = await screen.findByRole("dialog", { name: "Rule for Rider" });
    expect(within(rule).queryByRole("region", { name: "Open windows it matches" })).not.toBeInTheDocument();
    await user.type(within(rule).getByRole("textbox", { name: "Window title" }), "settings");
    const matches = await within(rule).findByRole("region", { name: "Open windows it matches" });
    await waitFor(() => expect(within(matches).getAllByRole("listitem").map((item) => item.textContent)).toEqual(["Settings", "Plugin Settings"]));
    expect(within(matches).getByText("Matches 2 open windows.")).toBeVisible();

    await user.click(within(rule).getByRole("checkbox", { name: "Match as pattern" }));
    await replaceText(user, within(rule).getByRole("textbox", { name: "Window title" }), "(?i)^sett");
    expect(within(within(rule).getByRole("region", { name: "Open windows it matches" })).getAllByRole("listitem").map((item) => item.textContent)).toEqual(["Settings"]);
    await replaceText(user, within(rule).getByRole("textbox", { name: "Window title" }), "(?x)^Sett");
    expect(within(rule).getByText(/Nimble checks this pattern when you add the rule/)).toBeVisible();
    await user.click(within(rule).getByRole("radio", { name: /Float on its Workspace/ }));
    expect(within(rule).getByRole("button", { name: "Add rule" })).toBeEnabled();
    await replaceText(user, within(rule).getByRole("textbox", { name: "Window title" }), "^Sett");
    expect(within(within(rule).getByRole("region", { name: "Open windows it matches" })).getAllByRole("listitem").map((item) => item.textContent)).toEqual(["Settings"]);

    await user.selectOptions(within(rule).getByRole("combobox", { name: "Window kind" }), "Dialog");
    expect(within(rule).getByText("Matches 1 open window, whatever their kind.")).toBeVisible();
    await user.click(within(rule).getByRole("button", { name: "Add rule" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(fake.changes).toEqual([{
      label: "Rider", apps: [{ bundleId: "com.jetbrains.rider" }], rule: "floatOnWorkspace", titleRegex: "^Sett", kind: "dialog",
    }]);
    expect(screen.getByText("Rider dialog windows with titles matching ^Sett: Floats. Other Rider windows keep their rule. "
      + "This rule isn’t listed here: open the configuration to change or remove it under [[tiling.rules]].")).toBeInTheDocument();
  });

  it("adds a rule that sends the first window to a Workspace at a size and minimum size", async () => {
    const user = userEvent.setup();
    const chat = { id: "chat", name: "Chat", color: null, displays: [], enter: [], leave: [], keys: [], benches: [], commands: [] };
    const fake = backend({ workspaces: [chat] });
    await openRules(user);
    await user.click(await screen.findByRole("button", { name: "Add rule" }));
    const dialog = await screen.findByRole("dialog", { name: "Add rule" });
    await user.click(await within(dialog).findByRole("button", { name: "Choose Rider" }));
    const rule = await screen.findByRole("dialog", { name: "Rule for Rider" });
    const first = within(rule).getByRole("checkbox", { name: "Only the first window" });
    expect(first).toBeDisabled();
    await user.selectOptions(within(rule).getByRole("combobox", { name: "Workspace" }), "Chat");
    await user.click(first);
    const size = within(rule).getByRole("group", { name: "Size" });
    await user.type(within(size).getByRole("spinbutton", { name: "Width, percent of the display" }), "60");
    await user.type(within(size).getByRole("spinbutton", { name: "Height, percent of the display" }), "70");
    expect(within(rule).getByRole("group", { name: "Column width" })).toHaveTextContent("60% in Scrolling");
    const minimum = within(rule).getByRole("group", { name: "Minimum size" });
    await user.type(within(minimum).getByRole("spinbutton", { name: "Minimum width, points" }), "600");
    await user.click(within(rule).getByRole("radio", { name: /Float on its Workspace/ }));
    await user.click(within(rule).getByRole("button", { name: "Add rule" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(fake.changes).toEqual([{
      label: "Rider", apps: [{ bundleId: "com.jetbrains.rider" }], rule: "floatOnWorkspace",
      workspace: "chat", windows: "first", width: 60, height: 70, minWidth: 600,
    }]);
  });

  it("asks for whole numbers in range before it adds a rule with a size", async () => {
    const user = userEvent.setup();
    const fake = backend();
    await openRules(user);
    await user.click(await screen.findByRole("button", { name: "Add rule" }));
    await user.click(await within(await screen.findByRole("dialog", { name: "Add rule" })).findByRole("button", { name: "Choose Rider" }));
    const rule = await screen.findByRole("dialog", { name: "Rule for Rider" });
    await user.click(within(rule).getByRole("radio", { name: /Float on its Workspace/ }));
    const add = within(rule).getByRole("button", { name: "Add rule" });
    const width = within(rule).getByRole("spinbutton", { name: "Width, percent of the display" });
    const height = within(rule).getByRole("spinbutton", { name: "Height, percent of the display" });
    const minimum = within(rule).getByRole("spinbutton", { name: "Minimum width, points" });
    for (const [field, text, message] of [
      [width, "300", "Enter a whole number from 10 to 100."],
      [width, "5", "Enter a whole number from 10 to 100."],
      [height, "55.5", "Enter a whole number from 10 to 100."],
      [minimum, "0", "Enter a whole number from 1 to 10000."],
    ] as const) {
      await replaceText(user, field, text);
      await user.tab();
      expect(field).toBeInvalid();
      expect(within(rule).getByText(message)).toBeVisible();
      expect(add).toBeDisabled();
      await user.clear(field);
      expect(within(rule).queryByText(message)).not.toBeInTheDocument();
      expect(add).toBeEnabled();
    }
    await user.type(width, "60");
    await user.type(minimum, "1e3");
    await user.click(add);
    await waitFor(() => expect(fake.changes).toEqual([{
      label: "Rider", apps: [{ bundleId: "com.jetbrains.rider" }], rule: "floatOnWorkspace", width: 60, minWidth: 1000,
    }]));
  });

  it("adds a tiled rule that sends an app to its Workspace", async () => {
    const user = userEvent.setup();
    const chat = { id: "chat", name: "Chat", color: null, displays: [], enter: [], leave: [], keys: [], benches: [], commands: [] };
    const fake = backend({ workspaces: [chat] });
    await openRules(user);
    await user.click(await screen.findByRole("button", { name: "Add rule" }));
    await user.click(await within(await screen.findByRole("dialog", { name: "Add rule" })).findByRole("button", { name: "Choose Rider" }));
    const rule = await screen.findByRole("dialog", { name: "Rule for Rider" });
    await user.click(within(rule).getByRole("radio", { name: /Tile in the Workspace layout/ }));
    expect(within(rule).getByRole("button", { name: "Add rule" })).toBeDisabled();
    expect(within(rule).getByText("Choose a Workspace or a size above, so the rule has something to do.")).toBeVisible();
    await user.selectOptions(within(rule).getByRole("combobox", { name: "Workspace" }), "Chat");
    await user.type(within(rule).getByRole("spinbutton", { name: "Minimum width, points" }), "600");
    await user.click(within(rule).getByRole("button", { name: "Add rule" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(fake.changes).toEqual([{
      label: "Rider", apps: [{ bundleId: "com.jetbrains.rider" }], rule: "useWorkspaceLayout", workspace: "chat", minWidth: 600,
    }]);
    expect(screen.getByText("Rider: New windows open on Chat, at the sizes you set. "
      + "This rule isn’t listed here: open the configuration to change or remove it under [[tiling.rules]].").closest(".ws-announcement")).toBeNull();
    expect(screen.queryByText(/^Removed the rule/)).not.toBeInTheDocument();
    expect(screen.queryByText("No app rules yet")).toBeNull();
    expect(screen.queryByText("Every app uses its Workspace’s layout.")).toBeNull();
    expect(screen.getByRole("button", { name: /App rules/ })).toHaveTextContent("1 rule");
  });

  it("says how many saved rules it does not list", async () => {
    const user = userEvent.setup();
    backend({ unlisted: 2, float: [{ bundleId: "com.jetbrains.rider" }] });
    await openRules(user);
    expect(await screen.findByText("3 rules on this Mac. Apps without a rule use the Workspace layout.")).toBeVisible();
    expect(screen.getByText(/^2 rules aren’t listed here/)).toBeVisible();
    expect(rows()).toHaveLength(1);
  });

  it("offers Float instead of a tiled rule for fixed-size windows on macOS", async () => {
    const user = userEvent.setup();
    const chat = { id: "chat", name: "Chat", color: null, displays: [], enter: [], leave: [], keys: [], benches: [], commands: [] };
    const fake = backend({ workspaces: [chat] });
    await openRules(user);
    await user.click(await screen.findByRole("button", { name: "Add rule" }));
    await user.click(await within(await screen.findByRole("dialog", { name: "Add rule" })).findByRole("button", { name: "Choose Rider" }));
    const rule = await screen.findByRole("dialog", { name: "Rule for Rider" });
    await user.selectOptions(within(rule).getByRole("combobox", { name: "Window kind" }), "Fixed size");
    await user.selectOptions(within(rule).getByRole("combobox", { name: "Workspace" }), "Chat");
    await user.click(within(rule).getByRole("radio", { name: /Tile in the Workspace layout/ }));
    expect(within(rule).getByText(/Nimble can’t tile a window that can’t be resized/)).toBeVisible();
    expect(within(rule).getByRole("button", { name: "Add rule" })).toBeDisabled();
    await user.click(within(rule).getByRole("radio", { name: /Float on its Workspace/ }));
    await user.click(within(rule).getByRole("button", { name: "Add rule" }));
    await waitFor(() => expect(fake.changes).toEqual([{
      label: "Rider", apps: [{ bundleId: "com.jetbrains.rider" }], rule: "floatOnWorkspace", kind: "fixed-size", workspace: "chat",
    }]));
  });

  it("starts afresh for another app after Back", async () => {
    const user = userEvent.setup();
    const chat = { id: "chat", name: "Chat", color: null, displays: [], enter: [], leave: [], keys: [], benches: [], commands: [] };
    const fake = backend({ workspaces: [chat] });
    const from = { appName: "Rider", title: "Plugin Settings", kind: "dialog" as const, placedBy: ["[[tiling.rules]] rule 1: floats it"] };
    render(<HostContext.Provider value={{ platform: "macos", wayland: false }}><WorkspacesPage start={{ kind: "rules", from }} request={1} /></HostContext.Provider>);
    const first = await screen.findByRole("dialog", { name: "Rule for Rider" });
    await user.selectOptions(within(first).getByRole("combobox", { name: "Workspace" }), "Chat");
    await user.click(within(first).getByRole("radio", { name: /Float on its Workspace/ }));
    await user.click(within(first).getByRole("button", { name: "Back" }));
    const picker = await screen.findByRole("dialog", { name: "Add rule" });
    expect(within(picker).queryByText(/Rider window/)).not.toBeInTheDocument();
    await user.click(await within(picker).findByRole("button", { name: /GarageBand/ }));
    const rule = await screen.findByRole("dialog", { name: "Rule for GarageBand" });
    expect(within(rule).queryByRole("region", { name: "What placed this window" })).not.toBeInTheDocument();
    expect(within(rule).getByRole("textbox", { name: "Window title" })).toHaveValue("");
    expect(within(rule).getByRole("combobox", { name: "Window kind" })).toHaveValue("");
    expect(within(rule).getByRole("combobox", { name: "Workspace" })).toHaveValue("");
    expect(within(rule).getByRole("button", { name: "Add rule" })).toBeDisabled();
    expect(fake.changes).toEqual([]);
  });

  it("turns off where and how big for an excluded app, and saves none of it", async () => {
    const user = userEvent.setup();
    const chat = { id: "chat", name: "Chat", color: null, displays: [], enter: [], leave: [], keys: [], benches: [], commands: [] };
    const fake = backend({ workspaces: [chat] });
    await openRules(user);
    await user.click(await screen.findByRole("button", { name: "Add rule" }));
    await user.click(await within(await screen.findByRole("dialog", { name: "Add rule" })).findByRole("button", { name: "Choose Rider" }));
    const rule = await screen.findByRole("dialog", { name: "Rule for Rider" });
    await user.selectOptions(within(rule).getByRole("combobox", { name: "Workspace" }), "Chat");
    await user.click(within(rule).getByRole("radio", { name: /Exclude from management/ }));
    expect(within(rule).getByRole("combobox", { name: "Workspace" })).toBeDisabled();
    expect(within(rule).getByText("Nimble never moves or sizes an excluded window.")).toBeVisible();
    await user.click(within(rule).getByRole("button", { name: "Add rule" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(fake.changes).toEqual([{ label: "Rider", apps: [{ bundleId: "com.jetbrains.rider" }], rule: "excludeFromManagement" }]);
  });

  it("opens Add rule from the focused window, saying what placed it", async () => {
    const user = userEvent.setup();
    const fake = backend();
    const from = { appName: "Rider", title: "Plugin Settings", kind: "dialog" as const, placedBy: ["[[tiling.rules]] rule 1: floats it"] };
    render(<HostContext.Provider value={{ platform: "macos", wayland: false }}><WorkspacesPage start={{ kind: "rules", from }} request={1} /></HostContext.Provider>);
    const rule = await screen.findByRole("dialog", { name: "Rule for Rider" });
    expect(within(rule).getByRole("textbox", { name: "Window title" })).toHaveValue("Plugin Settings");
    expect(within(rule).getByRole("combobox", { name: "Window kind" })).toHaveValue("dialog");
    expect(within(within(rule).getByRole("region", { name: "What placed this window" })).getByRole("listitem")).toHaveTextContent("[[tiling.rules]] rule 1: floats it");
    await user.click(within(rule).getByRole("radio", { name: /Float on its Workspace/ }));
    await user.click(within(rule).getByRole("button", { name: "Add rule" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(fake.changes).toEqual([{
      label: "Rider", apps: [{ bundleId: "com.jetbrains.rider" }], rule: "floatOnWorkspace", title: "Plugin Settings", kind: "dialog",
    }]);
  });

  it("fills Window title from the window used last", async () => {
    const user = userEvent.setup();
    const fake = backend();
    await openRules(user);
    await user.click(await screen.findByRole("button", { name: "Add rule" }));
    await user.click(await within(await screen.findByRole("dialog", { name: "Add rule" })).findByRole("button", { name: "Choose Rider" }));
    const rule = await screen.findByRole("dialog", { name: "Rule for Rider" });
    await user.click(await within(rule).findByRole("button", { name: "Use the title of the Rider window you used last: “Settings”" }));
    expect(within(rule).getByRole("textbox", { name: "Window title" })).toHaveValue("Settings");
    await user.click(within(rule).getByRole("radio", { name: /Float on its Workspace/ }));
    await user.click(within(rule).getByRole("button", { name: "Add rule" }));
    await waitFor(() => expect(fake.changes).toEqual([{
      label: "Rider", apps: [{ bundleId: "com.jetbrains.rider" }], rule: "floatOnWorkspace", title: "Settings",
    }]));
    expect(screen.getByText(/^Rider windows titled Settings: Floats\./)).toBeInTheDocument();
  });

  it("searches installed apps with the keyboard and shows the rule each already has", async () => {
    const user = userEvent.setup();
    const fake = backend({ exclude: [{ bundleId: "com.grabit.app" }], last: null });
    await openRules(user);
    await user.click(await screen.findByRole("button", { name: "Add rule" }));
    const dialog = await screen.findByRole("dialog", { name: "Add rule" });
    expect(within(dialog).queryByText(/The app you used last/)).not.toBeInTheDocument();
    const search = within(dialog).getByRole("searchbox", { name: "Search installed apps" });
    await replaceText(user, search, "ga");
    expect(await within(dialog).findByRole("button", { name: /GarageBand/ })).toHaveTextContent("No rule");
    await replaceText(user, search, "grabbit");
    expect(within(dialog).getByText("No installed app matches “grabbit”. Check the spelling, or enter its ID by hand.")).toBeInTheDocument();
    await replaceText(user, search, "g");
    expect(within(dialog).getByRole("button", { name: /Grab-it/ })).toHaveTextContent("Excluded");
    await user.keyboard("{ArrowDown}{ArrowDown}");
    expect(search).toHaveFocus();
    expect(search).toHaveAttribute("aria-activedescendant", within(dialog).getByRole("button", { name: /GarageBand/ }).id);
    await user.keyboard("{Enter}");
    const rule = await screen.findByRole("dialog", { name: "Rule for GarageBand" });
    await user.click(within(rule).getByRole("radio", { name: /Exclude from management/ }));
    await user.click(within(rule).getByRole("button", { name: "Add rule" }));
    await waitFor(() => expect(fake.changes).toHaveLength(1));
    expect(fake.changes[0]).toEqual({ label: "GarageBand", apps: [{ bundleId: "com.apple.garageband10" }], rule: "excludeFromManagement" });
  });

  it("opens an existing rule to change instead of adding a duplicate, then moves Rider from Float to Exclude", async () => {
    const user = userEvent.setup();
    const fake = backend({ float: [{ bundleId: "com.jetbrains.rider" }] });
    await openRules(user);
    await user.click(await screen.findByRole("button", { name: "Add rule" }));
    await user.click(await screen.findByRole("button", { name: "Choose Rider" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(screen.getByText("Rider already has a rule: Floats. Change it here.")).toBeInTheDocument();
    const editor = screen.getByRole("group", { name: "Rule for Rider" });
    await waitFor(() => expect(within(editor).getByRole("radio", { name: /Float on its Workspace/ })).toHaveFocus());
    expect(within(editor).getAllByRole("radio")).toHaveLength(3);
    expect(screen.getByRole("button", { name: "Save" })).toBeDisabled();
    await user.click(within(editor).getByRole("radio", { name: /Exclude from management/ }));
    await user.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(ruleButton("Rider")).toHaveTextContent("Excluded"));
    expect(fake.changes).toEqual([{ label: "Rider", apps: [{ bundleId: "com.jetbrains.rider" }], rule: "excludeFromManagement" }]);
    await waitFor(() => expect(ruleButton("Rider")).toHaveFocus());
    expect(screen.getByRole("radio", { name: "Floats 0" })).toBeInTheDocument();
  });

  it("adds a duplicate ID by hand as the existing rule, and both Grab-it IDs to one row", async () => {
    const user = userEvent.setup();
    const fake = backend({ float: [{ bundleId: "com.jetbrains.rider" }] });
    await openRules(user);
    await user.click(await screen.findByRole("button", { name: "Add rule" }));
    await user.click(screen.getByRole("button", { name: "Can’t find it? Enter its bundle ID or name" }));
    await replaceText(user, screen.getByRole("textbox", { name: "ID or name" }), "com.jetbrains.rider");
    expect(screen.getByRole("combobox", { name: "Saved as" })).toHaveTextContent("Bundle ID");
    await user.click(screen.getByRole("button", { name: "Choose" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(screen.getByRole("group", { name: "Rule for Rider" })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(ruleButton("Rider")).toHaveFocus());

    await user.click(screen.getByRole("button", { name: "Add rule" }));
    await replaceText(user, await screen.findByRole("searchbox", { name: "Search installed apps" }), "grab");
    await user.click(await screen.findByRole("button", { name: /Grab-it/ }));
    const grabit = await screen.findByRole("dialog", { name: "Rule for Grab-it" });
    await user.click(within(grabit).getByRole("radio", { name: /Exclude/ }));
    await user.click(within(grabit).getByRole("button", { name: "Add rule" }));
    await waitFor(() => expect(ruleButton("Grab-it")).toHaveFocus());

    await user.click(ruleButton("Grab-it"));
    await replaceText(user, screen.getByRole("textbox", { name: "Add another ID to Grab-it, such as a helper app" }), "com.grabit.helper");
    await user.click(screen.getByRole("button", { name: "Add ID" }));
    await waitFor(() => expect(screen.getByText("com.grabit.app · com.grabit.helper")).toBeInTheDocument());
    expect(last(fake.changes)).toEqual({
      label: "Grab-it",
      apps: [{ bundleId: "com.grabit.app" }, { bundleId: "com.grabit.helper" }],
      rule: "excludeFromManagement",
    });
    expect(rows()).toHaveLength(2);

    await user.click(ruleButton("Grab-it"));
    const changes = fake.changes.length;
    await replaceText(user, screen.getByRole("textbox", { name: "Add another ID to Grab-it, such as a helper app" }), "com.grabit.app");
    await user.click(screen.getByRole("button", { name: "Add ID" }));
    expect(screen.getByText("com.grabit.app is already in this rule.")).toBeVisible();
    expect(fake.changes).toHaveLength(changes);
    await user.click(screen.getByRole("button", { name: "Remove com.grabit.helper from Grab-it" }));
    await waitFor(() => expect(screen.queryByText("com.grabit.app · com.grabit.helper")).not.toBeInTheDocument());
    expect(last(fake.changes)).toEqual({
      label: "Grab-it", apps: [{ bundleId: "com.grabit.app" }], rule: "excludeFromManagement", remove: [{ bundleId: "com.grabit.helper", label: "Grab-it" }],
    });
  });

  it("removes a rule with Use Workspace layout and moves focus to Add rule", async () => {
    const user = userEvent.setup();
    const fake = backend({ float: [{ bundleId: "com.jetbrains.rider" }] });
    await openRules(user);
    await waitFor(() => expect(rows()).toHaveLength(1));
    await user.click(ruleButton("Rider"));
    await user.click(screen.getByRole("radio", { name: /Use Workspace layout/ }));
    await user.click(screen.getByRole("button", { name: "Remove rule" }));
    expect(await screen.findByRole("heading", { name: "No app rules yet" })).toBeVisible();
    expect(fake.changes).toEqual([{ label: "Rider", apps: [{ bundleId: "com.jetbrains.rider" }], rule: "useWorkspaceLayout" }]);
    await waitFor(() => expect(screen.getByRole("button", { name: "Add rule" })).toHaveFocus());
    expect(screen.getByText("Removed the rule for Rider. It uses the Workspace layout.")).toBeInTheDocument();
  });

  it("follows changes made outside Nimble and shows a refused save", async () => {
    const user = userEvent.setup();
    const fake = backend({ float: [{ bundleId: "com.jetbrains.rider" }] });
    await openRules(user);
    await waitFor(() => expect(rows()).toHaveLength(1));
    fake.external({ exclude: [{ bundleId: "us.zoom.xos" }] });
    await act(() => emit(CONFIG_CHANGED_EVENT, { revision: "outside" }));
    await waitFor(() => expect(rows()).toHaveLength(2));
    fake.fail("The configuration changed outside Nimble. Reload it before saving.");
    await user.click(ruleButton("Rider"));
    await user.click(screen.getByRole("radio", { name: /Exclude from management/ }));
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByText(/changed outside Nimble/)).toBeInTheDocument();
    expect(within(screen.getByRole("heading", { name: "App rules" }).closest("header")!).getByText("Changes not saved.")).toBeVisible();
    expect(screen.getByRole("radio", { name: /Exclude from management/ })).toBeChecked();
  });

  it("does not report a rules read failure as an unsaved edit", async () => {
    const user = userEvent.setup();
    backend({ loadError: "Cannot read app rules" });
    await openRules(user);
    expect(await screen.findByText("Cannot read app rules")).toBeVisible();
    expect(within(screen.getByRole("heading", { name: "App rules" }).closest("header")!).getByText("Saved")).toBeVisible();
    expect(screen.queryByText("Changes not saved.")).not.toBeInTheDocument();
  });

  it("never shows an excluded parked app as released early", async () => {
    const user = userEvent.setup();
    const releasing: PendingExclusionRelease = { bundleId: "com.grabit.app", appName: "Grab-it", workspace: "Chat", state: "releasing" };
    const fake = backend({
      exclude: [{ bundleId: "com.grabit.app" }, { bundleId: "us.zoom.xos" }],
      pending: [releasing, { bundleId: "us.zoom.xos", appName: "zoom.us", workspace: "Chat", state: "blocked", reason: "The window is minimised." }],
      managing: true,
    });
    await openRules(user);
    expect(await screen.findByText(/1 parked window is coming back into view first\. Nimble still manages it until then\./)).toBeInTheDocument();
    const blocked = screen.getByRole("alert");
    expect(blocked).toHaveTextContent("Not released yet · A window didn’t come back from Chat. The window is minimised.");
    await user.click(within(blocked).getByRole("button", { name: "Try again" }));
    await waitFor(() => expect(fake.manages).toEqual(["retryRelease"]));
    await waitFor(() => expect(within(blocked).getByRole("button", { name: "Bring all windows back" })).toBeEnabled());
    await user.click(within(blocked).getByRole("button", { name: "Bring all windows back" }));
    await waitFor(() => expect(fake.manages).toEqual(["retryRelease", "recover"]));
  });

  it("keeps a blocked release on the page when a filter hides its rule", async () => {
    const user = userEvent.setup();
    backend({
      float: [{ bundleId: "com.jetbrains.rider" }],
      exclude: [{ bundleId: "us.zoom.xos" }],
      pending: [{ bundleId: "us.zoom.xos", appName: "zoom.us", workspace: "Chat", state: "blocked", reason: "The window is minimised." }],
      managing: true,
    });
    await openRules(user);
    await waitFor(() => expect(rows()).toHaveLength(2));
    expect(screen.getAllByRole("alert")).toHaveLength(1);
    await user.click(screen.getByRole("radio", { name: "Floats 1" }));
    expect(rows()).toEqual([expect.stringContaining("Rider")]);
    const blocked = screen.getByRole("alert");
    expect(blocked).toHaveTextContent("Not released yet · A window didn’t come back from Chat.");
    expect(within(blocked).getByRole("button", { name: "Try again" })).toBeInTheDocument();
  });

  it("locks editing and says why when tiling.toml can't be read, and lists rules that match nothing", async () => {
    const user = userEvent.setup();
    backend({
      float: [{ bundleId: "com.jetbrains.rider" }],
      problem: "tiling.toml has a problem on line 3. Nimble is using the rules from its last good copy.",
      problems: ["[[exclude]] rule 2: Each app rule needs an app identity."],
    });
    await openRules(user);
    expect(await screen.findByText(/Nimble is using the rules from its last good copy/)).toBeInTheDocument();
    expect(screen.getByText("An app rule matches nothing")).toBeInTheDocument();
    expect(screen.getByText("[[exclude]] rule 2: Each app rule needs an app identity.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Add rule" })).toBeDisabled();
    expect(ruleButton("Rider")).toBeDisabled();
    expect(within(screen.getByRole("heading", { name: "App rules" }).closest("header")!).getByText("Saving unavailable.")).toBeVisible();
  });

  it("changes or turns off the overlay app", async () => {
    const user = userEvent.setup();
    const fake = backend();
    await openRules(user);
    expect(await screen.findByText("OpenWhispr follows focus")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Change app" }));
    await replaceText(user, screen.getByRole("searchbox", { name: "Search apps" }), "garage");
    await user.click(await screen.findByRole("button", { name: /GarageBand/ }));
    await waitFor(() => expect(fake.edits).toEqual([{ kind: "overlay", app: "com.apple.garageband10" }]));
    expect(await screen.findByText("GarageBand follows focus")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Change app" })).toHaveFocus();
    await user.click(screen.getByRole("button", { name: "Turn off" }));
    expect(await screen.findByText("No overlay app")).toBeInTheDocument();
    expect(last(fake.edits)).toEqual({ kind: "overlay", app: "" });
    expect(screen.getByRole("button", { name: "Choose app" })).toHaveFocus();
  });

  it.each(["windows", "linux"] as const)("keeps macOS-only notes out of the rule choices on %s", async (platform) => {
    const user = userEvent.setup();
    backend({ platform, ...(platform === "windows" ? { float: [{ exe: "grab.exe" }] } : { float: [{ desktopId: "org.grab.Grab" }] }) });
    await openRules(user, platform);
    await user.click(await screen.findByRole("button", { name: /Change rule$/ }));
    expect(await screen.findByText("Skips automatic placement.")).toBeInTheDocument();
    expect(screen.queryByText(/On macOS, you can still send/)).toBeNull();
  });

  it.each([
    ["windows", "Or enter its executable or AUMID", "C:\\Tools\\Whispr.exe"],
    ["linux", "Or enter its desktop ID", "org.whispr.Whispr"],
  ] as const)("chooses the overlay app by its local ID on %s", async (platform, label, id) => {
    const user = userEvent.setup();
    const fake = backend({ platform });
    await openRules(user, platform);
    await user.click(await screen.findByRole("button", { name: "Change app" }));
    expect(screen.getByRole("searchbox", { name: "Search apps" })).toBeVisible();
    await replaceText(user, screen.getByRole("textbox", { name: label }), id);
    await user.click(screen.getByRole("button", { name: "Use this app" }));
    await waitFor(() => expect(fake.edits).toEqual([{ kind: "overlay", app: id }]));
  });

  it("takes the quotes off an overlay app path copied from File Explorer", async () => {
    const user = userEvent.setup();
    const fake = backend({ platform: "windows" });
    await openRules(user, "windows");
    await user.click(await screen.findByRole("button", { name: "Change app" }));
    await user.click(screen.getByRole("textbox", { name: "Or enter its executable or AUMID" }));
    await user.paste("\"C:\\My Tools\\Whispr.exe\"");
    await user.click(screen.getByRole("button", { name: "Use this app" }));
    await waitFor(() => expect(fake.edits).toEqual([{ kind: "overlay", app: "C:\\My Tools\\Whispr.exe" }]));
  });

  it("names the overlay app chosen by its program on Windows", async () => {
    const user = userEvent.setup();
    backend({ platform: "windows", last: null, overlay: "c:/tools/whispr.exe", apps: [{ name: "Whispr", app: { kind: "exe", path: "C:\\Tools\\Whispr.exe" } }] });
    await openRules(user, "windows");
    expect(await screen.findByText("Whispr follows focus")).toBeInTheDocument();
  });

  it("lists the open windows of a program typed without its folder", async () => {
    const user = userEvent.setup();
    const rider = { ...OPEN[0], app: { kind: "exe" as const, path: "C:\\JetBrains\\rider64.exe" } };
    backend({ platform: "windows", last: null, apps: [], open: [rider] });
    await openRules(user, "windows");
    await user.click(await screen.findByRole("button", { name: "Add rule" }));
    const dialog = await screen.findByRole("dialog", { name: "Add rule" });
    await user.click(within(dialog).getByRole("button", { name: "Can’t find it? Enter its program or app ID" }));
    await replaceText(user, within(dialog).getByRole("textbox", { name: "ID or name" }), "Rider64.exe");
    await user.click(within(dialog).getByRole("button", { name: "Choose" }));
    const rule = await screen.findByRole("dialog", { name: /^Rule for/ });
    await user.type(within(rule).getByRole("textbox", { name: "Window title" }), "settings");
    expect(await within(rule).findByText("Matches 1 open window.")).toBeVisible();
  });

  it("lists the open windows of an app entered by its name", async () => {
    const user = userEvent.setup();
    backend({ last: null, apps: [] });
    await openRules(user);
    await user.click(await screen.findByRole("button", { name: "Add rule" }));
    const dialog = await screen.findByRole("dialog", { name: "Add rule" });
    await user.click(within(dialog).getByRole("button", { name: "Can’t find it? Enter its bundle ID or name" }));
    await replaceText(user, within(dialog).getByRole("textbox", { name: "ID or name" }), "rider");
    await user.click(within(dialog).getByRole("button", { name: "Choose" }));
    const rule = await screen.findByRole("dialog", { name: /^Rule for/ });
    await user.type(within(rule).getByRole("textbox", { name: "Window title" }), "settings");
    expect(await within(rule).findByText("Matches 2 open windows.")).toBeVisible();
  });

  it("chooses the overlay app typed by hand with Enter", async () => {
    const user = userEvent.setup();
    const fake = backend({ platform: "linux" });
    await openRules(user, "linux");
    await user.click(await screen.findByRole("button", { name: "Change app" }));
    await replaceText(user, screen.getByRole("textbox", { name: "Or enter its desktop ID" }), "org.whispr.Whispr");
    await user.keyboard("{Enter}");
    await waitFor(() => expect(fake.edits).toEqual([{ kind: "overlay", app: "org.whispr.Whispr" }]));
  });

  it("keeps the overlay app and ID you typed when they can't be saved", async () => {
    const user = userEvent.setup();
    const fake = backend({ platform: "macos", float: [{ bundleId: "com.jetbrains.rider" }] });
    await openRules(user);
    await waitFor(() => expect(rows()).toHaveLength(1));
    fake.fail("The disk is full");
    await user.click(await screen.findByRole("button", { name: "Change app" }));
    const app = screen.getByRole("textbox", { name: "Or enter its name or bundle ID" });
    await replaceText(user, app, "org.whispr.Whispr");
    await user.click(screen.getByRole("button", { name: "Use this app" }));
    expect(await screen.findByText(/The disk is full/)).toBeVisible();
    expect(app).toHaveValue("org.whispr.Whispr");
    expect(app).toBeVisible();

    await user.click(ruleButton("Rider"));
    const id = screen.getByRole("textbox", { name: "Add another ID to Rider, such as a helper app" });
    await replaceText(user, id, "com.jetbrains.helper");
    await user.click(screen.getByRole("button", { name: "Add ID" }));
    await waitFor(() => expect(screen.getByRole("button", { name: "Add ID" })).toBeEnabled());
    expect(id).toHaveValue("com.jetbrains.helper");
    expect(fake.changes).toEqual([]);
  });

  it("queues rule saves with the other setup saves, so the next save builds on the new rules", async () => {
    const user = userEvent.setup();
    const fake = backend({ float: [{ bundleId: "com.jetbrains.rider" }] });
    await openRules(user);
    await waitFor(() => expect(rows()).toHaveLength(1));
    await user.click(ruleButton("Rider"));
    await user.click(screen.getByRole("radio", { name: /Use Workspace layout/ }));
    await user.click(screen.getByRole("button", { name: "Remove rule" }));
    await user.click(screen.getByRole("button", { name: "Turn off" }));
    expect(await screen.findByText("No overlay app")).toBeInTheDocument();
    expect(fake.changes).toHaveLength(1);
    const edits = fake.calls.filter((call) => call.cmd === "live_workspace_request"
      && (call.payload as { request: { kind: string } }).request.kind === "edit");
    expect(edits).toEqual([{ cmd: "live_workspace_request", payload: { request: { kind: "edit", folder: "/test/nimble", basedOn: "r1+", edit: { kind: "overlay", app: "" } } } }]);
  });

  it("names IDs by hand the way each platform matches them", async () => {
    const user = userEvent.setup();
    const fake = backend({ last: null, platform: "linux" });
    await openRules(user, "linux");
    await user.click(await screen.findByRole("button", { name: "Add rule" }));
    await user.click(screen.getByRole("button", { name: "Can’t find it? Enter its desktop entry ID or window class" }));
    await replaceText(user, screen.getByRole("textbox", { name: "ID or name" }), "jetbrains-rider");
    expect(screen.getByRole("combobox", { name: "Saved as" })).toHaveTextContent("Window class");
    await user.click(screen.getByRole("button", { name: "Choose" }));
    const rule = await screen.findByRole("dialog", { name: "Rule for jetbrains-rider" });
    await user.click(within(rule).getByRole("radio", { name: /Float/ }));
    await user.click(within(rule).getByRole("button", { name: "Add rule" }));
    await waitFor(() => expect(fake.changes).toEqual([{ label: "jetbrains-rider", apps: [{ wmClass: "jetbrains-rider" }], rule: "floatOnWorkspace" }]));
    expect(await screen.findByText(/Rules match this computer’s desktop entry IDs or window classes\./)).toBeInTheDocument();
  });

  it("switches off a built-in group or one of its entries, and keeps the choice", async () => {
    const user = userEvent.setup();
    const fake = backend();
    await openRules(user);
    const section = await screen.findByRole("region", { name: "Excluded by default" });
    const toggle = (name: string) => within(section).getByRole("switch", { name });
    expect(within(section).getAllByRole("switch").every((item) => item.getAttribute("aria-checked") === "true")).toBe(true);
    await user.click(toggle("Raycast in Launchers"));
    await waitFor(() => expect(toggle("Raycast in Launchers")).not.toBeChecked());
    expect(toggle("Launchers")).toBeChecked();
    expect(toggle("Alfred in Launchers")).toBeChecked();
    expect(screen.getByText("Raycast: no longer excluded by default.")).toBeInTheDocument();
    await user.click(toggle("Launchers"));
    await waitFor(() => expect(toggle("Launchers")).not.toBeChecked());
    expect(toggle("Alfred in Launchers")).toBeDisabled();
    expect(toggle("Alfred in Launchers")).not.toBeChecked();
    await user.click(toggle("Launchers"));
    await waitFor(() => expect(toggle("Alfred in Launchers")).toBeChecked());
    expect(toggle("Raycast in Launchers")).not.toBeChecked();
    expect(fake.switches).toEqual([
      { id: "launchers.raycast", on: false },
      { id: "launchers", on: false },
      { id: "launchers", on: true },
    ]);
  });

  it("explains a group and reports a switch that could not be saved", async () => {
    const user = userEvent.setup();
    const fake = backend();
    await openRules(user);
    const fixed = await screen.findByRole("switch", { name: "Fixed-size windows" });
    expect(fixed).toHaveAccessibleDescription("Windows with a title bar that can’t be resized.");
    fake.fail("The file changed outside Nimble.");
    await user.click(fixed);
    expect(await screen.findByRole("alert")).toHaveTextContent("The file changed outside Nimble.");
    expect(fixed).toBeChecked();
  });

  it("switches Return reopened apps to their Workspace off and on again", async () => {
    const user = userEvent.setup();
    const fake = backend();
    await openRules(user);
    const reopen = await screen.findByRole("switch", { name: "Return reopened apps to their Workspace" });
    expect(reopen).toBeChecked();
    expect(reopen).toHaveAccessibleDescription(/opens its window on the Workspace its last window closed on/);
    await user.click(reopen);
    await waitFor(() => expect(reopen).not.toBeChecked());
    expect(screen.getByText("Reopened apps open on the Workspace you are on.")).toBeInTheDocument();
    await user.click(reopen);
    await waitFor(() => expect(reopen).toBeChecked());
    expect(fake.reopened).toEqual([false, true]);
  });

  it("locks Return reopened apps to their Workspace while the configuration is broken", async () => {
    const user = userEvent.setup();
    backend({ problem: "The file is broken." });
    await openRules(user);
    expect(await screen.findByRole("switch", { name: "Return reopened apps to their Workspace" })).toBeDisabled();
  });

  it("locks the built-in exclusions while the configuration is broken", async () => {
    const user = userEvent.setup();
    backend({ problem: "The file is broken." });
    await openRules(user);
    expect(await screen.findByRole("switch", { name: "Launchers" })).toBeDisabled();
  });
});

describe("focus in Add rule", () => {
  it("stays in the dialog after choosing an app, so Escape still closes it", async () => {
    const user = userEvent.setup();
    backend({ last: null });
    await openRules(user);
    await user.click(screen.getByRole("button", { name: "Add rule" }));
    await user.click(await screen.findByRole("button", { name: /Calculator/ }));
    const rule = await screen.findByRole("dialog", { name: /Rule for Calculator/ });
    await waitFor(() => expect(rule).toContainElement(document.activeElement as HTMLElement));
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});
