import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { choose } from "../test/choose";
import { expect, it, vi } from "vitest";
import { resetSettings } from "../runtime/settingStore";
import { mockCommands as mockTypedCommands, type CommandHandlers } from "../test/mockCommands";
import BarPage from "./BarPage";
import { DisplayBarCard } from "./DisplayCards";
import { SaveStatus } from "./PageParts";
import { useBarSettings } from "./useBarSettings";
import type { Page } from "./page";
import type { BarPresetSummary, BarSettingsRequest, BarSettingsStatus, PresetBar } from "../bar/api";
import { ToastProvider } from "../app/toasts";
import { HostContext } from "../app/platform";

type OldStatus = Omit<Partial<BarSettingsStatus>, "displays"> & { displays: Partial<BarSettingsStatus["displays"][number]>[] };
type OldHandlers = Omit<CommandHandlers, "bar_settings"> & { bar_settings?: (request: BarSettingsRequest) => OldStatus | Promise<OldStatus> };
const mockCommands = (handlers: OldHandlers) => mockTypedCommands(handlers as CommandHandlers);

const workspaces = { numbers: [1, 2], current: 1 };

function Harness({ onOpen }: { onOpen: (page: Page) => void }) {
  const bar = useBarSettings(true, "");
  return <>
    <BarPage bar={bar} saveStatus={<SaveStatus state="saved" />} notched readings={["frontApp", "workspaces", "clock"]} workspaces={workspaces} />
    {(bar.status?.displays ?? []).map((display) => <DisplayBarCard key={display.id} display={display} bar={bar} workspaces={workspaces} flash={0} onOpen={onOpen} />)}
  </>;
}

const page = (onOpen: (page: Page) => void = () => {}) => <ToastProvider><Harness onOpen={onOpen} /></ToastProvider>;

/** Opens a preset's own page from the preset list, then one of its sections. */
async function openPreset(user: ReturnType<typeof userEvent.setup>, name: string, section?: string) {
  // Custom presets open from Your presets; a built-in one opens with View preset on the display that shows it.
  await screen.findByRole("heading", { name: "Workspace bar" });
  await waitFor(() => expect(screen.queryByRole("button", { name: `Edit ${name}` }) ?? screen.queryByRole("button", { name: "View preset" })).not.toBeNull());
  await user.click(screen.queryByRole("button", { name: `Edit ${name}` }) ?? screen.getByRole("button", { name: "View preset" }));
  if (section) await user.click(screen.getByRole("button", { name: section }));
}

it("reads the macOS preference and persists the Workspace bar switch", async () => {
  const user = userEvent.setup();
  let enabled = false;
  let menuBarAutoHide = false;
  const calls = mockCommands({
    bar_settings: (request) => {
      enabled = request.enabled ?? enabled;
      return { enabled, menuBarAutoHide, displays: [] };
    },
  });
  render(page());
  const setting = screen.getByRole("switch", { name: "Show the Workspace bar" });
  expect(setting).toBeDisabled();
  const link = await screen.findByRole("button", { name: "Open System Settings" });
  expect(setting).not.toBeDisabled();
  expect(setting).not.toBeChecked();

  await user.click(link);
  expect(calls).toContainEqual({ cmd: "bar_settings", payload: { openMenuBarSettings: true } });
  menuBarAutoHide = true;
  await act(() => { fireEvent(window, new Event("focus")); });
  expect(link).not.toBeInTheDocument();

  await user.click(setting);
  await waitFor(() => expect(setting).toBeChecked());
  expect(calls).toContainEqual({ cmd: "bar_settings", payload: { enabled: true } });
});

it("shows each display's bar preset and leaves its capsules to the preset", async () => {
  const user = userEvent.setup();
  const onOpen = vi.fn();
  const displays = [
    { id: "built-in", name: "Built-in Display", notched: true, layout: "auto" as const, widgets: [], showing: "notch" },
    { id: "external", name: "Studio Display", notched: false, layout: "auto" as const, widgets: [], preset: "left-rail", showing: "left-rail" },
  ];
  const barPresets = [
    { id: "notch", name: "Notch", builtIn: true },
    { id: "left-rail", name: "Left rail", builtIn: true },
  ];
  mockCommands({ bar_settings: () => ({ enabled: true, menuBarAutoHide: true, displays, barPresets }) });
  render(page(onOpen));
  expect(await screen.findByText(/on this display/)).toHaveTextContent("Uses Left rail on this display.");
  expect(screen.getByText(/from its display rule/)).toHaveTextContent("Uses Notch, from its display rule.");
  expect(screen.queryByRole("combobox", { name: /Bar layout on/ })).toBeNull();
  expect(screen.queryByRole("list", { name: /Readings on/ })).toBeNull();
  await user.click(screen.getAllByRole("button", { name: "Open Workspace bar" })[0]);
  expect(onOpen).toHaveBeenCalledWith({ kind: "bar" });
});

it("keeps quick changes made before the first one is saved, and writes them one at a time", async () => {
  const user = userEvent.setup();
  const displays = [{ id: "built-in", name: "Built-in Display", notched: true, layout: "auto" as const, widgets: [] as { id: string; enabled: boolean }[] }];
  let layoutNotice = { enabled: true, style: "drop" as "drop" | "bar" | "all", stayMs: 1200 };
  const open: (() => void)[] = [];
  let writing = 0;
  let most = 0;
  mockCommands({ bar_settings: async (request) => {
    if (request.display || request.layoutNotice) {
      writing += 1;
      most = Math.max(most, writing);
      await new Promise<void>((resolve) => open.push(resolve));
      writing -= 1;
    }
    layoutNotice = request.layoutNotice ?? layoutNotice;
    return { enabled: true, menuBarAutoHide: true, displays, layoutNotice, barPresets: [{ id: "studio", name: "Studio", builtIn: false }] };
  } });
  render(page());
  await openPreset(user, "Studio", "Motion");
  await user.click(await screen.findByRole("radio", { name: "All layouts" }));
  fireEvent.change(screen.getByRole("slider", { name: "Stays for" }), { target: { value: "1800" } });
  for (let write = 0; write < 2; write += 1) {
    await waitFor(() => expect(open).toHaveLength(write + 1));
    await act(async () => open[write]());
  }
  expect(most).toBe(1);
  expect(layoutNotice).toEqual({ enabled: true, style: "all", stayMs: 1800 });
});

it("turns layout changes off and on, and picks their style and how long they stay", async () => {
  const user = userEvent.setup();
  let layoutNotice = { enabled: true, style: "drop" as "drop" | "bar" | "all", stayMs: 1200 };
  const calls = mockCommands({ bar_settings: (request) => {
    layoutNotice = request.layoutNotice ?? layoutNotice;
    return { enabled: true, menuBarAutoHide: true, displays: [], layoutNotice, barPresets: [{ id: "studio", name: "Studio", builtIn: false }] };
  } });
  render(page());
  await openPreset(user, "Studio", "Motion");
  await user.click(await screen.findByRole("radio", { name: "All layouts" }));
  await waitFor(() => expect(calls).toContainEqual({ cmd: "bar_settings", payload: { layoutNotice: { enabled: true, style: "all", stayMs: 1200 } } }));
  expect(screen.getByText(/^Tiles, Accordion, Scrolling and Zones drop/)).toBeInTheDocument();
  const stays = screen.getByRole("slider", { name: "Stays for" });
  expect(stays).toHaveValue("1200");
  const before = calls.length;
  for (const value of ["1400", "1600", "2500"]) fireEvent.change(stays, { target: { value } });
  await waitFor(() => expect(layoutNotice.stayMs).toBe(2500));
  expect(calls.slice(before).filter((call) => JSON.stringify(call.payload).includes("stayMs"))).toHaveLength(1);
  await user.click(screen.getByRole("switch", { name: "Show layout changes" }));
  await waitFor(() => expect(screen.queryByRole("radiogroup", { name: "Style" })).toBeNull());
});

it("adds and removes integrations as accounts and saves the check interval", async () => {
  const user = userEvent.setup();
  resetSettings({ aiUsage: { refreshCommand: "old --write", display: "byProvider" } });
  const calls = mockCommands({
    bar_settings: () => ({ enabled: true, menuBarAutoHide: true, displays: [], barPresets: [{ id: "studio", name: "Studio", builtIn: false }] }),
    runtime_request: () => ({ revision: "r1" }),
  });
  render(page());
  await openPreset(user, "Studio");
  await user.click(screen.getByRole("button", { name: "AI usage" }));
  const interval = await screen.findByRole("combobox", { name: "Check interval" });
  const saved = (accounts: unknown[], intervalMinutes: number) => ({
    cmd: "runtime_request",
    payload: { request: { kind: "setSetting", key: "aiUsage", value: { accounts, intervalMinutes, display: "byProvider" } } },
  });
  expect(interval).toHaveTextContent("5 minutes");
  expect(within(screen.getByRole("list", { name: "Tracked accounts" })).queryAllByRole("listitem")).toHaveLength(0);

  await user.click(screen.getByRole("button", { name: "Add account" }));
  const menu = screen.getByRole("dialog", { name: "Add account" });
  expect(within(menu).getAllByRole("button").map((button) => button.textContent))
    .toEqual(["", "Claude", "Codex", "GitHub Copilot", "Antigravity"]);
  await user.click(within(menu).getByRole("button", { name: "GitHub Copilot" }));
  const copilot = { id: "copilot", provider: "copilot" };
  await waitFor(() => expect(calls).toContainEqual(saved([copilot], 5)));
  await choose(user, interval, "1 minute");
  await waitFor(() => expect(calls).toContainEqual(saved([copilot], 1)));

  await user.click(screen.getByRole("button", { name: "Configure GitHub Copilot" }));
  await user.click(within(screen.getByRole("dialog", { name: /GitHub Copilot/ })).getByRole("button", { name: "Remove" }));
  await waitFor(() => expect(calls).toContainEqual(saved([], 1)));
  expect(screen.getByText("Stopped tracking GitHub Copilot. Its sign-in in GitHub CLI is untouched.")).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Undo" }));
  await waitFor(() => expect(calls.filter((call) => JSON.stringify(call) === JSON.stringify(saved([copilot], 1)))).toHaveLength(2));
});

it("offers By provider by default and keeps old provider selections as accounts", async () => {
  const user = userEvent.setup();
  resetSettings({ aiUsage: { providers: ["codex"], intervalMinutes: 15 } });
  const calls = mockCommands({
    bar_settings: () => ({ enabled: true, menuBarAutoHide: true, displays: [], barPresets: [{ id: "studio", name: "Studio", builtIn: false }] }),
    runtime_request: () => ({ revision: "r1" }),
  });
  render(page());
  await openPreset(user, "Studio");
  await user.click(screen.getByRole("button", { name: "AI usage" }));
  const group = await screen.findByRole("radiogroup", { name: "AI usage display" });
  expect(within(group).getByRole("radio", { name: "By provider" })).toHaveAttribute("aria-checked", "true");
  expect(screen.getByText("Each account’s mark and its lowest remaining balance.")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Configure Codex" })).toBeInTheDocument();
  const codex = [{ id: "codex", provider: "codex" }];

  await user.click(within(group).getByRole("radio", { name: "Lowest balance" }));
  await waitFor(() => expect(calls).toContainEqual({
    cmd: "runtime_request",
    payload: { request: { kind: "setSetting", key: "aiUsage", value: { accounts: codex, intervalMinutes: 15, display: "lowest" } } },
  }));
  expect(within(group).getByRole("radio", { name: "Lowest balance" })).toHaveAttribute("aria-checked", "true");

  await user.click(within(group).getByRole("radio", { name: "By provider" }));
  await waitFor(() => expect(calls).toContainEqual({
    cmd: "runtime_request",
    payload: { request: { kind: "setSetting", key: "aiUsage", value: { accounts: codex, intervalMinutes: 15, display: "byProvider" } } },
  }));
});

it("leaves out the macOS menu bar on X11", async () => {
  const displays = [{ id: "DP-1", name: "DP-1", notched: false, layout: "auto" as const, widgets: [] }];
  mockCommands({
    bar_settings: () => ({ enabled: true, menuBarAutoHide: false, displays }),
  });
  render(
    <HostContext.Provider value={{ platform: "linux", wayland: false, bar: { showsBar: true, reservesSpace: true, notch: false, menuBar: false } }}>
      {page()}
    </HostContext.Provider>,
  );
  expect(await screen.findByRole("button", { name: "Open Workspace bar" })).toBeVisible();
  expect(screen.queryByRole("button", { name: "Open System Settings" })).toBeNull();
});

it("leaves out the macOS menu bar on Wayland", async () => {
  const displays = [{ id: "DP-1", name: "DP-1", notched: false, layout: "auto" as const, widgets: [] }];
  mockCommands({
    bar_settings: () => ({ enabled: true, menuBarAutoHide: false, displays }),
  });
  render(
    <HostContext.Provider value={{ platform: "linux", wayland: true, bar: { showsBar: true, reservesSpace: true, notch: false, menuBar: false } }}>
      {page()}
    </HostContext.Provider>,
  );
  expect(await screen.findByRole("button", { name: "Open Workspace bar" })).toBeVisible();
  expect(screen.queryByRole("button", { name: "Open System Settings" })).toBeNull();
});

it("lists only your presets outside the editor and names each preset file Nimble skipped", async () => {
  mockCommands({
    bar_settings: () => ({
      enabled: true, menuBarAutoHide: true, displays: [],
      barPresets: [{ id: "notch", name: "Notch", builtIn: true }, { id: "studio", name: "Studio", builtIn: false }],
      presetProblems: [{ file: "broken.toml", message: "expected a table" }],
    }),
  });
  render(page());
  const yours = await screen.findByRole("region", { name: "Your presets" });
  expect(within(yours).getAllByRole("listitem").map((item) => item.textContent)).toEqual(["Studio"]);
  expect(screen.queryByRole("button", { name: "Duplicate Notch" })).not.toBeInTheDocument();
  expect(screen.getByText(/Nimble skipped/).closest("p")).toHaveTextContent("Nimble skipped presets/broken.toml: expected a table");
});

it("changes the preset a kind of display uses", async () => {
  const user = userEvent.setup();
  let rules = { notched: "notch", builtin: "floating-bar", external: "outer-rail", ultrawide: "islands" };
  mockCommands({
    bar_settings: (request) => {
      rules = (request.rules as typeof rules | undefined) ?? rules;
      return {
        enabled: true, menuBarAutoHide: true, displays: [], rules,
        barPresets: [{ id: "outer-rail", name: "Outer rail", builtIn: true }, { id: "islands", name: "Islands", builtIn: true }],
      };
    },
  });
  render(page());
  const external = await screen.findByRole("combobox", { name: "Preset for External" });
  expect(external).toHaveTextContent("Outer rail");
  await choose(user, external, "Islands");
  await waitFor(() => expect(rules.external).toBe("islands"));
  expect(rules.ultrawide).toBe("islands");
  expect(screen.getByRole("combobox", { name: "Preset for External" })).toHaveTextContent("Islands");
});

it("searches the capsules and says how many presets use each and which reach the network", async () => {
  const user = userEvent.setup();
  mockCommands({
    bar_settings: () => ({
      enabled: true, menuBarAutoHide: true, displays: [{ id: "d", name: "Display", notched: false, layout: "auto", widgets: [], showing: "notch" }],
      barPresets: [
        { id: "notch", name: "Notch", builtIn: true, capsules: ["frontApp", "aiUsage", "workspaces"] },
        { id: "strip", name: "Strip", builtIn: true, capsules: ["workspaces", "clock"] },
      ],
    }),
  });
  render(page());
  await openPreset(user, "Notch");
  const list = await screen.findByRole("list", { name: "Capsules" });
  const row = (name: string) => within(list).getByText(name).closest("li")!;
  expect(row("Workspaces")).toHaveTextContent("In 2 presets");
  expect(row("AI usage")).toHaveTextContent("Uses the network");
  expect(row("AI usage")).toHaveTextContent("In 1 preset");
  expect(row("Battery")).toHaveTextContent("In 0 presets");
  await user.type(screen.getByRole("searchbox", { name: "Search capsules" }), "clo");
  expect(within(list).getAllByRole("listitem").map((item) => item.firstChild?.textContent)).toEqual(["Clock"]);
});

it("groups the capsules by category and filters them to those in use or one category", async () => {
  const user = userEvent.setup();
  mockCommands({
    bar_settings: () => ({
      enabled: true, menuBarAutoHide: true, displays: [{ id: "d", name: "Display", notched: false, layout: "auto", widgets: [], showing: "strip" }],
      barPresets: [{ id: "strip", name: "Strip", builtIn: true, capsules: ["workspaces", "clock"] }],
    }),
  });
  render(page());
  await openPreset(user, "Strip");
  const list = await screen.findByRole("list", { name: "Capsules" });
  const names = () => within(list).queryAllByRole("listitem").map((item) => item.firstChild?.firstChild?.textContent);
  expect(within(list).getByText("System")).toBeInTheDocument();
  expect(names()).toEqual(expect.arrayContaining(["Focus", "Network"]));
  await choose(user, screen.getByRole("combobox", { name: "Show capsules" }), "In use");
  expect(names()).toEqual(["Workspaces", "Clock"]);
  await choose(user, screen.getByRole("combobox", { name: "Show capsules" }), "Work");
  expect(names()).toEqual(["AI usage"]);
});

it("shows only the capsules a preset overrides, and names those presets", async () => {
  const user = userEvent.setup();
  mockCommands({
    bar_settings: () => ({
      enabled: true, menuBarAutoHide: true, displays: [],
      barPresets: [
        { id: "studio", name: "Studio", builtIn: false, capsules: ["aiUsage", "clock"], overridden: ["aiUsage"] },
        { id: "strip", name: "Strip", builtIn: true, capsules: ["clock"] },
      ],
    }),
  });
  render(page());
  await openPreset(user, "Studio");
  const list = await screen.findByRole("list", { name: "Capsules" });
  await choose(user, screen.getByRole("combobox", { name: "Show capsules" }), "Overridden only");
  const items = within(list).getAllByRole("listitem");
  expect(items).toHaveLength(1);
  expect(items[0]).toHaveTextContent("AI usage");
  expect(items[0]).toHaveTextContent("Overridden in Studio");
});

it("duplicates any preset and renames or deletes only custom ones", async () => {
  const user = userEvent.setup();
  const changes: unknown[] = [];
  mockCommands({
    bar_settings: (request) => {
      if (request.presetFile) changes.push(request.presetFile);
      return {
        enabled: true, menuBarAutoHide: true, displays: [{ id: "d", name: "Display", notched: false, layout: "auto", widgets: [], showing: "notch" }],
        barPresets: [{ id: "notch", name: "Notch", builtIn: true }, { id: "studio", name: "Studio", builtIn: false }],
      };
    },
  });
  render(page());
  await openPreset(user, "Notch");
  expect(screen.queryByRole("button", { name: "Rename Notch" })).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Delete Notch" })).not.toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Duplicate to edit" }));
  await user.click(screen.getByRole("button", { name: "Back to displays" }));
  await openPreset(user, "Studio");
  await user.click(screen.getByRole("button", { name: "Rename Studio" }));
  const name = screen.getByRole("textbox", { name: "New name for Studio" });
  await user.clear(name);
  await user.type(name, "Desk{Enter}");
  await user.click(screen.getByRole("button", { name: "Delete Studio" }));
  await waitFor(() => expect(changes).toEqual([
    { action: "duplicate", id: "notch" },
    { action: "rename", id: "studio", name: "Desk" },
    { action: "delete", id: "studio" },
  ]));
});

it("resets a custom preset's capsule, or all its capsules, to the shared settings", async () => {
  const user = userEvent.setup();
  const changes: unknown[] = [];
  mockCommands({
    bar_settings: (request) => {
      if (request.presetFile) changes.push(request.presetFile);
      return {
        enabled: true, menuBarAutoHide: true, displays: [],
        barPresets: [{ id: "studio", name: "Studio", builtIn: false, capsules: ["aiUsage"], overridden: ["aiUsage"] }],
      };
    },
  });
  render(page());
  await openPreset(user, "Studio");
  await user.click(await screen.findByRole("button", { name: "Reset all capsules in Studio to shared" }));
  await user.click(await screen.findByRole("button", { name: "Reset AI usage in Studio to shared" }));
  await waitFor(() => expect(changes).toEqual([
    { action: "resetCapsule", id: "studio" },
    { action: "resetCapsule", id: "studio", capsule: "aiUsage" },
  ]));
});

it("changes AI usage settings for every preset or over them for the open custom preset", async () => {
  const user = userEvent.setup();
  const requests: unknown[] = [];
  mockCommands({
    bar_settings: (request) => {
      if (request.shared || request.presetFile) requests.push(request.shared ?? request.presetFile);
      return {
        enabled: true, menuBarAutoHide: true, displays: [], shared: { aiUsage: { intervalMinutes: 10 } },
        barPresets: [{ id: "notch", name: "Notch", builtIn: true }, { id: "studio", name: "Studio", builtIn: false }],
      };
    },
  });
  render(page());
  await openPreset(user, "Studio");
  await user.click(screen.getByRole("button", { name: "AI usage" }));
  const settings = await screen.findByRole("group", { name: "AI usage settings" });
  expect(within(settings).getByRole("button", { name: "This preset" })).toHaveAttribute("aria-pressed", "true");
  expect(within(settings).getByRole("combobox", { name: "AI usage check interval" })).toHaveTextContent("10 min");
  expect(within(settings).getAllByText("Using shared")).toHaveLength(2);
  await choose(user, within(settings).getByRole("combobox", { name: "AI usage check interval" }), "2 min");
  await user.click(within(settings).getByRole("button", { name: "Shared defaults" }));
  expect(within(settings).getByText("Changes apply to every preset that uses these defaults.")).toBeInTheDocument();
  await choose(user, within(settings).getByRole("combobox", { name: "AI usage display" }), "Lowest balance");
  await waitFor(() => expect(requests).toEqual([
    { action: "setCapsule", id: "studio", capsule: "aiUsage", settings: { intervalMinutes: 2 } },
    { capsule: "aiUsage", settings: { display: "lowest" } },
  ]));
});

it("gives each capsule its own Display option for the preset or for every preset", async () => {
  const user = userEvent.setup();
  const requests: unknown[] = [];
  mockCommands({
    bar_settings: (request) => {
      if (request.shared || request.presetFile) requests.push(request.shared ?? request.presetFile);
      return {
        enabled: true, menuBarAutoHide: true, displays: [], shared: { clock: { format: "timeOnly" } },
        barPresets: [{ id: "notch", name: "Notch", builtIn: true }, { id: "studio", name: "Studio", builtIn: false }],
      };
    },
  });
  render(page());
  await openPreset(user, "Studio");
  await user.click(screen.getByRole("button", { name: "Clock" }));
  const settings = await screen.findByRole("group", { name: "Clock settings" });
  expect(within(settings).getByRole("combobox", { name: "Clock display" })).toHaveTextContent("Time only");
  expect(within(settings).getByText("Using shared")).toBeInTheDocument();
  await choose(user, within(settings).getByRole("combobox", { name: "Clock display" }), "Day and time");
  await user.click(screen.getByRole("button", { name: "Workspaces" }));
  const workspaces = await screen.findByRole("group", { name: "Workspaces settings" });
  await user.click(within(workspaces).getByRole("button", { name: "Shared defaults" }));
  await choose(user, within(workspaces).getByRole("combobox", { name: "Workspaces display" }), "Dots");
  await waitFor(() => expect(requests).toEqual([
    { action: "setCapsule", id: "studio", capsule: "clock", settings: { format: "dayAndTime" } },
    { capsule: "workspaces", settings: { format: "dots" } },
  ]));
});

it("marks the AI usage fields a preset overrides, resets one to shared and changes the accounts it shows", async () => {
  const user = userEvent.setup();
  const requests: unknown[] = [];
  resetSettings({ aiUsage: { accounts: [{ id: "work", provider: "claude", nickname: "Work" }, { id: "home", provider: "codex", nickname: "Home" }] } });
  mockCommands({
    bar_settings: (request) => {
      if (request.shared || request.presetFile) requests.push(request.shared ?? request.presetFile);
      return {
        enabled: true, menuBarAutoHide: true, displays: [{ id: "d", name: "Display", notched: false, layout: "auto", widgets: [], showing: "notch" }], shared: { aiUsage: { intervalMinutes: 10, display: "lowest" } },
        barPresets: [
          { id: "studio", name: "Studio", builtIn: false, overridden: ["aiUsage"], overrides: { aiUsage: { intervalMinutes: 1, accounts: ["work"] } } },
          { id: "notch", name: "Notch", builtIn: true },
        ],
      };
    },
  });
  render(page());
  await openPreset(user, "Studio");
  await user.click(screen.getByRole("button", { name: "AI usage" }));
  const settings = await screen.findByRole("group", { name: "AI usage settings" });
  const accounts = within(settings).getByRole("group", { name: "Accounts AI usage shows" });
  expect(within(settings).getByRole("combobox", { name: "AI usage check interval" })).toHaveTextContent("1 min");
  expect(within(settings).getByRole("combobox", { name: "AI usage display" })).toHaveTextContent("Lowest balance");
  expect(within(accounts).getByRole("checkbox", { name: /Home/ })).not.toBeChecked();
  expect(within(settings).getByText("Shared: 10 min", { exact: false }).closest("p")).toHaveTextContent("Overridden · Shared: 10 min");
  expect(within(settings).getAllByText("Overridden")).toHaveLength(2);
  await user.click(within(accounts).getByRole("checkbox", { name: /Home/ }));
  await user.click(within(settings).getAllByRole("button", { name: "Reset to shared" })[0]);
  await user.click(within(settings).getByRole("button", { name: "Reset all AI usage settings in Studio" }));
  await user.click(screen.getByRole("button", { name: "Back to displays" }));
  await openPreset(user, "Notch");
  await user.click(screen.getByRole("button", { name: "AI usage" }));
  const locked = await screen.findByRole("group", { name: "AI usage settings" });
  expect(within(locked).getByRole("button", { name: "Shared defaults" })).toHaveAttribute("aria-pressed", "true");
  await user.click(within(locked).getByRole("button", { name: "This preset" }));
  expect(within(locked).getByRole("combobox", { name: "AI usage check interval" })).toBeDisabled();
  await waitFor(() => expect(requests).toEqual([
    { action: "setCapsule", id: "studio", capsule: "aiUsage", settings: { accounts: ["work", "home"] } },
    { action: "resetCapsule", id: "studio", capsule: "aiUsage", field: "intervalMinutes" },
    { action: "resetCapsule", id: "studio", capsule: "aiUsage" },
  ]));
});

it("moves a capsule to another bar, adds a bar and keeps built-in presets read-only", async () => {
  const user = userEvent.setup();
  const requests: unknown[] = [];
  let bars: PresetBar[] = [{ edge: "left", length: "full", start: ["workspaces"], centre: ["frontApp"], end: ["clock"] }];
  mockCommands({
    bar_settings: (request) => {
      const file = request.presetFile as { action: string; bars: typeof bars } | undefined;
      if (file) {
        requests.push(file);
        if (file.action === "setBars") bars = file.bars;
      }
      return {
        enabled: true, menuBarAutoHide: true, displays: [],
        barPresets: [{ id: "outer-rail", name: "Outer rail", builtIn: true, bars: [] }, { id: "studio", name: "Studio", builtIn: false, bars }],
      };
    },
  });
  render(page());
  await openPreset(user, "Studio");
  const editor = await screen.findByRole("group", { name: "Bars in Studio" });
  expect(within(within(editor).getByRole("list", { name: "Left bar · Bottom" })).getByText("Clock")).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Bar" }));
  await waitFor(() => expect(within(editor).getByRole("region", { name: "Top bar" })).toBeInTheDocument());
  await user.click(within(editor).getByRole("button", { name: "Clock" }));
  await choose(user, screen.getByRole("combobox", { name: "Move Clock to" }), "Top bar · Right");
  await waitFor(() => expect(within(within(editor).getByRole("list", { name: "Top bar · Right" })).getByText("Clock")).toBeInTheDocument());
  await user.click(within(editor).getByRole("button", { name: "Front app" }));
  await choose(user, screen.getByRole("combobox", { name: "Move Front app to" }), "Remove from preset");
  await user.click(within(editor).getByRole("button", { name: "Add a capsule to the Left bar" }));
  const catalogue = screen.getByRole("dialog", { name: "Capsules" });
  expect(within(catalogue).getByRole("searchbox", { name: "Search capsules" })).toHaveFocus();
  await user.click(within(catalogue).getByRole("switch", { name: "Show Battery in Studio" }));
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("dialog", { name: "Capsules" })).not.toBeInTheDocument();
  await waitFor(() => expect(requests).toHaveLength(4));
  expect(requests[requests.length - 1]).toEqual({ action: "setBars", id: "studio", bars: [
    { edge: "left", length: "full", start: ["workspaces"], centre: [], end: ["battery"] },
    { edge: "top", length: "floating", start: [], centre: [], end: ["clock"] },
  ] });
  expect(within(editor).getByRole("combobox", { name: "Edge of bar 2" })).toHaveTextContent("Top");
});

it("keeps Outer side away from Left and Right bars, which it could land on", async () => {
  const user = userEvent.setup();
  let bars: PresetBar[] = [{ edge: "outer", length: "full", start: ["workspaces"] }];
  mockCommands({
    bar_settings: (request) => {
      const file = request.presetFile as { action: string; bars: typeof bars } | undefined;
      if (file?.action === "setBars") bars = file.bars;
      return { enabled: true, menuBarAutoHide: true, displays: [], barPresets: [{ id: "studio", name: "Studio", builtIn: false, bars }] };
    },
  });
  render(page());
  await openPreset(user, "Studio");
  const editor = await screen.findByRole("group", { name: "Bars in Studio" });
  await user.click(screen.getByRole("button", { name: "Bar" }));
  await user.click(screen.getByRole("button", { name: "Bar" }));
  await waitFor(() => expect(within(editor).getByRole("region", { name: "Bottom bar" })).toBeInTheDocument());
  expect(screen.getByRole("button", { name: "Bar" })).toBeDisabled();
  const edge = within(editor).getByRole("combobox", { name: "Edge of bar 2" });
  await user.click(edge);
  const list = document.getElementById(edge.getAttribute("aria-controls") ?? "");
  if (!list) throw new Error("The dropdown did not open its list");
  expect(within(list).getAllByRole("option").map((option) => option.textContent)).toEqual(["Top"]);
});

it("asks to duplicate a built-in preset before editing it", async () => {
  mockCommands({
    bar_settings: () => ({ enabled: true, menuBarAutoHide: true, displays: [{ id: "d", name: "Display", notched: false, layout: "auto", widgets: [], showing: "notch" }], barPresets: [{ id: "notch", name: "Notch", builtIn: true, bars: [{ edge: "top", length: "floating" }] }] }),
  });
  const user = userEvent.setup();
  render(page());
  await openPreset(user, "Notch");
  expect(screen.getByRole("heading", { name: "Notch" })).toBeInTheDocument();
  expect(screen.getByText("Read-only")).toBeInTheDocument();
  expect(screen.getByText(/Duplicate this preset to change its settings/)).toBeInTheDocument();
  expect(screen.getByRole("combobox", { name: "Edge of bar 1" })).toBeDisabled();
  expect(screen.getByRole("button", { name: "Duplicate to edit" })).toBeEnabled();
});

it("changes a custom preset's glass and motion", async () => {
  const user = userEvent.setup();
  const requests: unknown[] = [];
  mockCommands({
    bar_settings: (request) => {
      if (request.presetFile) requests.push(request.presetFile);
      return {
        enabled: true, menuBarAutoHide: true, displays: [],
        barPresets: [{ id: "studio", name: "Studio", builtIn: false, bars: [{ edge: "top", length: "floating" }], style: { blur: 3200, speed: 150 } }],
      };
    },
  });
  render(page());
  await openPreset(user, "Studio", "Motion");
  const speed = screen.getByLabelText("Speed");
  expect(speed).toHaveValue("1.5");
  fireEvent.change(speed, { target: { value: "0.5" } });
  await waitFor(() => expect(requests).toEqual([expect.objectContaining({ action: "setStyle", id: "studio", style: expect.objectContaining({ speed: 50, blur: 3200 }) })]));
});

it("drags a capsule into another zone", async () => {
  const requests: unknown[] = [];
  mockCommands({
    bar_settings: (request) => {
      if (request.presetFile) requests.push(request.presetFile);
      return {
        enabled: true, menuBarAutoHide: true, displays: [],
        barPresets: [{ id: "studio", name: "Studio", builtIn: false, bars: [{ edge: "top", length: "floating", start: ["clock"], centre: [], end: [] }] }],
      };
    },
  });
  render(page());
  await openPreset(userEvent.setup(), "Studio");
  const editor = await screen.findByRole("group", { name: "Bars in Studio" });
  const data = new Map<string, string>();
  const dataTransfer = { setData: (type: string, value: string) => data.set(type, value), getData: (type: string) => data.get(type) ?? "",
    get types() { return [...data.keys()]; }, effectAllowed: "" };
  fireEvent.dragStart(within(editor).getByText("Clock").closest("li")!, { dataTransfer });
  const right = within(editor).getByRole("list", { name: "Top bar · Right" });
  fireEvent.dragOver(right, { dataTransfer });
  fireEvent.drop(right, { dataTransfer });
  await waitFor(() => expect(requests).toEqual([{ action: "setBars", id: "studio", bars: [{ edge: "top", length: "floating", start: [], centre: [], end: ["clock"] }] }]));
});

const OFFICE = [
  { id: "left", name: "Left 27″", notched: false, layout: "auto" as const, widgets: [], showing: "outer-rail", kind: "external" as const, sides: ["left"],
    area: { x: 0, y: 1440, width: 2560, height: 1440 } },
  { id: "right", name: "Right 27″", notched: false, layout: "auto" as const, widgets: [], showing: "outer-rail", kind: "external" as const, sides: ["right"],
    area: { x: 2560, y: 1440, width: 2560, height: 1440 } },
  { id: "wide", name: "Ultrawide 34″", notched: false, layout: "auto" as const, widgets: [], showing: "islands", kind: "ultrawide" as const, main: true, sides: ["top"],
    area: { x: 840, y: 0, width: 3440, height: 1440 } },
];
const OFFICE_PRESETS: BarPresetSummary[] = [
  { id: "outer-rail", name: "Outer rail", builtIn: true, bars: [{ edge: "outer", length: "full" }] },
  { id: "islands", name: "Islands", builtIn: true, bars: [{ edge: "top", length: "islands", start: ["workspaces"], centre: ["clock"], end: ["cpu"] }] },
  { id: "left-rail", name: "Left rail", builtIn: true, bars: [{ edge: "left", length: "full" }] },
  { id: "floating-bar", name: "Floating bar", builtIn: true, bars: [{ edge: "top", length: "floating" }] },
];
const OFFICE_RULES = { notched: "notch", builtin: "floating-bar", external: "outer-rail", ultrawide: "islands" };

it("draws the displays where they sit, selects the main one, and says why each shows its preset", async () => {
  const user = userEvent.setup();
  const calls = mockCommands({ bar_settings: () => ({ enabled: true, menuBarAutoHide: true, displays: OFFICE, kept: ["macbook"], keptDisplays: [{ id: "macbook", name: "MacBook Pro", builtIn: true }, { id: "dell", name: "Dell U2720Q" }], barPresets: OFFICE_PRESETS, rules: OFFICE_RULES }) });
  render(page());
  const overview = await screen.findByRole("region", { name: "Displays" });
  expect(overview).toHaveTextContent("MacBook Pro · Closed");
  const usedBefore = screen.getByRole("region", { name: "Used before" });
  expect(within(usedBefore).getAllByRole("listitem").map((item) => item.querySelector(".ws-muted")?.textContent)).toEqual(["MacBook Pro", "Dell U2720Q"]);
  expect(within(usedBefore).getByText("MacBook Pro").parentElement).toHaveTextContent("Closed");
  expect(within(usedBefore).getAllByText("Closed")).toHaveLength(1);
  const wide = within(overview).getByRole("button", { name: "Ultrawide 34″, main: Islands" });
  expect(wide).toHaveAttribute("aria-pressed", "true");
  expect(wide).toHaveTextContent("Ultrawide rule");
  expect(wide.style.top).toBe("0%");
  const left = within(overview).getByRole("button", { name: "Left 27″: Outer rail" });
  expect(left).toHaveTextContent("Outer side · left here");
  expect(left.querySelector(".wb")).toHaveAttribute("data-side", "left");
  expect(wide.querySelectorAll(".wb[data-length=\"islands\"] .wb-pill")).toHaveLength(3);
  expect(screen.getByRole("heading", { name: "Ultrawide 34″" })).toBeInTheDocument();
  expect(screen.getByText("21:9")).toBeInTheDocument();
  await user.click(left);
  expect(left).toHaveAttribute("aria-pressed", "true");
  expect(screen.getByRole("heading", { name: "Left 27″" })).toBeInTheDocument();
  expect(screen.getByText("Follows rule")).toBeInTheDocument();
  expect(screen.getByText("16:9")).toBeInTheDocument();
  const used = screen.getByRole("region", { name: "Used before" });
  const macbook = within(used).getByRole("combobox", { name: "Preset for MacBook Pro" });
  expect(macbook).toHaveTextContent("Follow rule");
  await choose(user, macbook, "Islands");
  await waitFor(() => expect(calls).toContainEqual({ cmd: "bar_settings", payload: { display: { id: "macbook", preset: "islands" } } }));
});

it("names a new preset from the page header", async () => {
  const user = userEvent.setup();
  const calls = mockCommands({ bar_settings: () => ({ enabled: true, menuBarAutoHide: true, displays: OFFICE, barPresets: OFFICE_PRESETS, rules: OFFICE_RULES }) });
  render(page());
  await user.click(await screen.findByRole("button", { name: "New preset" }));
  const dialog = screen.getByRole("dialog", { name: "New preset" });
  expect(within(dialog).getByRole("button", { name: "Create" })).toBeDisabled();
  await user.type(within(dialog).getByRole("textbox", { name: "Preset name" }), "Studio desk{Enter}");
  await waitFor(() => expect(calls).toContainEqual({ cmd: "bar_settings", payload: { presetFile: { action: "duplicate", id: "floating-bar", name: "Studio desk" } } }));
  expect(screen.queryByRole("dialog", { name: "New preset" })).not.toBeInTheDocument();
});

it("tries a preset on one display or every display, then uses it for every display of that kind", async () => {
  const user = userEvent.setup();
  const requests: unknown[] = [];
  mockCommands({ bar_settings: (request) => {
    if (request.display || request.rules) requests.push(request);
    return { enabled: true, menuBarAutoHide: true, displays: OFFICE, barPresets: OFFICE_PRESETS, rules: OFFICE_RULES };
  } });
  render(page());
  const overview = await screen.findByRole("region", { name: "Displays" });
  await user.click(within(overview).getByRole("button", { name: "Left 27″: Outer rail" }));
  await user.click(within(screen.getByRole("group", { name: "Try a preset" })).getByRole("button", { name: /Floating bar/ }));
  expect(overview).toHaveTextContent("Preview only · Floating bar");
  expect(within(overview).getByRole("button", { name: "Left 27″: Floating bar" })).toHaveTextContent("Preview only");
  expect(within(overview).getByRole("button", { name: "Right 27″: Outer rail" })).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Try on every display" }));
  expect(within(overview).getByRole("button", { name: "Right 27″: Floating bar" })).toBeInTheDocument();
  expect(requests).toEqual([]);
  await user.click(screen.getByRole("button", { name: "Use preset" }));
  const scope = screen.getByRole("dialog", { name: "Use Floating bar on…" });
  await user.click(within(scope).getByRole("button", { name: /Every external display/ }));
  await waitFor(() => expect(requests).toEqual([{ rules: { ...OFFICE_RULES, external: "floating-bar" } }]));
});

it("sets an override for only this display and follows the rule again", async () => {
  const user = userEvent.setup();
  const requests: unknown[] = [];
  let preset: string | undefined;
  mockCommands({ bar_settings: (request) => {
    const display = request.display as { id: string; preset?: string } | undefined;
    if (display) { requests.push(display); preset = display.preset || undefined; }
    return { enabled: true, menuBarAutoHide: true, barPresets: OFFICE_PRESETS, rules: OFFICE_RULES,
      displays: [{ ...OFFICE[2], preset, showing: preset ?? "islands" }] };
  } });
  render(page());
  await user.click(await screen.findByRole("button", { name: "Choose preset for Ultrawide 34″" }));
  const picker = screen.getByRole("dialog", { name: "Choose a preset" });
  expect(within(picker).getByRole("button", { name: "Islands" })).toHaveAttribute("aria-pressed", "true");
  expect(within(picker).getByRole("button", { name: "Left rail" })).toHaveTextContent("Stack Workspaces down the left edge.");
  await user.click(within(picker).getByRole("button", { name: "Left rail" }));
  await user.click(within(screen.getByRole("dialog", { name: "Use Left rail on…" })).getByRole("button", { name: /Only this display/ }));
  await waitFor(() => expect(screen.getByText("Override")).toBeInTheDocument());
  expect(screen.getByText("Only this display · Rule uses Islands")).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Follow rule" }));
  await waitFor(() => expect(requests).toEqual([{ id: "wide", preset: "left-rail" }, { id: "wide", preset: "" }]));
});

it("says why a display falls back to another preset", async () => {
  mockCommands({
    bar_settings: () => ({
      enabled: true, menuBarAutoHide: true,
      displays: [{ id: "dp", name: "DP-1", notched: false, layout: "auto", widgets: [], showing: "floating-bar",
        fallback: "This desktop can only show a floating bar at the top, so this display uses Floating bar." }],
      barPresets: [{ id: "floating-bar", name: "Floating bar", builtIn: true }],
    }),
  });
  render(page());
  expect((await screen.findByText(/can only show a floating bar/)).closest("p")).toHaveAttribute("role", "status");
});

it("opens the selected display's preset as its own page, read-only when built in", async () => {
  const user = userEvent.setup();
  const calls = mockCommands({ bar_settings: () => ({ enabled: true, menuBarAutoHide: true, displays: OFFICE, barPresets: OFFICE_PRESETS, rules: OFFICE_RULES }) });
  render(page());
  await user.click(await screen.findByRole("button", { name: "View preset" }));
  expect(screen.getByRole("heading", { name: "Islands" })).toBeInTheDocument();
  expect(screen.getByRole("group", { name: "Preset sections" })).toBeInTheDocument();
  expect(screen.getByRole("region", { name: "Capsule list" })).toBeInTheDocument();
  expect(screen.getByRole("complementary", { name: "Capsule settings" })).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Duplicate to edit" }));
  await waitFor(() => expect(calls).toContainEqual({ cmd: "bar_settings", payload: { presetFile: { action: "duplicate", id: "islands" } } }));
  await user.click(screen.getByRole("button", { name: "Done" }));
  expect(await screen.findByRole("button", { name: "Duplicate to edit" })).toBeInTheDocument();
});

it("treats an old layout that gives the rule's preset as following the rule", async () => {
  mockCommands({ bar_settings: () => ({ enabled: true, menuBarAutoHide: true, barPresets: OFFICE_PRESETS, rules: OFFICE_RULES,
    displays: [{ ...OFFICE[2], layout: "centre-wing", showing: "islands" }] }) });
  render(page());
  const details = await screen.findByRole("region", { name: "Ultrawide 34″" });
  expect(within(details).getByText("Follows rule")).toBeInTheDocument();
  expect(within(details).queryByRole("button", { name: "Follow rule" })).toBeNull();
});

it("clears a display's old layout when a preset becomes the rule for every display of its kind", async () => {
  const user = userEvent.setup();
  const requests: unknown[] = [];
  mockCommands({ bar_settings: (request) => {
    if (request.display || request.rules) requests.push(request.display ?? request.rules);
    return { enabled: true, menuBarAutoHide: true, barPresets: OFFICE_PRESETS, rules: OFFICE_RULES,
      displays: [{ ...OFFICE[2], layout: "rail-left", showing: "left-rail" }] };
  } });
  render(page());
  await user.click(await screen.findByRole("button", { name: "Choose preset for Ultrawide 34″" }));
  await user.click(within(screen.getByRole("dialog", { name: "Choose a preset" })).getByRole("button", { name: "Islands" }));
  await user.click(within(screen.getByRole("dialog", { name: "Use Islands on…" })).getByRole("button", { name: /Every ultrawide display/ }));
  expect(requests).toContainEqual({ id: OFFICE[2].id, preset: "" });
});

it("ends a tried preset with Escape, a second click or another display", async () => {
  const user = userEvent.setup();
  mockCommands({ bar_settings: () => ({ enabled: true, menuBarAutoHide: true, displays: OFFICE, barPresets: OFFICE_PRESETS, rules: OFFICE_RULES }) });
  render(page());
  const overview = await screen.findByRole("region", { name: "Displays" });
  const tile = () => within(screen.getByRole("group", { name: "Try a preset" })).getByRole("button", { name: /Floating bar/ });
  await user.click(tile());
  expect(within(overview).getAllByText("Preview only").length).toBeGreaterThan(0);
  await user.click(screen.getByRole("button", { name: "Use preset" }));
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("dialog", { name: /Use Floating bar on/ })).toBeNull();
  expect(within(overview).getAllByText("Preview only").length).toBeGreaterThan(0);
  await user.keyboard("{Escape}");
  expect(within(overview).queryByText("Preview only")).toBeNull();
  await user.click(tile());
  await user.click(tile());
  expect(within(overview).queryByText("Preview only")).toBeNull();
  await user.click(tile());
  await user.click(within(overview).getByRole("button", { name: /^Left 27″/ }));
  expect(within(overview).queryByText("Preview only")).toBeNull();
});

it("makes one copy when Duplicate to edit is clicked twice", async () => {
  const user = userEvent.setup();
  let finish = () => {};
  const copies: unknown[] = [];
  mockCommands({ bar_settings: async (request) => {
    if (request.presetFile) {
      copies.push(request.presetFile);
      await new Promise<void>((resolve) => { finish = resolve; });
    }
    return { enabled: true, menuBarAutoHide: true, displays: OFFICE, barPresets: OFFICE_PRESETS, rules: OFFICE_RULES };
  } });
  render(page());
  const button = await screen.findByRole("button", { name: "Duplicate to edit" });
  await user.dblClick(button);
  await waitFor(() => expect(copies).toHaveLength(1));
  await act(async () => finish());
  expect(copies).toHaveLength(1);
});

it("changes a bar's thickness, gap and margin in its bar settings", async () => {
  const user = userEvent.setup();
  const requests: unknown[] = [];
  mockCommands({
    bar_settings: (request) => {
      if (request.presetFile) requests.push(request.presetFile);
      return { enabled: true, menuBarAutoHide: true, displays: [], barPresets: [{ id: "studio", name: "Studio", builtIn: false, bars: [{ edge: "outer", length: "floating" }] }] };
    },
  });
  render(page());
  await openPreset(user, "Studio");
  await user.click(screen.getByText(/^Bar settings · 44 px · 8 px to windows/));
  expect(screen.getByText("Use the fallback on a middle display, which has no outer side.")).toBeInTheDocument();
  fireEvent.change(screen.getByRole("slider", { name: "Thickness of bar 1" }), { target: { value: "50" } });
  await waitFor(() => expect(requests).toEqual([{ action: "setBars", id: "studio", bars: [{ edge: "outer", length: "floating", thickness: 50 }] }]));
});

/** A bar_settings fake whose Duplicate makes "<name> copy" and reports it as created. */
function duplicatingBackend(requests: unknown[] = []) {
  let presets: BarPresetSummary[] = [...OFFICE_PRESETS];
  return (request: BarSettingsRequest): OldStatus => {
    const file = request.presetFile as { action: string; id: string; name?: string } | undefined;
    let created: string | undefined;
    if (request.display || request.rules) requests.push(request);
    if (file?.action === "duplicate") {
      const from = presets.find((preset) => preset.id === file.id)!;
      const name = file.name ?? `${from.name} copy`;
      created = name.toLowerCase().replace(/ /g, "-");
      presets = [...presets, { ...from, id: created, name, builtIn: false }];
    }
    return { enabled: true, menuBarAutoHide: true, displays: OFFICE, barPresets: presets, rules: OFFICE_RULES, ...(created ? { created } : {}) };
  };
}

it("opens the copy in the editor after Duplicate to edit", async () => {
  const user = userEvent.setup();
  mockCommands({ bar_settings: duplicatingBackend() });
  render(page());
  await user.click(await screen.findByRole("button", { name: "View preset" }));
  await user.click(screen.getByRole("button", { name: "Duplicate to edit" }));
  expect(await screen.findByRole("heading", { name: "Islands copy" })).toBeInTheDocument();
  expect(screen.queryByText("Read-only")).not.toBeInTheDocument();
  expect(screen.getByRole("combobox", { name: "Edge of bar 1" })).toBeEnabled();
});

it("opens a new preset in the editor once it is named", async () => {
  const user = userEvent.setup();
  mockCommands({ bar_settings: duplicatingBackend() });
  render(page());
  await user.click(await screen.findByRole("button", { name: "New preset" }));
  await user.type(within(screen.getByRole("dialog", { name: "New preset" })).getByRole("textbox", { name: "Preset name" }), "Studio desk{Enter}");
  expect(await screen.findByRole("heading", { name: "Studio desk" })).toBeInTheDocument();
});

it("uses the open preset for every display of a kind or only the display it was opened for", async () => {
  const user = userEvent.setup();
  const requests: unknown[] = [];
  mockCommands({ bar_settings: duplicatingBackend(requests) });
  render(page());
  const overview = await screen.findByRole("region", { name: "Displays" });
  await user.click(within(overview).getByRole("button", { name: "Left 27″: Outer rail" }));
  await user.click(screen.getByRole("button", { name: "View preset" }));
  await user.click(screen.getByRole("button", { name: "Use preset" }));
  await user.click(within(screen.getByRole("dialog", { name: "Use Outer rail on…" })).getByRole("button", { name: /Only this display/ }));
  await user.click(screen.getByRole("button", { name: "Use preset" }));
  await user.click(within(screen.getByRole("dialog", { name: "Use Outer rail on…" })).getByRole("button", { name: /Every external display/ }));
  await waitFor(() => expect(requests).toEqual([
    { display: { id: "left", preset: "outer-rail" } },
    { rules: OFFICE_RULES },
  ]));
});

it("switches the selected capsule on and off, reorders it and names the presets that use it", async () => {
  const user = userEvent.setup();
  const requests: unknown[] = [];
  let bars: PresetBar[] = [{ edge: "top", length: "floating", start: ["workspaces", "clock"], end: [] }];
  mockCommands({
    bar_settings: (request) => {
      const file = request.presetFile as { action: string; bars: PresetBar[] } | undefined;
      if (file) { requests.push(file); if (file.action === "setBars") bars = file.bars; }
      return { enabled: true, menuBarAutoHide: true, displays: [], barPresets: [
        { id: "notch", name: "Notch", builtIn: true, capsules: ["clock"] },
        { id: "desk", name: "Desk", builtIn: false, capsules: ["clock"], overridden: ["clock"], overrides: { clock: { seconds: true } } },
        { id: "studio", name: "Studio", builtIn: false, bars, capsules: ["workspaces", "clock"] },
      ] };
    },
  });
  render(page());
  await openPreset(user, "Studio");
  const editor = await screen.findByRole("group", { name: "Bars in Studio" });
  await user.click(within(editor).getByRole("button", { name: "Clock" }));
  const inspector = screen.getByRole("complementary", { name: "Capsule settings" });
  const uses = within(inspector).getByRole("region", { name: "Presets using Clock" });
  expect(within(uses).getByRole("heading", { name: "In 3 presets" })).toBeInTheDocument();
  expect(within(uses).getAllByRole("listitem").map((item) => item.textContent)).toEqual(["NotchShared", "DeskOverrides · true", "StudioShared"]);
  expect(within(inspector).getByRole("button", { name: "Move Clock down" })).toBeDisabled();
  await user.click(within(inspector).getByRole("button", { name: "Move Clock up" }));
  await waitFor(() => expect(bars[0].start).toEqual(["clock", "workspaces"]));
  await user.click(within(inspector).getByRole("switch", { name: "Show Clock in Studio" }));
  await waitFor(() => expect(bars[0].start).toEqual(["workspaces"]));
  await user.click(within(inspector).getByRole("switch", { name: "Show Clock in Studio" }));
  await waitFor(() => expect(bars[0].end).toEqual(["clock"]));
  expect(requests).toHaveLength(3);
});

it("keeps the margin slider within the 1 to 24 pixels a preset saves", async () => {
  const user = userEvent.setup();
  mockCommands({ bar_settings: () => ({ enabled: true, menuBarAutoHide: true, displays: [], barPresets: [{ id: "studio", name: "Studio", builtIn: false, bars: [{ edge: "top", length: "floating", margin: 30 }] }] }) });
  render(page());
  await openPreset(user, "Studio");
  await user.click(screen.getByText(/^Bar settings/));
  const margin = screen.getByRole("slider", { name: "Margin of bar 1" });
  expect(margin).toHaveAttribute("min", "1");
  expect(margin).toHaveAttribute("max", "24");
  expect(margin).toHaveValue("24");
});

it("previews the open preset on a chosen display and renames it from the header", async () => {
  const user = userEvent.setup();
  const requests: unknown[] = [];
  mockCommands({ bar_settings: (request) => {
    if (request.presetFile) requests.push(request.presetFile);
    return { enabled: true, menuBarAutoHide: true, displays: OFFICE, rules: OFFICE_RULES,
      barPresets: [...OFFICE_PRESETS, { id: "desk", name: "Desk", builtIn: false, bars: [{ edge: "left", length: "full", start: ["workspaces"] }] }] };
  } });
  render(page());
  await openPreset(user, "Desk");
  const preview = screen.getByRole("region", { name: "Preview of Desk" });
  expect(within(preview).getByRole("combobox", { name: "Preview on" })).toHaveTextContent("Ultrawide 34″");
  expect(preview.querySelector(".wp-preview-screen .wb")).toHaveAttribute("data-side", "left");
  expect(within(screen.getByRole("complementary", { name: "Capsule settings" })).getByRole("heading", { name: "Workspaces" })).toBeInTheDocument();
  await user.click(within(preview).getByRole("button", { name: "Select Workspaces" }));
  expect(within(screen.getByRole("complementary", { name: "Capsule settings" })).getByRole("heading", { name: "Workspaces" })).toBeInTheDocument();
  expect(within(preview).getByRole("button", { name: "Select Workspaces" })).toHaveAttribute("aria-pressed", "true");
  await choose(user, within(preview).getByRole("combobox", { name: "Preview on" }), "Left 27″");
  expect(within(preview).getByText("16:9")).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Rename Desk" }));
  const name = screen.getByRole("textbox", { name: "New name for Desk" });
  await user.clear(name);
  await user.type(name, "Office{Enter}");
  await waitFor(() => expect(requests).toEqual([{ action: "rename", id: "desk", name: "Office" }]));
});

it("draws each bar at actual size beside the map and hides the tiled windows on request", async () => {
  const user = userEvent.setup();
  const presets: BarPresetSummary[] = [
    { id: "outer-rail", name: "Outer rail", builtIn: true, bars: [{ edge: "outer", length: "full", thickness: 40, start: ["workspaces"], end: ["clock"] }] },
    { id: "islands", name: "Islands", builtIn: true, bars: [{ edge: "top", length: "islands", start: ["frontApp"] }] },
  ];
  mockCommands({ bar_settings: () => ({ enabled: true, menuBarAutoHide: true, displays: OFFICE, barPresets: presets, rules: OFFICE_RULES }) });
  render(page());
  const overview = await screen.findByRole("region", { name: "Displays" });
  const left = within(overview).getByRole("group", { name: "Left bars at actual size" });
  expect(within(left).getByText("Left 27″ · Left")).toBeInTheDocument();
  expect((left.querySelector(".wp-closeup-strip") as HTMLElement).style.width).toBe("40px");
  expect(within(within(overview).getByRole("group", { name: "Right bars at actual size" })).getByText("Right 27″ · Right")).toBeInTheDocument();
  expect(within(within(overview).getByRole("group", { name: "Top and bottom bars at actual size" })).getByText("Ultrawide 34″ · Top")).toBeInTheDocument();
  expect(overview.querySelectorAll(".wp-screen-tiles")).toHaveLength(3);
  await user.click(within(overview).getByRole("switch", { name: "Show tiled windows" }));
  expect(overview.querySelectorAll(".wp-screen-tiles")).toHaveLength(0);
});
