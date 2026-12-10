import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { choose } from "../test/choose";
import { replaceText } from "../test/replaceText";
import { expect, it, vi } from "vitest";
import { resetSettings } from "../runtime/settingStore";
import { mockCommands } from "../test/mockCommands";
import BarSettingsSection from "./BarSettingsSection";
import { HostContext } from "../app/platform";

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
  render(<BarSettingsSection />);
  const setting = screen.getByRole("switch", { name: "Show Workspace bar" });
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

it("saves each display's layout and widget choices on its own", async () => {
  const user = userEvent.setup();
  const displays = [
    { id: "built-in", name: "Built-in Display", notched: true, layout: "auto" as const, widgets: [] },
    { id: "external", name: "Studio Display", notched: false, layout: "rail-left" as const, widgets: [] },
  ];
  const calls = mockCommands({
    bar_settings: () => ({ enabled: true, menuBarAutoHide: true, displays }),
  });
  render(<BarSettingsSection />);
  const external = await screen.findByRole("region", { name: "Studio Display bar" });
  expect(within(external).getByRole("radio", { name: "Left rail" })).toBeChecked();
  expect(within(screen.getByRole("region", { name: "Built-in Display bar" })).getByRole("radio", { name: "Default" })).toBeChecked();

  await user.click(within(external).getByRole("radio", { name: "Centre wing" }));
  await waitFor(() => expect(calls).toContainEqual({
    cmd: "bar_settings",
    payload: { display: { id: "external", layout: "centre-wing" } },
  }));

  await user.click(screen.getByRole("switch", { name: "Show Workspaces on Studio Display" }));
  await waitFor(() => expect(calls).toContainEqual({
    cmd: "bar_settings",
    payload: {
      display: {
        id: "external",
        widgets: [
          { id: "frontApp", enabled: true },
          { id: "workspaces", enabled: false },
          { id: "cpu", enabled: true },
          { id: "memory", enabled: true },
          { id: "ai", enabled: false },
          { id: "battery", enabled: true },
          { id: "volume", enabled: true },
          { id: "clock", enabled: true },
        ],
      },
    },
  }));
  expect(screen.getByRole("button", { name: "Move Front app earlier on Studio Display" })).toBeDisabled();
  expect(screen.getByRole("button", { name: "Move Workspaces earlier on Studio Display" })).toBeEnabled();
});

it("adds and removes integrations as accounts and saves the check interval", async () => {
  const user = userEvent.setup();
  resetSettings({ aiUsage: { refreshCommand: "old --write", display: "byProvider" } });
  const calls = mockCommands({
    bar_settings: () => ({ enabled: true, menuBarAutoHide: true, displays: [] }),
    runtime_request: () => ({ revision: "r1" }),
  });
  render(<BarSettingsSection />);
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
  expect(screen.getByText("Stopped tracking GitHub Copilot. Its sign-in and profile folder are kept.")).toBeInTheDocument();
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
  render(<BarSettingsSection />);
  const group = await screen.findByRole("radiogroup", { name: "AI usage display" });
  expect(within(group).getByRole("radio", { name: "By provider" })).toHaveAttribute("aria-checked", "true");
  expect(screen.getByText("Each account's mark and its lowest remaining balance.")).toBeInTheDocument();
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
  const { storedPreset, DEFAULT_PRESET } = await import("./preset");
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
  render(<BarSettingsSection />);
  const height = await screen.findByRole("slider", { name: "Height" });
  expect(height).toBeDisabled();
  expect(screen.getByRole("button", { name: "Delete" })).toBeDisabled();

  await user.click(screen.getByRole("button", { name: "Duplicate" }));
  await waitFor(() => expect(screen.getByRole("combobox", { name: "Preset" })).toHaveTextContent(/^Default copy$/));
  expect(calls).toContainEqual({ cmd: "bar_settings", payload: { preset: { save: { name: "Default copy", values }, select: "Default copy" } } });

  const editable = screen.getByRole("slider", { name: "Height" });
  expect(editable).not.toBeDisabled();
  fireEvent.change(editable, { target: { value: "28" } });
  await waitFor(() => expect(calls).toContainEqual({ cmd: "bar_settings", payload: { preset: { save: { name: "Default copy", values: { ...values, capH: 2800 } } } } }));
  expect(screen.getByRole("slider", { name: "Height" }).nextElementSibling).toHaveTextContent("28 pt");
});

it("renames a user preset once, cancels with Escape and deletes back to Default", async () => {
  const user = userEvent.setup();
  const { storedPreset, DEFAULT_PRESET } = await import("./preset");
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
  render(<BarSettingsSection />);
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
  await waitFor(() => expect(screen.getByRole("combobox", { name: "Preset" })).toHaveTextContent(/^Default$/));
  expect(presetCalls()).toContainEqual({ cmd: "bar_settings", payload: { preset: { delete: "Dusk" } } });
  expect(screen.getByRole("button", { name: "Delete" })).toBeDisabled();
});

it("shows Default without re-rendering forever when the status lists no presets", async () => {
  const errors = vi.spyOn(console, "error").mockImplementation(() => {});
  mockCommands({ bar_settings: () => ({ enabled: true, menuBarAutoHide: true, displays: [] }) });
  render(<BarSettingsSection />);
  expect(await screen.findByRole("combobox", { name: "Preset" })).toHaveTextContent(/^Default$/);
  expect(screen.getByRole("slider", { name: "Height" })).toHaveValue("32");
  await act(() => new Promise((resolve) => setTimeout(resolve, 50)));
  expect(errors.mock.calls.flat().join(" ")).not.toMatch(/Maximum update depth/);
  errors.mockRestore();
});

it("offers only top-edge layouts on Linux and leaves out the macOS menu bar", async () => {
  const displays = [{ id: "DP-1", name: "DP-1", notched: false, layout: "auto" as const, widgets: [] }];
  mockCommands({
    bar_settings: () => ({ enabled: true, menuBarAutoHide: false, displays }),
  });
  render(
    <HostContext.Provider value={{ platform: "linux", wayland: true, bar: { showsBar: true, reservesSpace: true, notch: false, menuBar: false } }}>
      <BarSettingsSection />
    </HostContext.Provider>,
  );
  const display = await screen.findByRole("region", { name: "DP-1 bar" });
  expect(within(display).getByText("Capsules by default, along the top of the display.")).toBeVisible();
  expect(within(display).getByRole("radio", { name: "Full bar" })).toBeVisible();
  expect(within(display).queryByRole("radio", { name: "Left rail" })).toBeNull();
  expect(screen.queryByRole("button", { name: "Open System Settings" })).toBeNull();
});
