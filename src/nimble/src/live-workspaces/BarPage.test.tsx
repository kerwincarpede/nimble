import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent, { type UserEvent } from "@testing-library/user-event";
import { choose } from "../test/choose";
import { replaceText } from "../test/replaceText";
import { expect, it, onTestFinished, vi } from "vitest";
import { resetSettings } from "../runtime/settingStore";
import { mockCommands } from "../test/mockCommands";
import BarPage from "./BarPage";
import { DisplayBarCard } from "./DisplayCards";
import { SaveStatus } from "./PageParts";
import { useBarSettings } from "./useBarSettings";
import type { Page } from "./page";
import type { PresetBar } from "../bar/api";
import { ToastProvider } from "../app/toasts";
import { HostContext } from "../app/platform";

const workspaces = { numbers: [1, 2], current: 1 };

function Harness({ onOpen }: { onOpen: (page: Page) => void }) {
  const bar = useBarSettings(true, "");
  return <>
    <BarPage bar={bar} saveStatus={<SaveStatus state="saved" />} notched readings={["frontApp", "workspaces", "clock"]} workspaces={workspaces} />
    {(bar.status?.displays ?? []).map((display) => <DisplayBarCard key={display.id} display={display} bar={bar} workspaces={workspaces} flash={0} onOpen={onOpen} />)}
  </>;
}

const page = (onOpen: (page: Page) => void = () => {}) => <ToastProvider><Harness onOpen={onOpen} /></ToastProvider>;
const editLook = async (user: UserEvent) => user.click(await screen.findByRole("button", { name: "Customise…" }));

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

it("saves each display's layout, readings and their order on its own", async () => {
  const user = userEvent.setup();
  const onOpen = vi.fn();
  const widgets = [{ id: "frontApp", enabled: true }, { id: "workspaces", enabled: true }, { id: "cpu", enabled: true }, { id: "memory", enabled: true },
    { id: "ai", enabled: false }, { id: "battery", enabled: true }, { id: "volume", enabled: true }, { id: "clock", enabled: true }];
  const displays = [
    { id: "built-in", name: "Built-in Display", notched: true, layout: "auto" as const, widgets },
    { id: "external", name: "Studio Display", notched: false, layout: "rail-left" as const, widgets },
  ];
  const calls = mockCommands({ bar_settings: () => ({ enabled: true, menuBarAutoHide: true, displays }) });
  render(page(onOpen));
  const layout = await screen.findByRole("combobox", { name: "Bar layout on Studio Display" });
  expect(layout).toHaveTextContent("Left rail");
  expect(screen.getByRole("combobox", { name: "Bar layout on Built-in Display" })).toHaveTextContent("Capsules");
  await choose(user, layout, "Centre wing");
  const sent = (display: object) => ({ cmd: "bar_settings", payload: { display: { id: "external", ...display } } });
  await waitFor(() => expect(calls).toContainEqual(sent({ layout: "centre-wing" })));

  await user.click(screen.getByRole("switch", { name: "Show Workspaces on Studio Display" }));
  await waitFor(() => expect(calls).toContainEqual(sent({ widgets: widgets.map((widget) => widget.id === "workspaces" ? { ...widget, enabled: false } : widget) })));
  expect(screen.getByRole("button", { name: "Move Front app earlier on Studio Display" })).toBeDisabled();
  expect(screen.getByRole("button", { name: "Move Workspaces later on Studio Display" })).toBeDisabled();
  expect(screen.getByRole("button", { name: "Move Memory later on Studio Display" })).toBeEnabled();
  const [frontApp, workspaces, cpu, memory, ai, battery, volume, clock] = widgets;
  await user.click(screen.getByRole("button", { name: "Move Front app later on Studio Display" }));
  await waitFor(() => expect(calls).toContainEqual(sent({ widgets: [ai, frontApp, workspaces, cpu, memory, battery, volume, clock] })));
  await user.click(screen.getByRole("button", { name: "Move Memory earlier on Studio Display" }));
  await waitFor(() => expect(calls).toContainEqual(sent({ widgets: [frontApp, ai, workspaces, memory, cpu, battery, volume, clock] })));

  const rows = within(screen.getByRole("list", { name: "Readings on Studio Display" })).getAllByRole("listitem");
  expect(rows.map((item) => item.textContent)).toEqual(["Front app", "AI usage", "Workspaces", "CPU", "Memory", "Battery", "Volume", "Clock"]);
  const dataTransfer = { effectAllowed: "", setData: vi.fn() };
  fireEvent.dragStart(rows[3], { dataTransfer });
  fireEvent.dragOver(rows[5], { dataTransfer });
  fireEvent.drop(rows[5], { dataTransfer });
  await waitFor(() => expect(calls).toContainEqual(sent({ widgets: [frontApp, ai, workspaces, memory, battery, cpu, volume, clock] })));
  const before = calls.length;
  fireEvent.dragStart(rows[0], { dataTransfer });
  fireEvent.dragOver(rows[4], { dataTransfer });
  fireEvent.drop(rows[4], { dataTransfer });
  await user.click(screen.getByRole("switch", { name: "Show Clock on Studio Display" }));
  await waitFor(() => expect(calls.slice(before).filter((call) => call.cmd === "bar_settings" && JSON.stringify(call.payload).includes("widgets"))).toHaveLength(1));

  expect(screen.queryByRole("region", { name: "Layout and readings" })).toBeNull();
});

it("keeps quick changes made before the first one is saved, and writes them one at a time", async () => {
  const user = userEvent.setup();
  let displays = [{ id: "built-in", name: "Built-in Display", notched: true, layout: "auto" as const, widgets: [] as { id: string; enabled: boolean }[] }];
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
    const { widgets } = request.display ?? {};
    if (widgets) displays = displays.map((display) => ({ ...display, widgets }));
    layoutNotice = request.layoutNotice ?? layoutNotice;
    return { enabled: true, menuBarAutoHide: true, displays, layoutNotice };
  } });
  render(page());
  await user.click(await screen.findByRole("switch", { name: "Show CPU on Built-in Display" }));
  await user.click(screen.getByRole("switch", { name: "Show Memory on Built-in Display" }));
  await user.click(screen.getByRole("radio", { name: "All layouts" }));
  fireEvent.change(screen.getByRole("slider", { name: "Stays for" }), { target: { value: "1800" } });
  expect(screen.getByRole("switch", { name: "Show CPU on Built-in Display" })).not.toBeChecked();
  for (let write = 0; write < 4; write += 1) {
    await waitFor(() => expect(open).toHaveLength(write + 1));
    await act(async () => open[write]());
  }
  expect(most).toBe(1);
  expect(displays[0].widgets.filter((widget) => !widget.enabled).map((widget) => widget.id)).toEqual(["cpu", "memory", "ai"]);
  expect(layoutNotice).toEqual({ enabled: true, style: "all", stayMs: 1800 });
  expect(screen.getByRole("switch", { name: "Show Memory on Built-in Display" })).not.toBeChecked();
});

it("turns layout changes off and on, and picks their style and how long they stay", async () => {
  const user = userEvent.setup();
  let layoutNotice = { enabled: true, style: "drop" as "drop" | "bar" | "all", stayMs: 1200 };
  const calls = mockCommands({ bar_settings: (request) => {
    layoutNotice = request.layoutNotice ?? layoutNotice;
    return { enabled: true, menuBarAutoHide: true, displays: [], layoutNotice };
  } });
  render(page());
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
    bar_settings: () => ({ enabled: true, menuBarAutoHide: true, displays: [] }),
    runtime_request: () => ({ revision: "r1" }),
  });
  render(page());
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
    bar_settings: () => ({ enabled: true, menuBarAutoHide: true, displays: [] }),
    runtime_request: () => ({ revision: "r1" }),
  });
  render(page());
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

it("keeps Default read-only and edits a user preset live", async () => {
  const user = userEvent.setup();
  const { storedPreset, DEFAULT_PRESET } = await import("../bar/preset");
  const values = storedPreset(DEFAULT_PRESET);
  let active = "Default";
  let presets = [{ name: "Default", readOnly: true, values }];
  const calls = mockCommands({
    bar_settings: (request) => {
      const change = request.preset;
      const saved = change?.save;
      if (saved) presets = [...presets.filter((entry) => entry.name !== saved.name), { name: saved.name, readOnly: false, values: saved.values }];
      if (change?.select) active = change.select;
      return { enabled: true, menuBarAutoHide: true, displays: [], preset: active, presets };
    },
  });
  render(page());
  await editLook(user);
  const height = await screen.findByRole("slider", { name: "Height" });
  expect(height).toBeDisabled();
  expect(within(screen.getByRole("radiogroup", { name: "Workspaces" })).getAllByRole("radio").map((radio) => radio.textContent))
    .toEqual(["At the notch", "Left if no notch", "Left"]);
  expect(within(screen.getByRole("radiogroup", { name: "Rail sits" })).getByRole("radio", { name: "Under the notch" })).toBeInTheDocument();
  const deleteButton = screen.getByRole("button", { name: "Delete" });
  expect(deleteButton).toHaveAttribute("aria-disabled", "true");
  expect(deleteButton).toHaveAccessibleDescription("Duplicate Default to change it.");
  await user.click(deleteButton);
  await user.click(screen.getByRole("button", { name: "Rename" }));
  expect(screen.queryByRole("textbox", { name: "Preset name" })).not.toBeInTheDocument();
  expect(calls.filter(({ cmd, payload }) => cmd === "bar_settings" && payload && "preset" in payload)).toEqual([]);

  await user.click(screen.getByRole("button", { name: "Duplicate" }));
  await waitFor(() => expect(screen.getByRole("combobox", { name: "Preset" })).toHaveTextContent(/^Default copy$/));
  expect(calls).toContainEqual({ cmd: "bar_settings", payload: { preset: { save: { name: "Default copy", values }, select: "Default copy" } } });

  const editable = screen.getByRole("slider", { name: "Height" });
  expect(editable).not.toBeDisabled();
  fireEvent.change(editable, { target: { value: "28" } });
  await waitFor(() => expect(calls).toContainEqual({ cmd: "bar_settings", payload: { preset: { save: { name: "Default copy", values: { ...values, capH: 2800 } } } } }));
  expect(screen.getByRole("slider", { name: "Height" }).nextElementSibling).toHaveTextContent("28 pt");
});

it("duplicates a look with a long name under a copy name that still fits", async () => {
  const user = userEvent.setup();
  const { storedPreset, DEFAULT_PRESET } = await import("../bar/preset");
  const values = storedPreset(DEFAULT_PRESET);
  const long = "Studio display with the notch tab at 9";
  expect(long.length).toBeLessThanOrEqual(40);
  let active = long;
  let presets = [{ name: "Default", readOnly: true, values }, { name: long, readOnly: false, values }];
  mockCommands({
    bar_settings: (request) => {
      const saved = request.preset?.save;
      if (saved) {
        if ([...saved.name].length > 40) throw "Use 40 characters or fewer.";
        presets = [...presets.filter((entry) => entry.name !== saved.name), { name: saved.name, readOnly: false, values: saved.values }];
      }
      if (request.preset?.select) active = request.preset.select;
      return { enabled: true, menuBarAutoHide: true, displays: [], preset: active, presets };
    },
  });
  render(page());
  await editLook(user);
  await screen.findByRole("slider", { name: "Height" });

  await user.click(screen.getByRole("button", { name: "Duplicate" }));
  await waitFor(() => expect(screen.getByRole("combobox", { name: "Preset" })).toHaveTextContent(/ copy$/));
  expect(presets.map((entry) => entry.name)).toHaveLength(3);
  expect(active).not.toBe(long);
  expect([...active].length).toBeLessThanOrEqual(40);
  expect(screen.queryByText("Use 40 characters or fewer.")).not.toBeInTheDocument();
});

it("renames a user preset once, cancels with Escape and deletes back to Default", async () => {
  const user = userEvent.setup();
  const { storedPreset, DEFAULT_PRESET } = await import("../bar/preset");
  const values = storedPreset(DEFAULT_PRESET);
  let active = "Night";
  let presets = [{ name: "Default", readOnly: true, values }, { name: "Night", readOnly: false, values }];
  const calls = mockCommands({
    bar_settings: (request) => {
      const change = request.preset;
      if (change?.rename) {
        const { from, to } = change.rename;
        presets = presets.map((entry) => entry.name === from ? { ...entry, name: to } : entry);
        if (active === from) active = to;
      }
      if (change?.delete) {
        presets = presets.filter((entry) => entry.name !== change.delete);
        if (active === change.delete) active = "Default";
      }
      return { enabled: true, menuBarAutoHide: true, displays: [], preset: active, presets };
    },
  });
  const presetCalls = () => calls.filter(({ cmd, payload }) => cmd === "bar_settings" && (payload as { preset?: unknown }).preset);
  render(page());
  await editLook(user);
  await waitFor(() => expect(screen.getByRole("combobox", { name: "Preset" })).toHaveTextContent(/^Night$/));

  await user.click(screen.getByRole("button", { name: "Rename" }));
  await replaceText(user, screen.getByRole("textbox", { name: "Preset name" }), "Late");
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("textbox", { name: "Preset name" })).not.toBeInTheDocument();
  expect(presetCalls()).toHaveLength(0);

  await user.click(screen.getByRole("button", { name: "Rename" }));
  const name = screen.getByRole("textbox", { name: "Preset name" });
  await replaceText(user, name, " Dusk ");
  await user.keyboard("{Enter}");
  await user.tab();
  await waitFor(() => expect(screen.getByRole("combobox", { name: "Preset" })).toHaveTextContent(/^Dusk$/));
  expect(presetCalls()).toEqual([{ cmd: "bar_settings", payload: { preset: { rename: { from: "Night", to: "Dusk" } } } }]);

  await user.click(screen.getByRole("button", { name: "Delete" }));
  await waitFor(() => expect(screen.getByRole("combobox", { name: "Preset" })).toHaveTextContent(/^Default(Read-only)?$/));
  expect(presetCalls()).toContainEqual({ cmd: "bar_settings", payload: { preset: { delete: "Dusk" } } });
  expect(screen.getByRole("button", { name: "Delete" })).toHaveAttribute("aria-disabled", "true");
  expect(screen.getByRole("button", { name: "Delete" })).toHaveFocus();
});

it("shows Default without re-rendering forever when the status lists no presets", async () => {
  const errors = vi.spyOn(console, "error").mockImplementation(() => {});
  mockCommands({ bar_settings: () => ({ enabled: true, menuBarAutoHide: true, displays: [] }) });
  render(page());
  await editLook(userEvent.setup());
  expect(await screen.findByRole("combobox", { name: "Preset" })).toHaveTextContent(/^Default(Read-only)?$/);
  expect(screen.getByRole("slider", { name: "Height" })).toHaveValue("32");
  await act(() => new Promise((resolve) => setTimeout(resolve, 50)));
  expect(errors.mock.calls.flat().join(" ")).not.toMatch(/Maximum update depth/);
  errors.mockRestore();
});

it("offers rails on X11, where the bar can sit on any edge, and leaves out the macOS menu bar", async () => {
  const displays = [{ id: "DP-1", name: "DP-1", notched: false, layout: "auto" as const, widgets: [] }];
  mockCommands({
    bar_settings: () => ({ enabled: true, menuBarAutoHide: false, displays }),
  });
  render(
    <HostContext.Provider value={{ platform: "linux", wayland: false, bar: { showsBar: true, reservesSpace: true, notch: false, menuBar: false } }}>
      {page()}
    </HostContext.Provider>,
  );
  const user = userEvent.setup();
  await user.click(await screen.findByRole("combobox", { name: "Bar layout on DP-1" }));
  const layouts = within(screen.getByRole("listbox", { name: "Bar layout on DP-1" }));
  expect(layouts.getByRole("option", { name: "Left rail" })).toBeVisible();
  expect(layouts.getByRole("option", { name: "Right rail" })).toBeVisible();
  expect(screen.queryByRole("button", { name: "Open System Settings" })).toBeNull();
});

it("offers only top-edge layouts on Wayland and leaves out the macOS menu bar", async () => {
  const displays = [{ id: "DP-1", name: "DP-1", notched: false, layout: "auto" as const, widgets: [] }];
  mockCommands({
    bar_settings: () => ({ enabled: true, menuBarAutoHide: false, displays }),
  });
  render(
    <HostContext.Provider value={{ platform: "linux", wayland: true, bar: { showsBar: true, reservesSpace: true, notch: false, menuBar: false } }}>
      {page()}
    </HostContext.Provider>,
  );
  const user = userEvent.setup();
  await user.click(await screen.findByRole("combobox", { name: "Bar layout on DP-1" }));
  const layouts = within(screen.getByRole("listbox", { name: "Bar layout on DP-1" }));
  expect(layouts.getByRole("option", { name: "Full bar" })).toBeVisible();
  expect(layouts.queryByRole("option", { name: "Left rail" })).toBeNull();
  expect(screen.queryByRole("button", { name: "Open System Settings" })).toBeNull();
});

it("saves the last change when Edit look closes straight away, and brings back a deleted look", async () => {
  const user = userEvent.setup();
  const { storedPreset, DEFAULT_PRESET } = await import("../bar/preset");
  const values = storedPreset(DEFAULT_PRESET);
  let presets = [{ name: "Default", readOnly: true, values }, { name: "Night", readOnly: false, values }];
  let preset = "Night";
  mockCommands({ bar_settings: ({ preset: change }) => {
    const saved = change?.save;
    if (saved) presets = [...presets.filter(({ name }) => name !== saved.name), { ...saved, readOnly: false }];
    if (change?.delete) {
      presets = presets.filter(({ name }) => name !== change.delete);
      preset = "Default";
    }
    if (change?.select) preset = change.select;
    return { enabled: true, menuBarAutoHide: true, displays: [], preset, presets };
  } });
  render(page());
  await editLook(user);
  fireEvent.change(screen.getByRole("slider", { name: "Height" }), { target: { value: "24" } });
  fireEvent.click(screen.getByRole("button", { name: "Done" }));
  await waitFor(() => expect(presets.find(({ name }) => name === "Night")?.values.capH).toBe(2400));

  await editLook(user);
  await user.click(screen.getByRole("button", { name: "Delete" }));
  await waitFor(() => expect(screen.getByText("Deleted Night")).toBeVisible());
  await user.click(screen.getByRole("button", { name: "Undo" }));
  await waitFor(() => expect(preset).toBe("Night"));
  expect(presets.find(({ name }) => name === "Night")?.values.capH).toBe(2400);
});

it("shows the current look on the preview and picks another in Customise", async () => {
  const user = userEvent.setup();
  const { storedPreset, DEFAULT_PRESET } = await import("../bar/preset");
  const values = storedPreset(DEFAULT_PRESET);
  const presets = [{ name: "Default", readOnly: true, values }, { name: "Night", readOnly: false, values }];
  let preset = "Default";
  mockCommands({ bar_settings: ({ preset: change }) => {
    if (change?.select) preset = change.select;
    return { enabled: true, menuBarAutoHide: true, displays: [], preset, presets };
  } });
  render(page());
  const preview = within(await screen.findByRole("region", { name: "Preview" }));
  expect(await preview.findByText("Default")).toBeVisible();
  expect(screen.queryByRole("radiogroup", { name: "Look" })).toBeNull();
  await editLook(user);
  await choose(user, screen.getByRole("combobox", { name: "Preset" }), /^Night/);
  await waitFor(() => expect(preset).toBe("Night"));
});

it("scrolls only the look's settings when a section is picked, so the header and preview stay in place", async () => {
  const user = userEvent.setup();
  const { storedPreset, DEFAULT_PRESET } = await import("../bar/preset");
  const values = storedPreset(DEFAULT_PRESET);
  mockCommands({ bar_settings: () => ({ enabled: true, menuBarAutoHide: true, displays: [], preset: "Default", presets: [{ name: "Default", readOnly: true, values }] }) });
  const scrollIntoView = vi.fn();
  Element.prototype.scrollIntoView = scrollIntoView;
  onTestFinished(() => { Reflect.deleteProperty(Element.prototype, "scrollIntoView"); });
  render(page());
  await editLook(user);
  const section = screen.getByRole("region", { name: "Glass" });
  const scroller = section.parentElement!;
  let scrolled = 40;
  Object.defineProperty(scroller, "scrollTop", { configurable: true, get: () => scrolled, set: (top: number) => { scrolled = top; } });
  scroller.getBoundingClientRect = () => ({ top: 300 }) as DOMRect;
  section.getBoundingClientRect = () => ({ top: 800 }) as DOMRect;
  scroller.style.overflowY = "auto";
  section.style.scrollMarginTop = "12px";

  await user.click(within(screen.getByRole("navigation", { name: "Look sections" })).getByRole("button", { name: "Glass" }));

  expect(scrollIntoView).not.toHaveBeenCalled();
  expect(scrolled).toBe(40 + 800 - 300 - 12);
  expect(screen.getByRole("button", { name: "Glass" })).toHaveAttribute("aria-current", "true");
});

it("lists the bar presets and names each preset file Nimble skipped", async () => {
  mockCommands({
    bar_settings: () => ({
      enabled: true, menuBarAutoHide: true, displays: [],
      barPresets: [{ id: "notch", name: "Notch", builtIn: true }, { id: "studio", name: "Studio", builtIn: false }],
      presetProblems: [{ file: "broken.toml", message: "expected a table" }],
    }),
  });
  render(page());
  const list = await screen.findByRole("list", { name: "Bar presets" });
  const items = within(list).getAllByRole("listitem");
  expect(items.map((item) => item.textContent)).toEqual(["NotchBuilt-inDuplicate", "StudioDuplicateRenameDelete"]);
  expect(screen.getByText(/Nimble skipped/).closest("p")).toHaveTextContent("Nimble skipped presets/broken.toml: expected a table");
});

it("chooses a bar preset for one display and lets it follow its rule again", async () => {
  const user = userEvent.setup();
  const requests: unknown[] = [];
  let preset: string | undefined;
  mockCommands({
    bar_settings: (request) => {
      const display = request.display as { id: string; preset?: string } | undefined;
      if (display) {
        requests.push(display);
        preset = display.preset || undefined;
      }
      return {
        enabled: true, menuBarAutoHide: true,
        displays: [{ id: "dell", name: "DELL U2723QE", notched: false, layout: "auto", widgets: [], preset }],
        barPresets: [{ id: "outer-rail", name: "Outer rail", builtIn: true }, { id: "islands", name: "Islands", builtIn: true }],
      };
    },
  });
  render(page());
  const dropdown = await screen.findByRole("combobox", { name: "Bar preset on DELL U2723QE" });
  expect(dropdown).toHaveTextContent("Follow rule");
  await choose(user, dropdown, "Islands");
  await waitFor(() => expect(screen.getByRole("combobox", { name: "Bar preset on DELL U2723QE" })).toHaveTextContent("Islands"));
  await choose(user, screen.getByRole("combobox", { name: "Bar preset on DELL U2723QE" }), "Follow rule");
  await waitFor(() => expect(requests).toEqual([{ id: "dell", preset: "islands" }, { id: "dell", preset: "" }]));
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
      enabled: true, menuBarAutoHide: true, displays: [],
      barPresets: [
        { id: "notch", name: "Notch", builtIn: true, capsules: ["frontApp", "aiUsage", "workspaces"] },
        { id: "strip", name: "Strip", builtIn: true, capsules: ["workspaces", "clock"] },
      ],
    }),
  });
  render(page());
  const list = await screen.findByRole("list", { name: "Capsules" });
  const row = (name: string) => within(list).getByText(name).closest("li")!;
  expect(row("Workspaces")).toHaveTextContent("In 2 presets");
  expect(row("AI usage")).toHaveTextContent("Uses the network");
  expect(row("AI usage")).toHaveTextContent("In 1 preset");
  expect(row("Battery")).toHaveTextContent("In 0 presets");
  await user.type(screen.getByRole("searchbox", { name: "Search capsules" }), "clo");
  expect(within(list).getAllByRole("listitem").map((item) => item.firstChild?.textContent)).toEqual(["Clock"]);
});

it("applies a preset to every display when asked, and tries one preset on them all", async () => {
  const user = userEvent.setup();
  const requests: unknown[] = [];
  const presets: Record<string, string | undefined> = {};
  mockCommands({
    bar_settings: (request) => {
      const display = request.display as { id: string; preset?: string } | undefined;
      if (display) {
        requests.push(display);
        presets[display.id] = display.preset || undefined;
      }
      return {
        enabled: true, menuBarAutoHide: true,
        displays: [
          { id: "left", name: "Left", notched: false, layout: "auto", widgets: [], preset: presets.left, showing: presets.left ?? "outer-rail",
            area: { x: 0, y: 0, width: 2560, height: 1440 } },
          { id: "right", name: "Right", notched: false, layout: "auto", widgets: [], preset: presets.right, showing: presets.right ?? "outer-rail",
            area: { x: 2560, y: 0, width: 2560, height: 1440 } },
        ],
        barPresets: [{ id: "outer-rail", name: "Outer rail", builtIn: true }, { id: "islands", name: "Islands", builtIn: true }],
      };
    },
  });
  render(page());
  const scope = await screen.findByRole("radiogroup", { name: "Apply a preset to" });
  expect(within(scope).getByRole("radio", { name: "Only this display" })).toBeChecked();
  await choose(user, screen.getByRole("combobox", { name: "Bar preset on Left" }), "Islands");
  await waitFor(() => expect(requests).toEqual([{ id: "left", preset: "islands" }]));
  await user.click(within(scope).getByRole("radio", { name: "Every display" }));
  await choose(user, screen.getByRole("combobox", { name: "Bar preset on Right" }), "Outer rail");
  await waitFor(() => expect(requests.slice(1)).toEqual([{ id: "left", preset: "outer-rail" }, { id: "right", preset: "outer-rail" }]));
  await choose(user, screen.getByRole("combobox", { name: "Preset to try" }), "Islands");
  await user.click(screen.getByRole("button", { name: "Try on every display" }));
  const arrangement = screen.getByRole("list", { name: "Arrangement" });
  expect(within(arrangement).getAllByRole("listitem").map((item) => item.textContent)).toEqual(["LeftIslands", "RightIslands"]);
  expect(screen.getByText(/Previewing/)).toHaveTextContent("Previewing Islands on every display");
  expect(requests).toHaveLength(3);
  await user.click(screen.getByRole("button", { name: "Undo" }));
  expect(within(arrangement).getAllByRole("listitem").map((item) => item.textContent)).toEqual(["LeftOuter rail", "RightOuter rail"]);
  expect(requests).toHaveLength(3);
  await user.click(screen.getByRole("button", { name: "Try on every display" }));
  await user.click(screen.getByRole("button", { name: "Keep" }));
  await waitFor(() => expect(requests.slice(3)).toEqual([{ id: "left", preset: "islands" }, { id: "right", preset: "islands" }]));
  expect(screen.getByRole("button", { name: "Try on every display" })).toBeInTheDocument();
});

it("filters the capsules to those in a preset or those that use the network", async () => {
  const user = userEvent.setup();
  mockCommands({
    bar_settings: () => ({
      enabled: true, menuBarAutoHide: true, displays: [],
      barPresets: [{ id: "strip", name: "Strip", builtIn: true, capsules: ["workspaces", "clock"] }],
    }),
  });
  render(page());
  const list = await screen.findByRole("list", { name: "Capsules" });
  const names = () => within(list).queryAllByRole("listitem").map((item) => item.firstChild?.firstChild?.textContent);
  await user.click(screen.getByRole("button", { name: "In a preset" }));
  expect(screen.getByRole("button", { name: "In a preset" })).toHaveAttribute("aria-pressed", "true");
  expect(names()).toEqual(expect.arrayContaining(["Workspaces", "Clock"]));
  expect(names()).toHaveLength(2);
  await user.click(screen.getByRole("button", { name: "Uses the network" }));
  expect(names()).toEqual(["AI usage"]);
});

it("says which preset each display shows and why it fell back", async () => {
  mockCommands({
    bar_settings: () => ({
      enabled: true, menuBarAutoHide: true,
      displays: [{ id: "dp", name: "DP-1", notched: false, layout: "auto", widgets: [], showing: "floating-bar",
        fallback: "This desktop can only show a floating bar at the top, so this display uses Floating bar." }],
      barPresets: [{ id: "floating-bar", name: "Floating bar", builtIn: true }],
    }),
  });
  render(page());
  const list = await screen.findByRole("list", { name: "Displays" });
  expect(within(list).getByText("Showing Floating bar")).toBeInTheDocument();
  expect(within(list).getByRole("status")).toHaveTextContent("can only show a floating bar at the top");
});

it("puts a preset a display used before back with one click", async () => {
  const user = userEvent.setup();
  const requests: unknown[] = [];
  mockCommands({
    bar_settings: (request) => {
      if (request.display) requests.push(request.display);
      return {
        enabled: true, menuBarAutoHide: true,
        displays: [{ id: "dell", name: "DELL", notched: false, layout: "auto", widgets: [], used: ["islands", "gone"] }],
        barPresets: [{ id: "outer-rail", name: "Outer rail", builtIn: true }, { id: "islands", name: "Islands", builtIn: true }],
      };
    },
  });
  render(page());
  const used = await screen.findByRole("group", { name: "Used before on DELL" });
  expect(within(used).getAllByRole("button").map((button) => button.textContent)).toEqual(["Islands"]);
  await user.click(within(used).getByRole("button", { name: "Islands" }));
  await waitFor(() => expect(requests).toEqual([{ id: "dell", preset: "islands" }]));
});

it("draws the displays where they sit, each with the preset it shows", async () => {
  mockCommands({
    bar_settings: () => ({
      enabled: true, menuBarAutoHide: true,
      displays: [
        { id: "left", name: "Left", notched: false, layout: "auto", widgets: [], showing: "outer-rail", area: { x: 0, y: 0, width: 2560, height: 1440 } },
        { id: "right", name: "Right", notched: false, layout: "auto", widgets: [], showing: "outer-rail", area: { x: 2560, y: 0, width: 2560, height: 1440 } },
        { id: "wide", name: "Wide", notched: false, layout: "auto", widgets: [], showing: "islands", area: { x: 840, y: -1440, width: 3440, height: 1440 } },
      ],
      barPresets: [
        { id: "outer-rail", name: "Outer rail", builtIn: true, bars: [{ edge: "outer", length: "full" }] },
        { id: "islands", name: "Islands", builtIn: true, bars: [{ edge: "top", length: "islands" }] },
      ],
    }),
  });
  render(page());
  const map = await screen.findByRole("list", { name: "Arrangement" });
  const mark = (name: string) => within(map).getByText(name).closest("li")!.querySelector(".wp-bar-mark");
  expect(mark("Left")).toHaveAttribute("data-edge", "left");
  expect(mark("Right")).toHaveAttribute("data-edge", "right");
  expect(mark("Wide")).toHaveAttribute("data-edge", "top");
  const tile = (name: string) => within(map).getByText(name).closest("li")!;
  expect(tile("Wide")).toHaveTextContent("Islands");
  expect(tile("Wide").style.top).toBe("0%");
  expect(tile("Right")).toHaveStyle({ left: "50%", top: "50%", width: "50%" });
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
  const list = await screen.findByRole("list", { name: "Capsules" });
  await user.click(screen.getByRole("button", { name: "Overridden only" }));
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
        enabled: true, menuBarAutoHide: true, displays: [],
        barPresets: [{ id: "notch", name: "Notch", builtIn: true }, { id: "studio", name: "Studio", builtIn: false }],
      };
    },
  });
  render(page());
  await user.click(await screen.findByRole("button", { name: "Duplicate Notch" }));
  expect(screen.queryByRole("button", { name: "Rename Notch" })).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Delete Notch" })).not.toBeInTheDocument();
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
  await user.click(await screen.findByRole("button", { name: "Reset AI usage in Studio to shared" }));
  await user.click(screen.getByRole("button", { name: "Reset all capsules in Studio to shared" }));
  await waitFor(() => expect(changes).toEqual([
    { action: "resetCapsule", id: "studio", capsule: "aiUsage" },
    { action: "resetCapsule", id: "studio" },
  ]));
});

it("changes AI usage settings for every preset or over them for one custom preset", async () => {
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
  const settings = await screen.findByRole("group", { name: "AI usage settings" });
  expect(within(settings).getByRole("combobox", { name: "AI usage check interval" })).toHaveTextContent("10 min");
  await choose(user, within(settings).getByRole("combobox", { name: "AI usage display" }), "Lowest balance");
  await choose(user, within(settings).getByRole("combobox", { name: "Change AI usage for" }), "This preset: Studio");
  await choose(user, within(settings).getByRole("combobox", { name: "AI usage check interval" }), "2 min");
  await waitFor(() => expect(requests).toEqual([
    { capsule: "aiUsage", settings: { display: "lowest" } },
    { action: "setCapsule", id: "studio", capsule: "aiUsage", settings: { intervalMinutes: 2 } },
  ]));
});

it("shows a preset's own AI usage settings and changes the accounts it shows", async () => {
  const user = userEvent.setup();
  const requests: unknown[] = [];
  resetSettings({ aiUsage: { accounts: [{ id: "work", provider: "claude", nickname: "Work" }, { id: "home", provider: "codex", nickname: "Home" }] } });
  mockCommands({
    bar_settings: (request) => {
      if (request.shared || request.presetFile) requests.push(request.shared ?? request.presetFile);
      return {
        enabled: true, menuBarAutoHide: true, displays: [], shared: { aiUsage: { intervalMinutes: 10, display: "lowest" } },
        barPresets: [
          { id: "studio", name: "Studio", builtIn: false, overridden: ["aiUsage"], overrides: { aiUsage: { intervalMinutes: 1, accounts: ["work"] } } },
          { id: "desk", name: "Desk", builtIn: false },
        ],
      };
    },
  });
  render(page());
  const settings = await screen.findByRole("group", { name: "AI usage settings" });
  const accounts = within(settings).getByRole("group", { name: "Accounts AI usage shows" });
  expect(within(accounts).getByRole("checkbox", { name: /Home/ })).toBeChecked();
  expect(within(settings).getByRole("combobox", { name: "AI usage display" })).toHaveTextContent("Lowest balance");
  await choose(user, within(settings).getByRole("combobox", { name: "Change AI usage for" }), "This preset: Studio");
  expect(within(settings).getByRole("combobox", { name: "AI usage check interval" })).toHaveTextContent("1 min");
  expect(within(settings).getByRole("combobox", { name: "AI usage display" })).toHaveTextContent("Lowest balance");
  expect(within(accounts).getByRole("checkbox", { name: /Home/ })).not.toBeChecked();
  expect(within(settings).getAllByText("This preset")).toHaveLength(2);
  await user.click(within(accounts).getByRole("checkbox", { name: /Home/ }));
  await choose(user, within(settings).getByRole("combobox", { name: "Change AI usage for" }), "This preset: Desk");
  expect(within(settings).getByRole("combobox", { name: "AI usage check interval" })).toHaveTextContent("10 min");
  expect(within(settings).queryByText("This preset")).not.toBeInTheDocument();
  await user.click(within(accounts).getByRole("checkbox", { name: /Work/ }));
  await waitFor(() => expect(requests).toEqual([
    { action: "setCapsule", id: "studio", capsule: "aiUsage", settings: { accounts: ["work", "home"] } },
    { action: "setCapsule", id: "desk", capsule: "aiUsage", settings: { accounts: ["home"] } },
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
  const editor = await screen.findByRole("group", { name: "Bars in Studio" });
  expect(within(within(editor).getByRole("list", { name: "Left bar · Bottom" })).getByText("Clock")).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Bar" }));
  await waitFor(() => expect(within(editor).getByRole("region", { name: "Top bar" })).toBeInTheDocument());
  await choose(user, within(editor).getByRole("combobox", { name: "Move Clock to" }), "Top bar · Right");
  await waitFor(() => expect(within(within(editor).getByRole("list", { name: "Top bar · Right" })).getByText("Clock")).toBeInTheDocument());
  await choose(user, within(editor).getByRole("combobox", { name: "Move Front app to" }), "Remove from preset");
  await choose(user, screen.getByRole("combobox", { name: "Add a capsule" }), "Battery");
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
    bar_settings: () => ({ enabled: true, menuBarAutoHide: true, displays: [], barPresets: [{ id: "notch", name: "Notch", builtIn: true }] }),
  });
  render(page());
  expect(await screen.findByText(/Duplicate one to change its bars and capsules/)).toBeInTheDocument();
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
  await user.click(await screen.findByText("Motion"));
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
