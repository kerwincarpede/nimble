import { emit } from "@tauri-apps/api/event";
import { mockWindows } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { applyCss } from "../test/css";
import { mockCommands } from "../test/mockCommands";
import BarWindow from "./BarWindow";
import { BAR_FOCUS_EVENT, BAR_PARKED_EVENT, BAR_POINTER_EVENT, BAR_POINTER_LEFT_EVENT, BAR_RESIGNED_EVENT, BAR_STATE_EVENT, BAR_WING_FOLD_EVENT, type BarLayout, type BarPanel, type BarPanelId, type BarState, type BarWidgetSetting } from "./api";
import { systemReadingEvent, type SystemReading } from "./system/api";
import { HOVER_OPEN_MS } from "./hover";
import type { GithubReading } from "./github/api";
import { DEFAULT_PRESET, storedPreset } from "./preset";
import * as workspaceButtons from "./WorkspaceButtons";

function displayState(
  count: number,
  notched = true,
  layout: BarLayout = notched ? "capsules" : "full",
  widgets: BarWidgetSetting[] = [],
): BarState {
  return {
    revision: 1,
    frontApp: null,
    panel: null,
    display: { id: "local", notchWidth: notched ? 160 : 0, notchHeight: notched ? 32 : 0, notchOffset: 0, layout, narrow: false, widgets },
    workspaces: {
      managing: true,
      rows: Array.from({ length: count }, (_, index) => ({
        name: index === count - 1 ? "Code" : String(index + 1),
        displayId: index < 3 ? "external" : "local",
        focused: index === count - 1,
        showing: index === 1 || index === count - 1,
        windows: index === 2 ? 0 : 2,
      })),
    },
  };
}

describe("Workspace bar", () => {
  beforeEach(() => mockWindows("bar-local"));
  it("splits slots around the camera and shows the Workspace states", async () => {
    mockCommands({ bar_state: () => displayState(7) });
    render(<BarWindow />);
    const bar = await screen.findByRole("main");
    expect(bar).toHaveClass("bar-capsules");
    const nav = screen.getByRole("navigation", { name: "Workspaces" });
    expect(nav.children[0].children).toHaveLength(4);
    expect(nav.children[1].children).toHaveLength(3);
    const code = screen.getByRole("button", { name: "Workspace Code" });
    expect(code).toHaveAttribute("aria-current", "true");
    expect(code.querySelector("span:not([hidden])")).toHaveTextContent(/^7$/);
    expect(code.querySelectorAll("span:not([hidden])")).toHaveLength(1);
    expect(code).toHaveAttribute("title", expect.stringContaining("Workspace Code"));
    expect(code).toHaveAttribute("data-occupied", "true");
    expect(screen.getByRole("button", { name: "Workspace 2" })).toHaveAttribute("data-showing-elsewhere", "true");
    expect(screen.getByRole("button", { name: "Workspace 3" })).toHaveAccessibleDescription("0 windows");
    expect(screen.getByRole("button", { name: "Workspace 3" })).not.toHaveAttribute("data-occupied");
    expect(code).not.toHaveAttribute("data-showing-elsewhere");
    expect(screen.getByRole("button", { name: "Workspace 2" })).not.toHaveAttribute("aria-current");
    expect(screen.getByRole("button", { name: "Workspace 4" })).not.toHaveAttribute("data-showing-elsewhere");
    expect(screen.getAllByRole("button", { current: true })).toEqual([code]);
  });

  it.each(["capsules", "notch-tab"] as const)("keeps light ink on the black %s sleeve in the glass theme with dark ink", async (layout) => {
    const removeCss = applyCss("src/bar/bar.css");
    try {
      mockCommands({ bar_state: () => displayState(4, false, layout) });
      render(<BarWindow />);
      const bar = await screen.findByRole("main");
      bar.setAttribute("data-bar-theme", "glass");
      bar.setAttribute("data-ink", "dark");
      bar.setAttribute("data-sleeve", "black");
      const sleeve = screen.getByRole("navigation", { name: "Workspaces" });
      expect(getComputedStyle(sleeve).getPropertyValue("--bar-ink").trim()).toBe("var(--ink)");
      expect(getComputedStyle(sleeve).getPropertyValue("--ink").trim()).toBe("#ecedef");
      bar.setAttribute("data-sleeve", "glass");
      expect(getComputedStyle(sleeve).getPropertyValue("--ink").trim()).not.toBe("#ecedef");
      expect(getComputedStyle(sleeve).getPropertyValue("--bar-ink").trim()).toBe("#0e1014");
    } finally {
      removeCss();
    }
  });

  it.each(["capsules", "notch-tab", "centre-wing"] as const)("updates the %s workspace background when assignments change", async (layout) => {
    const state = { ...displayState(4, true, layout), wing: { id: 1, appeared: true } };
    mockCommands({ bar_state: () => state });
    render(<BarWindow />);
    expect(await screen.findByRole("button", { name: "Workspace Code" })).toBeVisible();
    const cpu = layout === "notch-tab" ? null : screen.getByRole("button", { name: /^CPU/ });

    await act(() => emit(BAR_STATE_EVENT, { ...state, revision: 2, workspaces: { managing: true, rows: [] } }));
    expect(screen.queryByRole("navigation", { name: /^Workspaces/ })).not.toBeInTheDocument();
    if (cpu) expect(cpu).toBeVisible();
    else {
      await act(() => emit(BAR_PARKED_EVENT));
      expect(screen.queryByRole("main")).not.toBeInTheDocument();
    }

    await act(() => emit(BAR_STATE_EVENT, { ...state, revision: 3 }));
    expect(screen.getByRole("button", { name: "Workspace Code" })).toBeVisible();
  });

  it.each(["full", "rail-left"] as const)("reads out a panel that fails to open on the %s bar", async (layout) => {
    const user = userEvent.setup();
    mockCommands({
      bar_state: () => displayState(5, false, layout),
      bar_panel_open: () => Promise.reject("The panel could not open"),
    });
    render(<BarWindow />);
    await user.click(await screen.findByRole("button", { name: /^CPU/ }));
    expect(await screen.findByRole("alert")).toHaveTextContent("The panel could not open");
  });

  it("keeps the rail widgets visible when the display loses its last Workspace", async () => {
    const state = displayState(1, true, "rail-left");
    mockCommands({ bar_state: () => state });
    render(<BarWindow />);
    const cpu = await screen.findByRole("button", { name: /^CPU/ });

    await act(() => emit(BAR_STATE_EVENT, { ...state, revision: 2, workspaces: { managing: true, rows: [] } }));
    expect(cpu).toBeVisible();
    expect(screen.getByRole("main")).toHaveClass("bar-rail-left");
  });

  it("styles the bar from the preset and can put the Workspaces in the first left capsule", async () => {
    const { DEFAULT_PRESET, storedPreset } = await import("./preset");
    const state = displayState(4);
    const left = storedPreset({ ...DEFAULT_PRESET, wsPlace: "left", theme: "black", capH: 28 });
    mockCommands({ bar_state: () => ({ ...state, display: { ...state.display, preset: left } }) });
    const { unmount } = render(<BarWindow />);
    const bar = await screen.findByRole("main");
    expect(bar).toHaveAttribute("data-bar-theme", "black");
    expect(bar.style.getPropertyValue("--cap-h")).toBe("28px");
    const nav = screen.getByRole("navigation", { name: "Workspaces" });
    expect(nav).toHaveClass("bar-workspaces-capsule");
    expect(nav.parentElement).toHaveClass("bar-leading");
    expect(nav.children).toHaveLength(1);
    expect(nav.children[0].children).toHaveLength(4);
    unmount();

    const auto = storedPreset({ ...DEFAULT_PRESET, wsPlace: "auto" });
    mockCommands({ bar_state: () => ({ ...state, display: { ...state.display, preset: auto } }) });
    const notched = render(<BarWindow />);
    expect(await screen.findByRole("navigation", { name: "Workspaces" })).toHaveClass("bar-centre", "bar-split");
    notched.unmount();
    const flat = displayState(4, false, "capsules");
    mockCommands({ bar_state: () => ({ ...flat, display: { ...flat.display, preset: auto } }) });
    render(<BarWindow />);
    expect(await screen.findByRole("navigation", { name: "Workspaces" })).toHaveClass("bar-workspaces-capsule");
  });

  it("keeps the current Workspace visible when the last slot becomes overflow", async () => {
    const user = userEvent.setup();
    const state = displayState(12);
    const calls = mockCommands({
      bar_state: () => state,
      bar_panel_open: () => null,
    });
    render(<BarWindow />);
    const nav = await screen.findByRole("navigation", { name: "Workspaces" });
    expect(nav.children[0].children).toHaveLength(5);
    expect(nav.children[1].children).toHaveLength(5);
    expect(within(nav).getByRole("button", { name: "Workspace Code" })).toHaveAttribute("aria-current", "true");
    const overflow = within(nav).getByRole("button", { name: "3 more Workspaces" });
    expect(overflow).toHaveTextContent("+3");
    await user.click(overflow);
    await waitFor(() => expect(calls).toContainEqual(expect.objectContaining({ cmd: "bar_panel_open" })));
    expect(screen.queryByRole("button", { name: "Close Workspace bar" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Open Workspaces" })).not.toBeInTheDocument();
  });

  it("clears a bar error once another Workspace shows on this display", async () => {
    const user = userEvent.setup();
    const state = displayState(5, false);
    mockCommands({
      bar_state: () => state,
      bar_switch_workspace: () => { throw new Error("Could not switch"); },
    });
    render(<BarWindow />);
    await user.click(await screen.findByRole("button", { name: "Workspace 4" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Could not switch");

    await act(() => emit(BAR_STATE_EVENT, { ...state, revision: 2 }));
    expect(screen.getByRole("alert")).toBeInTheDocument();

    const rows = state.workspaces.rows.map((row) => ({ ...row, showing: row.name === "4" ? true : row.name === "Code" ? false : row.showing }));
    await act(() => emit(BAR_STATE_EVENT, { ...state, revision: 3, workspaces: { ...state.workspaces, rows } }));
    expect(screen.getByRole("button", { name: "Workspace 4" })).toHaveAttribute("aria-current", "true");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("switches using the manager and follows its pushed states in the full bar", async () => {
    const user = userEvent.setup();
    const state = displayState(3, false);
    const calls = mockCommands({
      bar_state: () => state,
      bar_switch_workspace: () => { throw new Error("Could not switch"); },
    });
    render(<BarWindow />);
    expect(await screen.findByRole("main")).toHaveClass("bar-full");
    await user.click(screen.getByRole("button", { name: "Workspace 2" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Could not switch");
    expect(calls).toContainEqual({
      cmd: "bar_switch_workspace",
      payload: { workspace: "2" },
    });

    await act(() => emit(BAR_STATE_EVENT, { ...state, revision: 3, workspaces: { managing: false, rows: [] } }));
    await act(() => emit(BAR_STATE_EVENT, { ...state, revision: 2 }));
    expect(screen.getByRole("img", { name: /^Window management is off/ })).toBeInTheDocument();
    await waitFor(() => expect(calls).toContainEqual({
      cmd: "bar_tooltip",
      payload: { tooltip: expect.objectContaining({ text: expect.stringMatching(/^Window management is off/) }) },
    }), { timeout: 2000 });
    expect(screen.queryByRole("button", { name: "Workspace 2" })).not.toBeInTheDocument();
  });

  it("draws a rail without Workspaces, which sit in its notch tab, and flags narrow displays", async () => {
    const state = displayState(4, false, "rail-left");
    mockCommands({ bar_state: () => ({ ...state, display: { ...state.display, narrow: true } }) });
    const { unmount } = render(<BarWindow />);
    const bar = await screen.findByRole("main");
    expect(bar).toHaveClass("bar-rail", "bar-rail-left", "bar-narrow");
    expect(screen.queryByRole("navigation", { name: "Workspaces" })).not.toBeInTheDocument();
    expect(bar.querySelector("hr")).not.toBeNull();
    unmount();

    const tab = displayState(4, false, "notch-tab");
    mockCommands({ bar_state: () => tab });
    const { unmount: closeTab } = render(<BarWindow />);
    const tabBar = await screen.findByRole("main");
    expect(tabBar).toHaveClass("bar-notch-tab", "bar-capsules");
    const nav = screen.getByRole("navigation", { name: "Workspaces" });
    expect(nav.children[0].children).toHaveLength(4);
    expect(screen.queryByRole("button", { name: /^CPU/ })).not.toBeInTheDocument();
    closeTab();

    const off = displayState(4, false, "notch-tab", [{ id: "workspaces", enabled: false }]);
    mockCommands({ bar_state: () => off });
    render(<BarWindow />);
    expect(await screen.findByRole("main")).toHaveClass("bar-notch-tab");
    expect(screen.queryByRole("navigation", { name: "Workspaces" })).not.toBeInTheDocument();
  });

  it("splits a notched rail's notch tab around the camera and hides a turned-off widget", async () => {
    mockCommands({ bar_state: () => displayState(6, true, "notch-tab") });
    const { unmount } = render(<BarWindow />);
    const nav = await screen.findByRole("navigation", { name: "Workspaces" });
    expect(nav).toHaveClass("bar-split");
    expect(nav.children[0].children).toHaveLength(3);
    expect(nav.children[1].children).toHaveLength(3);
    unmount();

    mockCommands({ bar_state: () => displayState(3, true, "full", [{ id: "workspaces", enabled: false }]) });
    render(<BarWindow />);
    expect(await screen.findByRole("main")).toHaveClass("bar-full");
    expect(screen.queryByRole("navigation", { name: "Workspaces" })).not.toBeInTheDocument();
  });

  it("takes the keyboard on bar-focus, moves a white outline with the arrows and activates with Return", async () => {
    const user = userEvent.setup();
    const calls = mockCommands({
      bar_state: () => displayState(4),
      bar_release: () => null,
      bar_switch_workspace: () => null,
    });
    render(<BarWindow />);
    const bar = await screen.findByRole("main");
    expect(bar).not.toHaveAttribute("data-keyboard");
    await act(() => emit(BAR_FOCUS_EVENT));
    await waitFor(() => expect(bar).toHaveAttribute("data-keyboard", "true"));
    const current = screen.getByRole("button", { name: "Workspace Code" });
    expect(current).toHaveFocus();
    await user.keyboard("{ArrowRight}");
    expect(screen.getByRole("button", { name: "Workspace 1" })).toHaveFocus();
    expect(current).toHaveAttribute("aria-current", "true");
    const memory = screen.getByRole("button", { name: "Memory unavailable" });
    const cpu = screen.getByRole("button", { name: "CPU unavailable" });
    await user.tab({ shift: true });
    expect(memory).toHaveFocus();
    await user.tab({ shift: true });
    expect(cpu).toHaveFocus();
    await user.tab({ shift: true });
    expect(current).toHaveFocus();
    await user.keyboard("{ArrowLeft}");
    await user.keyboard("{Enter}");
    await waitFor(() => expect(calls).toContainEqual({
      cmd: "bar_switch_workspace",
      payload: { workspace: "3" },
    }));
    await user.keyboard("{Escape}");
    await waitFor(() => expect(calls).toContainEqual(expect.objectContaining({ cmd: "bar_release" })));
    expect(bar).not.toHaveAttribute("data-keyboard");
    expect(document.activeElement).toBe(document.body);
  });

  it("passes the keyboard from a rail's notch tab to the rail's readings and back", async () => {
    const user = userEvent.setup();
    const tabCalls = mockCommands({
      bar_state: () => displayState(4, false, "notch-tab"),
      bar_release: () => null,
      bar_focus_pass: () => true,
    });
    const { unmount } = render(<BarWindow />);
    const tab = await screen.findByRole("main");
    await act(() => emit(BAR_FOCUS_EVENT));
    await waitFor(() => expect(tab).toHaveAttribute("data-keyboard", "true"));
    await user.keyboard("{End}");
    const last = screen.getByRole("button", { name: "Workspace Code" });
    expect(last).toHaveFocus();
    await user.keyboard("{ArrowRight}");
    expect(screen.getByRole("button", { name: "Workspace 1" })).toHaveFocus();
    expect(tabCalls.some((call) => call.cmd === "bar_focus_pass")).toBe(false);
    await user.keyboard("{End}");
    await user.tab();
    await waitFor(() => expect(tabCalls).toContainEqual({ cmd: "bar_focus_pass", payload: { forward: true } }));
    await waitFor(() => expect(tab).not.toHaveAttribute("data-keyboard"));
    fireEvent(window, new Event("blur"));
    expect(tabCalls.some((call) => call.cmd === "bar_release")).toBe(false);
    unmount();

    let passes = true;
    const railCalls = mockCommands({
      bar_state: () => displayState(4, false, "rail-left"),
      bar_release: () => null,
      bar_panel_open: () => null,
      bar_focus_pass: () => passes,
    });
    render(<BarWindow />);
    const rail = await screen.findByRole("main");
    await act(() => emit(BAR_FOCUS_EVENT, "first"));
    await waitFor(() => expect(rail).toHaveAttribute("data-keyboard", "true"));
    const readings = Array.from(rail.querySelectorAll<HTMLButtonElement>(".bar-system-reading, .bar-ai-reading, .bar-device-widget, .bar-device-cup"));
    expect(readings.length).toBeGreaterThan(1);
    expect(readings[0]).toHaveFocus();
    await user.keyboard("{ArrowDown}");
    expect(readings[1]).toHaveFocus();
    await user.keyboard("{Enter}");
    await waitFor(() => expect(railCalls).toContainEqual(expect.objectContaining({ cmd: "bar_panel_open" })));

    readings[0].focus();
    await user.tab({ shift: true });
    await waitFor(() => expect(railCalls).toContainEqual({ cmd: "bar_focus_pass", payload: { forward: false } }));
    await waitFor(() => expect(rail).not.toHaveAttribute("data-keyboard"));

    passes = false;
    await act(() => emit(BAR_FOCUS_EVENT, "last"));
    await waitFor(() => expect(rail).toHaveAttribute("data-keyboard", "true"));
    expect(readings[readings.length - 1]).toHaveFocus();
    await user.tab();
    await waitFor(() => expect(readings[0]).toHaveFocus());
    expect(rail).toHaveAttribute("data-keyboard", "true");
  });

  it("ignores keys until bar-focus gives it the keyboard", async () => {
    const user = userEvent.setup();
    mockCommands({ bar_state: () => displayState(3), bar_release: () => null });
    render(<BarWindow />);
    const first = await screen.findByRole("button", { name: "Workspace 1" });
    first.focus();
    await user.keyboard("{ArrowRight}");
    expect(first).toHaveFocus();
  });

  it("activates with Space, reaches +N with End and opens the overview, and leaves on blur", async () => {
    const user = userEvent.setup();
    const calls = mockCommands({
      bar_state: () => displayState(12),
      bar_release: () => null,
      bar_panel_open: () => null,
      bar_switch_workspace: () => null,
    });
    render(<BarWindow />);
    const bar = await screen.findByRole("main");
    await act(() => emit(BAR_FOCUS_EVENT));
    await waitFor(() => expect(bar).toHaveAttribute("data-keyboard", "true"));
    await user.keyboard("{Home}");
    await user.keyboard(" ");
    await waitFor(() => expect(calls).toContainEqual(expect.objectContaining({ cmd: "bar_switch_workspace" })));
    await waitFor(() => expect(bar).not.toHaveAttribute("data-keyboard"));
    await act(() => emit(BAR_FOCUS_EVENT));
    await waitFor(() => expect(bar).toHaveAttribute("data-keyboard", "true"));
    await user.keyboard("{End}");
    expect(screen.getByRole("button", { name: "3 more Workspaces" })).toHaveFocus();
    await user.keyboard("{Enter}");
    await waitFor(() => expect(calls).toContainEqual(expect.objectContaining({ cmd: "bar_panel_open" })));
    await act(() => emit(BAR_FOCUS_EVENT));
    await waitFor(() => expect(bar).toHaveAttribute("data-keyboard", "true"));
    fireEvent(window, new Event("blur"));
    await waitFor(() => expect(bar).not.toHaveAttribute("data-keyboard"));
    expect(calls).toContainEqual(expect.objectContaining({ cmd: "bar_release" }));
    expect(document.activeElement?.classList.contains("bar-slot")).toBe(false);
  });

  it("leaves with Escape when no slot has focus", async () => {
    const user = userEvent.setup();
    const calls = mockCommands({
      bar_state: () => ({ ...displayState(3), workspaces: { managing: false, rows: [] } }),
      bar_release: () => null,
    });
    render(<BarWindow />);
    const bar = await screen.findByRole("main");
    await act(() => emit(BAR_FOCUS_EVENT));
    await waitFor(() => expect(bar).toHaveAttribute("data-keyboard", "true"));
    await user.keyboard("{Escape}");
    await waitFor(() => expect(calls).toContainEqual(expect.objectContaining({ cmd: "bar_release" })));
    expect(bar).not.toHaveAttribute("data-keyboard");
  });

  it("leaves keyboard mode without calling back when the panel resigns key", async () => {
    const calls = mockCommands({ bar_state: () => displayState(3), bar_release: () => null });
    render(<BarWindow />);
    const bar = await screen.findByRole("main");
    await act(() => emit(BAR_FOCUS_EVENT));
    await waitFor(() => expect(bar).toHaveAttribute("data-keyboard", "true"));
    await act(() => emit(BAR_RESIGNED_EVENT));
    await waitFor(() => expect(bar).not.toHaveAttribute("data-keyboard"));
    expect(document.activeElement?.classList.contains("bar-slot")).toBe(false);
    expect(calls.some((call) => call.cmd === "bar_release")).toBe(false);
  });
});

const systemReading = {
  revision: 1,
  cpuPercent: 18,
  cpuHistory: [15, 18],
  detail: null,
  memory: { usedBytes: 20_940_000_000, totalBytes: 32 * 1024 ** 3, usedPercent: 61 },
} satisfies SystemReading;

describe("Workspace bar system readings", () => {
  beforeEach(() => mockWindows("bar-local"));

  it.each([
    { layout: "capsules", slot: ".bar-trailing" },
    { layout: "bottom", slot: ".bar-bottom .bar-trailing" },
    { layout: "rail-left", slot: ".bar-rail-bottom" },
  ] as const)("shows CPU and memory in the right group on $layout, then memory as an icon when narrow", async ({ layout, slot }) => {
    const state = displayState(3, layout === "capsules", layout);
    mockCommands({ bar_state: () => state, system_reading: () => systemReading });
    render(<BarWindow />);
    const cpu = await screen.findByRole("button", { name: "CPU: 18%" });
    const memory = screen.getByRole("button", { name: "Memory: 61%" });
    expect(cpu.closest(slot)).toContainElement(memory);

    await act(() => emit(BAR_STATE_EVENT, { ...state, revision: 2, display: { ...state.display, narrow: true } }));
    expect(cpu).toHaveAccessibleName("CPU: 18%");
    expect(memory).toHaveAccessibleName("Memory: 61%");
    expect(memory).not.toHaveTextContent("%");
    expect(cpu.nextElementSibling).toBe(memory);
  });

  it("draws a preset's Islands as separate groups with each zone's capsules in order", async () => {
    const base = displayState(3, false, "capsules");
    const state = {
      ...base,
      display: {
        ...base.display,
        widgets: ["workspaces", "frontApp", "clock", "cpu", "memory"].map((id) => ({ id, enabled: true })),
        shape: {
          side: "top", length: "islands", thickness: 34, margin: 8, radius: 17, align: "centre", finish: "plain",
          start: ["workspaces"], centre: ["clock"], end: ["memory", "cpu"],
        },
      },
    } as typeof base;
    mockCommands({ bar_state: () => state, system_reading: () => systemReading });
    const { container } = render(<BarWindow />);
    const cpu = await screen.findByRole("button", { name: "CPU: 18%" });
    const memory = screen.getByRole("button", { name: "Memory: 61%" });
    const islands = container.querySelectorAll(".bar-preset-island");
    expect(islands).toHaveLength(3);
    expect(islands[0]).toContainElement(screen.getByRole("navigation", { name: "Workspaces" }));
    expect(islands[2]).toContainElement(cpu);
    expect(memory.compareDocumentPosition(cpu) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(container.querySelector(".bar-sleeve, .bar-centre")).toBeNull();
  });

  it("uses the newest pushed readings even when the initial response arrives later", async () => {
    let deliverInitial: (reading: SystemReading) => void = () => {};
    const initial = new Promise<SystemReading>((resolve) => { deliverInitial = resolve; });
    const calls = mockCommands({
      bar_state: () => displayState(3),
      system_reading: () => initial,
    });
    render(<BarWindow />);
    expect(await screen.findByRole("button", { name: "CPU unavailable" })).not.toHaveAttribute("title");
    await waitFor(() => expect(calls.some(({ cmd }) => cmd === "system_reading")).toBe(true));

    await act(() => emit(systemReadingEvent("bar-local"), {
      ...systemReading,
      revision: 3,
      cpuPercent: 30,
      memory: { ...systemReading.memory, usedBytes: 24_052_000_000, usedPercent: 70 },
    }));
    await act(async () => {
      deliverInitial(systemReading);
      await initial;
    });
    expect(screen.getByRole("button", { name: "CPU: 30%" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Memory: 70%" })).toBeInTheDocument();
    expect(calls.filter(({ cmd }) => cmd === "system_reading")).toHaveLength(1);
  });

  it("updates the visible display while the hidden display stays subscribed", async () => {
    mockCommands({ bar_state: () => displayState(3), system_reading: () => systemReading });
    const local = within(render(<BarWindow />).container);
    await local.findByRole("button", { name: "CPU: 18%" });
    mockWindows("bar-external");
    const external = within(render(<BarWindow />).container);
    await external.findByRole("button", { name: "CPU: 18%" });

    await act(() => emit(systemReadingEvent("bar-external"), { ...systemReading, revision: 2, cpuPercent: 25 }));
    expect(external.getByRole("button", { name: "CPU: 25%" })).toBeInTheDocument();
    expect(local.getByRole("button", { name: "CPU: 18%" })).toBeInTheDocument();

    await act(() => emit(systemReadingEvent("bar-local"), { ...systemReading, revision: 3, cpuPercent: 30 }));
    expect(local.getByRole("button", { name: "CPU: 30%" })).toBeInTheDocument();
    expect(external.getByRole("button", { name: "CPU: 25%" })).toBeInTheDocument();
  });

  it("updates CPU without re-rendering Workspace buttons", async () => {
    const renderWorkspace = vi.spyOn(workspaceButtons, "WorkspaceButton");
    try {
      mockCommands({ bar_state: () => displayState(3), system_reading: () => systemReading });
      render(<BarWindow />);
      await screen.findByRole("button", { name: "CPU: 18%" });
      expect(renderWorkspace).toHaveBeenCalled();
      renderWorkspace.mockClear();

      await act(() => emit(systemReadingEvent("bar-local"), { ...systemReading, revision: 2, cpuPercent: 30 }));
      expect(screen.getByRole("button", { name: "CPU: 30%" })).toBeInTheDocument();
      expect(renderWorkspace).not.toHaveBeenCalled();
    } finally {
      renderWorkspace.mockRestore();
    }
  });

  it("re-renders only the Workspace buttons a switch changes", async () => {
    const renderWorkspace = vi.spyOn(workspaceButtons, "WorkspaceButton");
    try {
      const state = displayState(7);
      mockCommands({ bar_state: () => state, system_reading: () => systemReading });
      render(<BarWindow />);
      await screen.findByRole("button", { name: "Workspace Code" });
      renderWorkspace.mockClear();

      const rows = state.workspaces.rows.map((row) => ({
        ...row,
        focused: row.name === "5",
        showing: row.name === "2" || row.name === "5",
      }));
      await act(() => emit(BAR_STATE_EVENT, structuredClone({ ...state, revision: 2, workspaces: { managing: true, rows } })));
      expect(screen.getAllByRole("button", { current: true })).toEqual([screen.getByRole("button", { name: "Workspace 5" })]);
      const rendered = new Set(renderWorkspace.mock.calls.map(([props]) => props.slot.workspace.name));
      expect([...rendered].sort()).toEqual(["5", "Code"]);
    } finally {
      renderWorkspace.mockRestore();
    }
  });

  it("honours saved widget visibility", async () => {
    mockCommands({
      bar_state: () => displayState(3, true, "capsules", [{ id: "cpu", enabled: false }]),
      system_reading: () => systemReading,
    });
    render(<BarWindow />);
    expect(await screen.findByRole("button", { name: "Memory: 61%" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^CPU/ })).not.toBeInTheDocument();
  });
});

const systemPanel: BarPanel = {
  id: "cpu",
  session: 2,
  width: 450,
  height: 580,
  inset: 0,
  lastStart: 400,
  overview: null,
};

const gb = (amount: number) => Math.round(amount * 1024 ** 3);
const breakdown = { appsBytes: gb(12.6), wiredBytes: gb(3.6), compressedBytes: gb(3.3), cachedBytes: gb(6.1) };
const systemDetail = {
  coreLoad: [33, null, 2],
  coreCounts: { performance: 2, efficiency: 1 },
  memory: breakdown,
  pressure: "normal",
  swap: { usedBytes: gb(1), totalBytes: gb(2) },
  largestApps: [
    { pid: 11, name: "Ghostty", bytes: gb(4.2) },
    { pid: 33, name: "Arc", bytes: gb(2.5) },
  ],
  busiestApps: [
    { pid: 11, name: "Ghostty", cpuTenths: 124 },
    { pid: 22, name: "Zed", cpuTenths: 41 },
    { pid: 33, name: "Arc", cpuTenths: 30 },
  ],
} satisfies NonNullable<SystemReading["detail"]>;
const detailedReading: SystemReading = {
  ...systemReading,
  revision: 2,
  cpuHistory: [10, 20, 41, 18],
  memoryHistory: [58, 61],
  memory: {
    usedBytes: breakdown.appsBytes + breakdown.wiredBytes + breakdown.compressedBytes,
    totalBytes: gb(32),
    usedPercent: 61,
  },
  detail: systemDetail,
};

describe("Panel shape", () => {
  beforeEach(() => mockWindows("bar-local"));

  it.each([
    { layout: "full", offset: "inset-block-start" },
    { layout: "rail-left", offset: "inset-inline-start" },
    { layout: "rail-right", offset: "inset-inline" },
  ] as const)("floats the $layout panel clear of the bar with every corner rounded and one shadow", async ({ layout, offset }) => {
    const removeCss = applyCss("src/bar/bar.css", "src/bar/panels/panels.css");
    try {
      const state = displayState(3, false, layout);
      mockCommands({ bar_state: () => ({ ...state, panel: systemPanel }), system_reading: () => systemReading });
      render(<BarWindow />);
      const panel = getComputedStyle(await screen.findByRole("dialog", { name: "CPU" }));
      expect(panel.getPropertyValue("--panel-gap")).toBe("6px");
      expect(panel.getPropertyValue(offset)).toContain("calc(100% + var(--panel-gap))");
      expect(panel.borderRadius).toBe("var(--panel-r, 16px)");
      expect(panel.boxShadow).toContain("var(--panel-lift)");
    } finally {
      removeCss();
    }
  });
});

describe("Panel shape on a preset bar", () => {
  beforeEach(() => mockWindows("bar-local"));

  it.each([
    { layout: "capsules", side: "top", length: "floating", offset: "inset-block-start", value: "calc(100% + var(--panel-gap))" },
    { layout: "capsules", side: "top", length: "islands", offset: "inset-block-start", value: "calc(100% + var(--panel-gap))" },
    { layout: "capsules", side: "top", length: "fit", offset: "inset-block-start", value: "calc(100% + var(--panel-gap))" },
    { layout: "full", side: "top", length: "full", offset: "inset-block-start", value: "calc(100% + var(--panel-gap))" },
    { layout: "rail-left", side: "left", length: "floating", offset: "inset-inline-start", value: "calc(100% + var(--panel-gap))" },
    { layout: "rail-right", side: "right", length: "floating", offset: "inset-inline", value: "calc(100% + var(--panel-gap))" },
    { layout: "bottom", side: "bottom", length: "floating", offset: "inset-block", value: "calc(100% + var(--panel-gap))" },
  ] as const)("opens a panel past a preset's $side $layout bar, inside its window", async ({ layout, side, length, offset, value }) => {
    const removeCss = applyCss("src/bar/bar.css", "src/bar/panels/panels.css");
    try {
      const base = displayState(3, false, layout, [{ id: "cpu", enabled: true }]);
      const state: BarState = {
        ...base,
        panel: systemPanel,
        display: {
          ...base.display,
          shape: { side, length, thickness: 44, margin: 8, radius: 14, align: "centre", finish: "plain", start: ["workspaces"], centre: [], end: ["cpu"] },
        },
      };
      mockCommands({ bar_state: () => state, system_reading: () => systemReading });
      render(<BarWindow />);
      const dialog = await screen.findByRole("dialog", { name: "CPU" });
      expect(dialog.closest("main")).toHaveClass("bar-preset", `bar-${layout}`);
      expect(getComputedStyle(dialog).getPropertyValue(offset)).toContain(value);
      const bar = getComputedStyle(dialog.closest("main")!);
      if (side === "bottom" || side === "top") expect(bar.height).toBe("calc(var(--preset-margin) + var(--preset-thickness))");
      else expect(bar.width).toBe("var(--preset-thickness)");
    } finally {
      removeCss();
    }
  });
});

describe("System panel", () => {
  beforeEach(() => mockWindows("bar-local"));

  function mockSystem(state: BarState, openActivity = () => null, opening: Promise<void> = Promise.resolve()) {
    let revision = state.revision;
    const push = (panel: BarPanel | null) => emit(BAR_STATE_EVENT, { ...state, revision: ++revision, panel });
    const calls = mockCommands({
      bar_state: () => state,
      bar_panel_open: async ({ id }: { id: BarPanelId }) => { await opening; await push({ ...systemPanel, id }); return null; },
      bar_panel_close: async () => { await push(null); return null; },
      bar_panel_pin: () => null,
      system_reading: () => systemReading,
      open_activity_monitor: openActivity,
    });
    render(<BarWindow />);
    return calls;
  }

  it.each([
    { layout: "capsules" },
    { layout: "rail-right" },
  ] as const)("opens CPU and Memory in their own panels on $layout with the bar's readings", async ({ layout }) => {
    const user = userEvent.setup();
    const state = displayState(3, layout === "capsules", layout);
    const calls = mockSystem(state);
    await user.click(await screen.findByRole("button", { name: "CPU: 18%" }));
    const panel = await screen.findByRole("dialog", { name: "CPU" });
    expect(calls).toContainEqual({ cmd: "bar_panel_open", payload: { id: "cpu" } });
    expect(within(panel).queryByRole("region", { name: "Memory" })).not.toBeInTheDocument();

    await act(() => emit(systemReadingEvent("bar-local"), detailedReading));
    const cpu = within(panel).getByRole("region", { name: "CPU" });
    const cpuSummary = screen.getByRole("button", { name: "CPU: 18%" });
    expect(cpuSummary).not.toHaveAttribute("title");
    expect(cpuSummary).toHaveAttribute("aria-expanded", "true");
    expect(cpuSummary.querySelector(".bar-cpu-chip")).not.toBeNull();
    expect(within(cpu).getByRole("img", { name: "CPU use over the last minute" })).toBeInTheDocument();
    expect(within(cpu).getByText("now · average 22%")).toBeInTheDocument();
    expect(within(cpu).getByText("peak 41%")).toBeInTheDocument();
    expect(within(cpu).getByText(/2 performance · 1 efficiency/)).toBeInTheDocument();
    expect(within(cpu).getByText("Performance")).toBeInTheDocument();
    expect(within(cpu).getByText("Efficiency")).toBeInTheDocument();
    expect(within(cpu).getByRole("img", { name: "Core 1: 33%" })).toBeInTheDocument();
    expect(within(cpu).getByRole("img", { name: "Core 2: unavailable" })).toBeInTheDocument();
    const busiest = within(panel).getByRole("region", { name: "Top apps by CPU" });
    expect(within(busiest).getAllByRole("listitem").map((app) => app.textContent))
      .toEqual(["1GhGhostty12.4%", "2ZeZed4.1%", "3ArArc3.0%"]);
    expect(within(busiest).getByRole("heading", { name: "Top apps by CPU" })).toBeInTheDocument();

    const launch = within(panel).getByRole("button", { name: "Open Activity Monitor" });
    await user.click(launch);
    await waitFor(() => expect(calls.some(({ cmd }) => cmd === "open_activity_monitor")).toBe(true));

    await act(() => emit(systemReadingEvent("bar-local"), {
      ...detailedReading, revision: 3, cpuPercent: 25, cpuHistory: [10, 20, 41, 18, 25],
    }));
    expect(screen.getByRole("button", { name: "CPU: 25%" })).toBeInTheDocument();
    expect(within(cpu).getByText("25")).toBeInTheDocument();
    expect(within(cpu).getByText("now · average 23%")).toBeInTheDocument();

    await user.keyboard("{Escape}");
    await waitFor(() => expect(panel).not.toBeInTheDocument());
    expect(screen.getByRole("button", { name: "CPU: 25%" })).toHaveAttribute("aria-expanded", "false");

    await user.click(screen.getByRole("button", { name: "Memory: 61%" }));
    const memoryPanel = await screen.findByRole("dialog", { name: "Memory" });
    expect(calls).toContainEqual({ cmd: "bar_panel_open", payload: { id: "memory" } });
    expect(screen.getByRole("button", { name: "Memory: 61%" })).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByRole("button", { name: "CPU: 25%" })).toHaveAttribute("aria-expanded", "false");
    expect(within(memoryPanel).queryByRole("region", { name: "CPU" })).not.toBeInTheDocument();
    const memory = within(memoryPanel).getByRole("region", { name: "Memory" });
    expect(within(memory).getByText("19.5")).toBeInTheDocument();
    expect(within(memory).getByText(/^of 32 GB/)).toBeInTheDocument();
    for (const label of ["Apps", "Wired", "Compressed", "Cached files", "12.6 GB", "3.6 GB", "3.3 GB", "6.1 GB"]) {
      expect(within(memory).getByText(label)).toBeInTheDocument();
    }
    expect(within(memory).getByText("Normal pressure")).toBeInTheDocument();
    expect(within(memory).getByRole("img", { name: "Memory use over the last minute" }).querySelector("polyline")).not.toBeNull();
    expect(within(memory).getByText("Swap").nextElementSibling).toHaveTextContent("1.0 of 2 GB");
    const largest = within(memoryPanel).getByRole("region", { name: "Top apps by memory" });
    expect(within(largest).getAllByRole("listitem").map((app) => app.textContent)).toEqual(["1GhGhostty4.2 GB", "2ArArc2.5 GB"]);
    expect(within(largest).getByRole("heading", { name: "Top apps by memory" })).toBeInTheDocument();
    expect(within(memoryPanel).getByRole("button", { name: "Open Activity Monitor" })).toBeInTheDocument();
    expect(calls.filter(({ cmd }) => cmd === "system_reading")).toHaveLength(1);
  });

  it("opens a reading's panel on hover without the keyboard, moves it between readings and closes it on leaving", async () => {
    const calls = mockSystem(displayState(3, true, "capsules"));
    const cpu = await screen.findByRole("button", { name: "CPU: 18%" });
    const bar = screen.getByRole("main");
    fireEvent.pointerMove(cpu);
    await screen.findByRole("dialog", { name: "CPU" });
    expect(calls).toContainEqual({ cmd: "bar_panel_open", payload: { id: "cpu", hover: true } });

    fireEvent.pointerMove(screen.getByRole("button", { name: /^Memory/ }));
    await screen.findByRole("dialog", { name: "Memory" });
    expect(calls).toContainEqual({ cmd: "bar_panel_open", payload: { id: "memory", hover: true } });

    fireEvent.pointerMove(screen.getByRole("dialog", { name: "Memory" }));
    fireEvent.pointerMove(bar);
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(calls.filter(({ cmd }) => cmd === "bar_panel_close")).toHaveLength(1);
  });

  it("opens a reading's panel where the system reports the pointer, as WebKit sends no moves to the bar", async () => {
    const calls = mockSystem(displayState(3, true, "capsules"));
    const cpu = await screen.findByRole("button", { name: "CPU: 18%" });
    const original = document.elementFromPoint;
    const under = vi.fn(() => cpu);
    document.elementFromPoint = under;
    try {
      await act(() => emit(BAR_POINTER_EVENT, [120, 12]));
      await screen.findByRole("dialog", { name: "CPU" });
      expect(under).toHaveBeenCalledWith(120, 12);
      expect(calls).toContainEqual({ cmd: "bar_panel_open", payload: { id: "cpu", hover: true } });
      await act(() => emit(BAR_POINTER_LEFT_EVENT));
      await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    } finally {
      document.elementFromPoint = original;
    }
  });

  it("keeps a panel opened on hover once its reading is clicked", async () => {
    const user = userEvent.setup();
    const calls = mockSystem(displayState(3, true, "capsules"));
    const cpu = await screen.findByRole("button", { name: "CPU: 18%" });
    fireEvent.pointerMove(cpu);
    await screen.findByRole("dialog", { name: "CPU" });
    await user.click(cpu);
    // Pinning asks for the keyboard, so Windows can close it on Escape or click-away.
    expect(calls.filter(({ cmd }) => cmd === "bar_panel_pin")).toHaveLength(1);
    fireEvent.pointerMove(screen.getByRole("main"));
    await new Promise((resolve) => setTimeout(resolve, 400));
    expect(screen.getByRole("dialog", { name: "CPU" })).toBeInTheDocument();
    expect(calls.some(({ cmd }) => cmd === "bar_panel_close")).toBe(false);
    await user.click(cpu);
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  });

  it("leaves a panel to the click once its reading is pressed, however long the press lasts", async () => {
    const calls = mockSystem(displayState(3, true, "capsules"));
    const cpu = await screen.findByRole("button", { name: "CPU: 18%" });
    fireEvent.pointerMove(cpu);
    fireEvent.pointerDown(cpu);
    fireEvent.pointerMove(cpu, { buttons: 1 });
    await new Promise((resolve) => { setTimeout(resolve, HOVER_OPEN_MS * 2); });
    expect(calls.filter(({ cmd }) => cmd === "bar_panel_open")).toEqual([]);
    fireEvent.click(cpu);
    await screen.findByRole("dialog", { name: "CPU" });
    expect(calls.filter(({ cmd }) => cmd === "bar_panel_open")).toEqual([{ cmd: "bar_panel_open", payload: { id: "cpu" } }]);
  });

  it("pins a panel clicked while the pointer is still opening it", async () => {
    let finishOpening = () => {};
    const opening = new Promise<void>((resolve) => { finishOpening = resolve; });
    const calls = mockSystem(displayState(3, true, "capsules"), undefined, opening);
    const cpu = await screen.findByRole("button", { name: "CPU: 18%" });
    fireEvent.pointerMove(cpu);
    await waitFor(() => expect(calls).toContainEqual({ cmd: "bar_panel_open", payload: { id: "cpu", hover: true } }));
    fireEvent.click(cpu);
    finishOpening();
    await screen.findByRole("dialog", { name: "CPU" });
    await waitFor(() => expect(calls.filter(({ cmd }) => cmd === "bar_panel_pin")).toHaveLength(1));
    expect(calls.filter(({ cmd }) => cmd === "bar_panel_open")).toHaveLength(1);
  });

  it("closes a clicked panel when Escape is pressed while it is still opening", async () => {
    let finishOpening = () => {};
    const opening = new Promise<void>((resolve) => { finishOpening = resolve; });
    const calls = mockSystem(displayState(3, true, "capsules"), undefined, opening);
    fireEvent.click(await screen.findByRole("button", { name: "CPU: 18%" }));
    await waitFor(() => expect(calls).toContainEqual({ cmd: "bar_panel_open", payload: { id: "cpu" } }));
    fireEvent.keyDown(document.body, { key: "Escape" });
    finishOpening();
    await waitFor(() => expect(calls.filter(({ cmd }) => cmd === "bar_panel_close")).toHaveLength(1));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  });

  it("charts CPU and memory on fixed, labelled scales that can be inspected by keyboard and pointer", async () => {
    const user = userEvent.setup();
    mockSystem(displayState(3));
    await user.click(await screen.findByRole("button", { name: "CPU: 18%" }));
    const panel = await screen.findByRole("dialog", { name: "CPU" });
    await act(() => emit(systemReadingEvent("bar-local"), detailedReading));
    const cpu = within(panel).getByRole("region", { name: "CPU" });
    const chart = within(cpu).getByRole("slider", { name: "Inspect CPU use over the last minute" });
    const history = chart.parentElement as HTMLElement;
    expect(within(history).getByText("100%")).toBeInTheDocument();
    expect(within(history).getByText("50%")).toBeInTheDocument();
    expect(within(history).getByText("1 min ago")).toBeInTheDocument();
    expect(within(history).getByText("now · average 22%")).toBeInTheDocument();
    expect(chart.querySelector("polyline")?.getAttribute("points")).toContain(`114,${98 - 96 * 41 / 100}`);
    expect(chart.querySelector(".bar-system-average")).toHaveAttribute("y1", String(98 - 0.96 * 22));
    expect(within(chart).getByText("peak 41%")).toBeInTheDocument();

    act(() => chart.focus());
    const readout = () => history.querySelector(".bar-system-readout");
    expect(readout()).toHaveTextContent("now: 18%");
    expect(chart).toHaveAttribute("aria-valuetext", "now: 18%");
    await user.keyboard("{ArrowLeft}");
    expect(readout()).toHaveTextContent("2 s ago: 41%");
    expect(chart.querySelector(".bar-system-pick")).toHaveAttribute("x1", "114");
    await user.keyboard("{Home}");
    expect(readout()).toHaveTextContent("6 s ago: 10%");
    await user.keyboard("{ArrowLeft}");
    expect(readout()).toHaveTextContent("6 s ago: 10%");
    await user.keyboard("{End}");
    expect(readout()).toHaveTextContent("now: 18%");
    await user.keyboard("{ArrowUp}");
    expect(readout()).toHaveTextContent("now: 18%");
    await user.keyboard("a");
    act(() => chart.blur());
    expect(readout()).toBeEmptyDOMElement();

    vi.spyOn(chart, "getBoundingClientRect").mockReturnValue(new DOMRect(0, 0, 120, 62));
    fireEvent.pointerMove(chart, { clientX: 110 });
    expect(readout()).toHaveTextContent("4 s ago: 20%");
    fireEvent.pointerLeave(chart);
    expect(readout()).toBeEmptyDOMElement();

    await user.click(screen.getByRole("button", { name: "CPU: 18%" }));
    await waitFor(() => expect(panel).not.toBeInTheDocument());
    await user.click(screen.getByRole("button", { name: "Memory: 61%" }));
    const memoryPanel = await screen.findByRole("dialog", { name: "Memory" });
    const memoryChart = within(memoryPanel).getByRole("slider", { name: "Inspect Memory use over the last minute" });
    expect(within(memoryChart.parentElement as HTMLElement).getByText("32 GB")).toBeInTheDocument();
    expect(within(memoryChart.parentElement as HTMLElement).getByText("1 min ago")).toBeInTheDocument();
    expect(memoryChart.querySelector(".bar-system-average")).toBeNull();
    act(() => memoryChart.focus());
    await user.keyboard("{ArrowDown}");
    expect(memoryChart).toHaveAttribute("aria-valuetext", `2 s ago: ${(0.58 * 32).toFixed(1)} GB`);
  });

  it("opens and switches capsule details directly by shortcut", async () => {
    mockSystem(displayState(3, true, "capsules"));
    await screen.findByRole("button", { name: "CPU: 18%" });
    await act(() => emit(BAR_FOCUS_EVENT, "cpu"));
    expect(await screen.findByRole("dialog", { name: "CPU" })).toBeVisible();
    await act(() => emit(BAR_FOCUS_EVENT, "memory"));
    expect(await screen.findByRole("dialog", { name: "Memory" })).toBeVisible();
  });

  it("moves an open panel to the neighbouring capsule's with the arrow keys", async () => {
    const user = userEvent.setup();
    mockSystem(displayState(3, true, "capsules"));
    await screen.findByRole("button", { name: "CPU: 18%" });
    await act(() => emit(BAR_FOCUS_EVENT, "cpu"));
    expect(await screen.findByRole("dialog", { name: "CPU" })).toBeVisible();
    await user.keyboard("{ArrowRight}");
    expect(await screen.findByRole("dialog", { name: "Memory" })).toBeVisible();
    await user.keyboard("{ArrowLeft}");
    expect(await screen.findByRole("dialog", { name: "CPU" })).toBeVisible();
  });

  it("leaves an empty chart blank and out of the tab order", async () => {
    const user = userEvent.setup();
    mockSystem(displayState(3));
    await user.click(await screen.findByRole("button", { name: "Memory: 61%" }));
    const chart = await screen.findByRole("slider", { name: "Inspect Memory use over the last minute" });
    expect(chart).toHaveAttribute("tabindex", "-1");
    expect(chart).toHaveAttribute("aria-valuetext", "No samples yet");
    expect(chart.querySelector("polyline")).toBeNull();
    fireEvent.keyDown(chart, { key: "ArrowLeft" });
    fireEvent.pointerMove(chart, { clientX: 10 });
    expect(chart.parentElement?.querySelector(".bar-system-readout")).toBeEmptyDOMElement();
  });

  it("keeps memory available on a narrow rail with window management off", async () => {
    const user = userEvent.setup();
    const state = displayState(0, false, "rail-left");
    const calls = mockSystem({
      ...state, display: { ...state.display, narrow: true }, workspaces: { managing: false, rows: [] },
    });
    await screen.findByRole("button", { name: "CPU: 18%" });
    const memoryButton = screen.getByRole("button", { name: "Memory: 61%" });
    expect(memoryButton).not.toHaveTextContent("%");
    await act(() => emit(BAR_FOCUS_EVENT));
    const cpu = screen.getByRole("button", { name: "CPU: 18%" });
    await waitFor(() => expect(cpu).toHaveFocus());
    await user.keyboard("{Enter}");
    const panel = await screen.findByRole("dialog", { name: "CPU" });
    expect(within(panel).getByRole("heading", { name: "CPU", level: 2 })).toHaveFocus();
    expect(within(panel).getByRole("button", { name: "Open Activity Monitor" })).toBeInTheDocument();
    expect(calls.some(({ cmd }) => cmd === "bar_release")).toBe(false);
  });

  it("leaves an icon-only Memory button when only Memory is enabled on a narrow display", async () => {
    const user = userEvent.setup();
    const state = displayState(3, true, "capsules", [{ id: "cpu", enabled: false }]);
    mockSystem({ ...state, display: { ...state.display, narrow: true } });
    const trigger = await screen.findByRole("button", { name: "Memory: 61%" });
    expect(trigger).not.toHaveTextContent("%");
    expect(screen.queryByRole("button", { name: /^CPU/ })).not.toBeInTheDocument();
    await user.click(trigger);
    expect(await screen.findByRole("dialog", { name: "Memory" })).toBeInTheDocument();
  });

  it("follows pressure changes and shows empty and unavailable readings", async () => {
    const user = userEvent.setup();
    mockSystem(displayState(3));
    await user.click(await screen.findByRole("button", { name: "CPU: 18%" }));
    const cpuPanel = await screen.findByRole("dialog", { name: "CPU" });
    expect(within(cpuPanel).getByText("Measuring app CPU use…")).toBeInTheDocument();
    await act(() => emit(systemReadingEvent("bar-local"), { ...detailedReading, detail: { ...systemDetail, busiestApps: [], largestApps: null, pressure: null } }));
    expect(within(cpuPanel).getByText("No active apps")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "CPU: 18%" }));
    await waitFor(() => expect(cpuPanel).not.toBeInTheDocument());
    await user.click(screen.getByRole("button", { name: "Memory: 61%" }));
    const panel = await screen.findByRole("dialog", { name: "Memory" });
    expect(within(panel).getByText("Measuring app memory…")).toBeInTheDocument();
    await act(() => emit(systemReadingEvent("bar-external"), detailedReading));
    expect(within(panel).getByText("Pressure unavailable")).toBeInTheDocument();

    const levels = [
      { pressure: "warning", label: "Pressure warning" },
      { pressure: "critical", label: "Critical pressure" },
    ] as const;
    for (const [index, { pressure, label }] of levels.entries()) {
      await act(() => emit(systemReadingEvent("bar-local"), {
        ...detailedReading,
        revision: 10 + index,
        detail: { ...systemDetail, pressure, busiestApps: [] },
      }));
      expect(within(panel).getByText(label)).toHaveAttribute("data-level", pressure);
    }
    await act(() => emit(systemReadingEvent("bar-local"), { ...detailedReading, revision: 20, detail: { ...systemDetail, largestApps: [], swap: null } }));
    expect(within(panel).getByText("No apps using memory")).toBeInTheDocument();
    expect(within(panel).getByText("Swap").nextElementSibling).toHaveTextContent("—");
  });

  it("shows an error in the panel if Activity Monitor cannot be opened", async () => {
    const user = userEvent.setup();
    mockSystem(displayState(3), () => { throw new Error("Could not start open"); });
    await user.click(await screen.findByRole("button", { name: "CPU: 18%" }));
    const panel = await screen.findByRole("dialog", { name: "CPU" });
    await user.click(within(panel).getByRole("button", { name: "Open Activity Monitor" }));
    expect(await within(panel).findByRole("alert")).toHaveTextContent("Couldn't open Activity Monitor");
  });
});

const longName = "A Workspace with a name too long to fit on one card";

const openPanel: BarPanel = {
  id: "overview",
  session: 2,
  width: 600,
  height: 420,
  inset: 0,
  lastStart: 400,
  overview: {
    displays: [
      { id: "external", name: "Studio Display", workspaces: [
        { name: "Showing elsewhere", showing: true, windows: 2, chord: null, tiles: [] },
      ] },
      { id: "local", name: "MacBook Display", workspaces: [
        { name: longName, showing: true, windows: 1, chord: "Alt+1",
          tiles: [{ id: 42, app: "Terminal", x: 0.25, y: 0, width: 0.75, height: 1 }] },
        { name: "Empty desk", showing: false, windows: 0, chord: null, tiles: [] },
        ...Array.from({ length: 12 }, (_, index) => ({
          name: `Other Workspace ${index + 1}`, showing: false, windows: 0, chord: null, tiles: [],
        })),
      ] },
    ],
  },
};

describe("Centre wing", () => {
  const originalAnimate = Element.prototype.animate;
  const cancel = vi.fn();
  const animate = vi.fn();
  const reveal = { id: 17, appeared: true };

  beforeEach(() => {
    mockWindows("bar-local");
    animate.mockReset().mockReturnValue({ cancel, finished: Promise.resolve() });
    Element.prototype.animate = animate;
    vi.stubGlobal("matchMedia", () => ({ matches: false }));
  });

  afterEach(() => {
    Element.prototype.animate = originalAnimate;
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  function wingState(count: number, notched: boolean, narrow = false): BarState {
    const state = displayState(count, notched, "centre-wing");
    return { ...state, display: { ...state.display, narrow, wingLimit: narrow ? 520 : 1400 }, wing: reveal };
  }

  it.each([
    { name: "one Workspace", state: () => {
      const state = wingState(1, true);
      return { ...state, workspaces: { managing: true, rows: [{ ...state.workspaces.rows[0], displayId: "local" }] } };
    } },
    { name: "window management off", state: () => ({ ...wingState(3, true), workspaces: { managing: false, rows: [] } }) },
  ])("leaves out the empty right Workspaces group with $name", async ({ state }) => {
    mockCommands({ bar_state: state, bar_wing_update: () => null });
    render(<BarWindow />);
    await screen.findByRole("main");
    expect(await screen.findByRole("navigation", { name: "Workspaces" })).toBeInTheDocument();
    expect(screen.queryByRole("navigation", { name: "Workspaces, right" })).not.toBeInTheDocument();
    expect(screen.getAllByRole("navigation")).toHaveLength(1);
  });

  it("measures before growing from the camera, then folds on cue and waits for both halves", async () => {
    const state = { ...wingState(7, true), wing: { ...reveal, appeared: false } };
    let width = 622;
    let resize: () => void = () => {};
    const disconnect = vi.fn();
    vi.stubGlobal("ResizeObserver", class {
      constructor(private report: () => void) {}
      observe(target: Element) { if (target.closest(".centre-wing")) resize = this.report; }
      unobserve() {  }
      disconnect = disconnect;
    });
    vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(() => new DOMRect(0, 0, width, 32));
    const calls = mockCommands({ bar_state: () => state, bar_wing_update: () => null });
    const { unmount } = render(<BarWindow />);
    const bar = await screen.findByRole("main");
    expect(bar.querySelector(".centre-wing")).toHaveAttribute("data-preparing");
    expect(animate).not.toHaveBeenCalled();
    await waitFor(() => expect(calls).toContainEqual({ cmd: "bar_wing_update", payload: { presentation: 17, width: 622 } }));

    await act(() => emit(BAR_STATE_EVENT, { ...state, revision: 2, wing: reveal }));
    expect(within(screen.getByRole("navigation", { name: "Workspaces, left" })).getAllByRole("button")).toHaveLength(4);
    expect(within(screen.getByRole("navigation", { name: "Workspaces, right" })).getAllByRole("button")).toHaveLength(3);
    expect(animate.mock.calls.map(([frames]) => frames[0].transform)).toEqual(["translateX(100%)", "translateX(-100%)"]);
    await act(() => { resize(); });
    expect(calls.filter(({ cmd }) => cmd === "bar_wing_update")).toHaveLength(1);
    width = 640;
    await act(() => { resize(); });
    expect(calls).toContainEqual({ cmd: "bar_wing_update", payload: { presentation: 17, width: 640 } });
    expect(animate).toHaveBeenCalledTimes(2);

    let finishFirst = () => {};
    let finishSecond = () => {};
    animate.mockReturnValueOnce({ cancel, finished: new Promise<void>((resolve) => { finishFirst = resolve; }) });
    animate.mockReturnValueOnce({ cancel, finished: new Promise<void>((resolve) => { finishSecond = resolve; }) });
    await act(() => emit(BAR_WING_FOLD_EVENT, 16));
    expect(animate).toHaveBeenCalledTimes(2);
    await act(() => emit(BAR_WING_FOLD_EVENT, 17));
    expect(animate).toHaveBeenCalledTimes(4);
    const updates = () => calls.filter(({ cmd }) => cmd === "bar_wing_update");
    await act(() => { finishFirst(); });
    expect(updates()).toHaveLength(2);
    await act(() => { finishSecond(); });
    expect(updates()[2]).toEqual({ cmd: "bar_wing_update", payload: { presentation: 17, width: undefined } });
    await act(() => emit(BAR_STATE_EVENT, { ...state, revision: 3, wing: { id: 18, appeared: true } }));
    expect(animate).toHaveBeenCalledTimes(6);
    unmount();
    expect(disconnect).toHaveBeenCalled();
  });

  it("hides the centre wing background until a Workspace or another widget has content", async () => {
    const removeCss = applyCss("src/bar/centre-wing/centre-wing.css");
    try {
      const state = wingState(0, false);
      const widgets = ["cpu", "memory"].map((id) => ({ id, enabled: false }));
      mockCommands({ bar_state: () => ({ ...state, display: { ...state.display, widgets } }) });
      render(<BarWindow />);
      const bar = await screen.findByRole("main");
      const wing = bar.querySelector(".centre-wing");
      expect(wing).not.toBeVisible();
      await act(() => emit(BAR_STATE_EVENT, { ...state, revision: 2 }));
      expect(screen.getByRole("button", { name: /^CPU/ })).toBeVisible();
      expect(wing).toBeVisible();
    } finally {
      removeCss();
    }
  });

  it("keeps narrow external Workspaces and the overflow panel reachable without replaying the grow-out", async () => {
    const user = userEvent.setup();
    const state = wingState(12, false, true);
    const updated = { ...state, revision: 2, workspaces: { ...state.workspaces, rows: [...state.workspaces.rows].reverse() } };
    const calls = mockCommands({
      bar_state: () => state,
      bar_wing_update: () => null,
      bar_panel_open: async () => {
        await emit(BAR_STATE_EVENT, { ...updated, revision: 3, panel: { ...openPanel, width: 300, lastStart: 300, inset: 0 } });
        return null;
      },
    });
    render(<BarWindow />);
    const bar = await screen.findByRole("main");
    expect(bar).toHaveClass("bar-centre-wing", "bar-narrow");
    expect(bar.querySelector("[data-panel-owner]")).not.toHaveAttribute("data-notched");
    expect(screen.getByRole("button", { name: "CPU unavailable" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /^Memory/ })).not.toHaveTextContent("%");
    await act(() => emit(BAR_STATE_EVENT, updated));
    const current = screen.getByRole("button", { name: "Workspace Code" });
    expect(current).toHaveAttribute("aria-current", "true");
    const overflow = screen.getByRole("button", { name: "3 more Workspaces" });
    vi.spyOn(overflow, "getBoundingClientRect").mockReturnValue(new DOMRect(200, 0, 30, 24));
    await user.click(overflow);
    const detail = await screen.findByRole("dialog", { name: "Workspaces overview" });
    expect(detail.style.getPropertyValue("--panel-start")).toBe("65px");
    expect(overflow.closest("[data-panel-owner]")).toContainElement(current);
    expect(calls).toContainEqual({ cmd: "bar_panel_open", payload: { id: "overview" } });
    expect(animate).toHaveBeenCalledTimes(2);
  });

  it("keeps the front app in the wing's leading half, as an icon on a narrow display", async () => {
    mockCommands({ bar_state: () => ({ ...wingState(4, true, true), frontApp: notes }), bar_wing_update: () => null });
    render(<BarWindow />);
    const widget = await screen.findByRole("group", { name: "Front app" });
    expect(widget.querySelector(".bar-front-app-name")).toHaveClass("visually-hidden");
    expect(screen.getByRole("main").querySelector(".centre-wing-left")).toContainElement(widget);
  });

  it("packs the focused app and AI beside Workspaces 1-4 and Workspaces 5-7 beside the readings, with no menu", async () => {
    const state = wingState(7, true);
    state.display.widgets = [{ id: "ai", enabled: true }];
    mockCommands({ bar_state: () => ({ ...state, frontApp: notes }), bar_wing_update: () => null, system_reading: () => systemReading });
    render(<BarWindow />);
    const widget = await screen.findByRole("group", { name: "Front app" });
    const bar = screen.getByRole("main");
    const [leftHalf, rightHalf] = Array.from(bar.querySelectorAll(".centre-wing-scroller"));
    const left = within(leftHalf as HTMLElement);
    const right = within(rightHalf as HTMLElement);
    expect(leftHalf).toContainElement(widget);
    expect(left.getByRole("button", { name: /^AI usage/ })).toBeInTheDocument();
    const numbers = (slots: HTMLElement[]) => slots.map((slot) => slot.querySelector("span:not([hidden])")?.textContent);
    expect(numbers(left.getAllByRole("button", { name: /^Workspace / }))).toEqual(["1", "2", "3", "4"]);
    expect(numbers(right.getAllByRole("button", { name: /^Workspace / }))).toEqual(["5", "6", "7"]);
    expect(right.getByRole("button", { name: "CPU: 18%" })).toBeInTheDocument();
    expect(within(widget).queryByRole("button")).not.toBeInTheDocument();
    expect(bar.querySelector("[aria-haspopup='menu']")).toBeNull();
    expect(screen.queryByRole("button", { name: /Apple/ })).not.toBeInTheDocument();
  });

  it("sizes each half to its contents against the camera with 2pt between groups", async () => {
    const removeCss = applyCss("src/bar/bar.css", "src/bar/centre-wing/centre-wing.css");
    try {
      const state = wingState(7, true);
      state.display.widgets = [{ id: "ai", enabled: true }];
      mockCommands({ bar_state: () => ({ ...state, frontApp: notes }), bar_wing_update: () => null, system_reading: () => systemReading });
      render(<BarWindow />);
      await screen.findByRole("group", { name: "Front app" });
      const bar = screen.getByRole("main");
      const half = (side: string) => getComputedStyle(bar.querySelector(`.centre-wing-${side} .centre-wing-half`) as Element);
      for (const side of ["left", "right"]) {
        expect(half(side).getPropertyValue("inline-size")).toBe("max-content");
        expect(half(side).getPropertyValue("max-inline-size")).toBe("100%");
      }
      expect(half("left").getPropertyValue("margin-inline-start")).toBe("auto");
      expect(half("right").getPropertyValue("margin-inline-end")).toBe("auto");
      for (const scroller of bar.querySelectorAll(".centre-wing-scroller")) {
        expect(getComputedStyle(scroller).gap).toBe("2px");
      }
      const [leftRow] = Array.from(bar.querySelectorAll(".centre-wing .bar-workspace-row"));
      expect(getComputedStyle(leftRow).getPropertyValue("margin-inline-start")).not.toBe("auto");
      expect(getComputedStyle(bar.querySelector(".centre-wing-right .bar-trailing") as Element).getPropertyValue("margin-inline-start")).not.toBe("auto");
    } finally {
      removeCss();
    }
  });

  it("shows the wing and finishes its fold without animations under reduced motion", async () => {
    vi.stubGlobal("matchMedia", () => ({ matches: true }));
    const state = wingState(4, true);
    const calls = mockCommands({ bar_state: () => state, bar_wing_update: () => null });
    render(<BarWindow />);
    expect(await screen.findByRole("button", { name: "Workspace 1" })).toBeInTheDocument();
    await act(() => emit(BAR_WING_FOLD_EVENT, 17));
    expect(animate).not.toHaveBeenCalled();
    expect(calls).toContainEqual({ cmd: "bar_wing_update", payload: { presentation: 17, width: undefined } });
  });
});

describe("Workspaces overview", () => {
  beforeEach(() => mockWindows("bar-local"));

  function mockOverview(layout: BarLayout = "capsules", platform: BarState["platform"] = "macos") {
    const state = { ...displayState(12, layout === "capsules", layout), platform };
    let revision = state.revision;
    const push = (panel: BarPanel | null) => emit(BAR_STATE_EVENT, { ...state, revision: ++revision, panel });
    const calls = mockCommands({
      bar_state: () => state,
      bar_panel_open: async () => { await push(openPanel); return null; },
      bar_panel_close: async () => { await push(null); return null; },
      bar_switch_workspace: () => null,
    });
    render(<BarWindow />);
    return { calls, push };
  }

  it("shows the overview on entering the current Workspace without clicking or moving again", async () => {
    const { calls } = mockOverview();
    fireEvent.pointerOver(await screen.findByRole("button", { current: true }));
    await screen.findByRole("dialog", { name: "Workspaces overview" });
    expect(calls).toContainEqual({ cmd: "bar_panel_open", payload: { id: "overview", hover: true } });
  });

  it("opens the layout picker from its shortcut and switches the empty Workspace to Zones", async () => {
    const user = userEvent.setup();
    const state = displayState(12);
    let revision = state.revision;
    const workspace = { name: "Code", showing: true, windows: 0, chord: null, tiles: [] };
    const push = (layout: "tiles" | "zones") => emit(BAR_STATE_EVENT, {
      ...state, revision: ++revision,
      panel: { ...openPanel, overview: { displays: [{ id: "local", name: "MacBook Display", workspaces: [
        { ...workspace, layout, zoneLayoutName: layout === "zones" ? "Halves" : null, layoutOverride: layout === "zones" },
      ] }] } },
    });
    const calls = mockCommands({
      bar_state: () => state,
      bar_panel_open: async () => { await push("tiles"); return null; },
      bar_set_workspace_layout: async ({ layout }) => { await push(layout === "zones" ? "zones" : "tiles"); return null; },
    });
    render(<BarWindow />);
    await screen.findByRole("button", { name: "Workspace Code" });
    await act(() => emit(BAR_FOCUS_EVENT, "layout"));

    const picker = await screen.findByRole("group", { name: "Layout for Code" });
    const current = within(screen.getByRole("dialog", { name: "Workspaces overview" })).getByRole("button", { name: "Code" });
    expect(current).toHaveAccessibleDescription("0 windows, Current");
    expect(within(current).getByText("Empty")).toBeVisible();
    expect(current.querySelectorAll(".bar-overview-badge")).toHaveLength(1);
    const tiles = within(picker).getByRole("button", { name: "Tiles" });
    expect(tiles).toHaveFocus();
    expect(tiles).toHaveAttribute("aria-pressed", "true");
    const zones = within(picker).getByRole("button", { name: "Zones" });
    await user.click(zones);
    expect(await screen.findByText("Halves")).toBeVisible();
    expect(zones).toHaveAttribute("aria-pressed", "true");
    expect(calls).toContainEqual({ cmd: "bar_set_workspace_layout", payload: { workspace: "Code", layout: "zones" } });
    await user.click(screen.getByRole("button", { name: "Use default layout" }));
    await waitFor(() => expect(tiles).toHaveAttribute("aria-pressed", "true"));
    expect(screen.queryByRole("button", { name: "Use default layout" })).not.toBeInTheDocument();
    expect(tiles).toHaveFocus();
  });

  it("offers every layout and moves between them and the cards with the arrow keys", async () => {
    const user = userEvent.setup();
    const tile = (id: number, app: string, x: number, width: number) => ({ id, app, x, y: 0, width, height: 1 });
    const workspace = { showing: false, windows: 3, chord: null, tiles: [], layout: "tiles" as const };
    const state = displayState(12);
    const panel: BarPanel = { ...openPanel, overview: { displays: [{ id: "local", name: "MacBook Display", workspaces: [
      { ...workspace, name: "Mail" },
      { ...workspace, name: "Code", showing: true, layout: "scrolling",
        tiles: [tile(3, "Terminal", 0.875, 0.125), tile(1, "Browser", 0, 0.75), tile(2, "Figma", 0.125, 0.75)] },
    ] }] } };
    const calls = mockCommands({
      bar_state: () => state,
      bar_panel_open: async () => { await emit(BAR_STATE_EVENT, { ...state, revision: 2, panel }); return null; },
      bar_set_workspace_layout: () => null,
    });
    render(<BarWindow />);
    await user.click(await screen.findByRole("button", { name: "Workspace Code" }));
    const picker = await screen.findByRole("group", { name: "Layout for Code" });
    expect(within(picker).getAllByRole("button").map((button) => button.textContent)).toEqual(["Tiles", "Accordion", "Scrolling", "Zones"]);
    const scrolling = within(picker).getByRole("button", { name: "Scrolling", pressed: true });
    const card = screen.getByRole("button", { name: "Code", current: true });
    expect(card).toHaveFocus();
    expect(card.querySelectorAll(".bar-overview-silhouette rect")).toHaveLength(3);
    expect(within(card).getByText(/Scrolling ·/).parentElement).toHaveTextContent("Scrolling · 3 windows");
    expect(card.querySelector("[title]:not(.bar-overview-name)")).toBeNull();

    await user.keyboard("{ArrowUp}");
    expect(scrolling).toHaveFocus();
    await user.keyboard("{ArrowRight}");
    expect(within(picker).getByRole("button", { name: "Zones" })).toHaveFocus();
    await user.keyboard("{ArrowDown}");
    expect(card).toHaveFocus();
    await user.keyboard("{ArrowUp}{ArrowLeft}{Enter}");
    expect(calls).toContainEqual({ cmd: "bar_set_workspace_layout", payload: { workspace: "Code", layout: "accordion" } });
  });

  it("opens from the current Workspace and lays out cards in display rows", async () => {
    const user = userEvent.setup();
    const { calls } = mockOverview();
    const current = await screen.findByRole("button", { name: "Workspace Code" });
    await user.click(current);
    const overview = await screen.findByRole("dialog", { name: "Workspaces overview" });
    expect(current).toHaveAttribute("aria-expanded", "true");
    expect(calls).toContainEqual({ cmd: "bar_panel_open", payload: { id: "overview" } });
    expect(within(overview).getAllByRole("region").map((row) => row.getAttribute("aria-label")))
      .toEqual(["MacBook Display", "Studio Display"]);
    const card = within(overview).getByRole("button", { name: longName });
    expect(card).toHaveFocus();
    expect(card).toHaveAccessibleDescription("1 window, Current, ⌥1");
    expect(within(card).getByTitle(longName)).toHaveClass("bar-overview-name");
    expect(card.querySelectorAll(".bar-overview-silhouette rect")).toHaveLength(1);
    const empty = within(overview).getByRole("button", { name: "Empty desk" });
    expect(empty).toHaveAccessibleDescription("0 windows");
    expect(empty).toHaveAttribute("data-empty", "true");
    expect(within(overview).getByRole("button", { name: "Showing elsewhere" }))
      .toHaveAccessibleDescription("2 windows, Showing");
    expect(within(within(overview).getByRole("region", { name: "MacBook Display" })).getAllByRole("button")).toHaveLength(14);

    await user.click(current);
    await waitFor(() => expect(overview).not.toBeInTheDocument());
  });

  it.each([["windows", "Alt+1"], ["linux", "Alt+1"], ["macos", "⌥1"]] as const)("shows a Workspace's shortcut with the key names of %s", async (platform, key) => {
    const user = userEvent.setup();
    mockOverview("capsules", platform);
    await user.click(await screen.findByRole("button", { name: "Workspace Code" }));
    const overview = await screen.findByRole("dialog", { name: "Workspaces overview" });
    expect(within(overview).getByRole("button", { name: longName })).toHaveAccessibleDescription(`1 window, Current, ${key}`);
  });

  it("moves along and between rows, reveals the card, and switches with Enter", async () => {
    const user = userEvent.setup();
    const { calls } = mockOverview("notch-tab");
    await user.click(await screen.findByRole("button", { name: "3 more Workspaces" }));
    const overview = await screen.findByRole("dialog");
    const currentCard = within(overview).getByRole("button", { name: longName });
    const empty = within(overview).getByRole("button", { name: "Empty desk" });
    const showing = within(overview).getByRole("button", { name: "Showing elsewhere" });
    const scroll = vi.fn();
    showing.scrollIntoView = scroll;
    await waitFor(() => expect(currentCard).toHaveFocus());
    await user.keyboard("{ArrowRight}");
    expect(empty).toHaveFocus();
    await user.keyboard("{ArrowDown}");
    expect(showing).toHaveFocus();
    expect(scroll).toHaveBeenCalledWith({ block: "nearest", inline: "nearest" });
    await user.keyboard("{ArrowUp}");
    expect(currentCard).toHaveFocus();
    await user.keyboard("{Enter}");
    await waitFor(() => expect(calls).toContainEqual({
      cmd: "bar_switch_workspace", payload: { workspace: longName },
    }));
    expect(overview).not.toBeInTheDocument();
    expect(calls.findIndex(({ cmd }) => cmd === "bar_panel_close")).toBeLessThan(
      calls.findIndex(({ cmd }) => cmd === "bar_switch_workspace"),
    );
  });

  it("dismisses with Escape and an outside click, and switches by card click", async () => {
    const user = userEvent.setup();
    const { calls } = mockOverview("full");
    const trigger = await screen.findByRole("button", { name: "3 more Workspaces" });
    await user.click(trigger);
    let overview = await screen.findByRole("dialog");
    await user.keyboard("{Escape}");
    await waitFor(() => expect(overview).not.toBeInTheDocument());

    await user.click(trigger);
    overview = await screen.findByRole("dialog");
    await user.click(document.body);
    await waitFor(() => expect(overview).not.toBeInTheDocument());

    await user.click(trigger);
    overview = await screen.findByRole("dialog");
    await user.click(within(overview).getByRole("button", { name: "Empty desk" }));
    await waitFor(() => expect(calls).toContainEqual({
      cmd: "bar_switch_workspace", payload: { workspace: "Empty desk" },
    }));
    expect(overview).not.toBeInTheDocument();
  });

  it("waits for pushed detail and ignores older snapshots", async () => {
    const { push } = mockOverview("notch-tab");
    await screen.findByRole("main");
    await act(() => push({ ...openPanel, overview: null }));
    expect(within(screen.getByRole("dialog")).getByRole("status")).toHaveTextContent("Loading Workspaces");
    await act(() => push(openPanel));
    expect(screen.getByRole("button", { name: longName })).toHaveFocus();
    await act(() => emit(BAR_STATE_EVENT, { ...displayState(12), panel: null }));
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    await act(() => push({ ...openPanel, overview: { displays: [] } }));
    expect(screen.getByText("No Workspaces")).toBeInTheDocument();
  });
});

const notes = { pid: 42, name: "Notes", bundleId: "com.apple.Notes", icon: "data:image/png;base64,AAAA" };

describe("front app widget", () => {
  beforeEach(() => mockWindows("bar-local"));

  async function showFront(layout: BarLayout, narrow = false, frontApp: BarState["frontApp"] = notes) {
    const state = displayState(3, false, layout);
    mockCommands({ bar_state: () => ({ ...state, frontApp, display: { ...state.display, narrow } }) });
    render(<BarWindow />);
    await screen.findByRole("main");
  }

  it("shows the app's icon and name", async () => {
    await showFront("full");
    const widget = await screen.findByRole("group", { name: "Front app" });
    expect(widget).toHaveTextContent("Notes");
    expect(widget.querySelector(".bar-front-app-name")).not.toHaveClass("visually-hidden");
    expect(widget.querySelector("img")).toHaveAttribute("src", notes.icon);
  });

  it("shows a plain icon when the app has none", async () => {
    await showFront("full", false, { ...notes, icon: null });
    const widget = await screen.findByRole("group", { name: "Front app" });
    expect(widget.querySelector("img")).not.toBeInTheDocument();
    expect(widget).toHaveTextContent("Notes");
  });

  it.each<[string, BarLayout, boolean]>([
    ["a narrow display", "full", true],
    ["a rail", "rail-right", false],
  ])("keeps only the icon on %s, with the name for assistive technology", async (_, layout, narrow) => {
    await showFront(layout, narrow);
    const widget = await screen.findByRole("group", { name: "Front app" });
    expect(widget).toHaveAttribute("title", "Notes");
    expect(widget.querySelector("img")).toHaveAttribute("src", notes.icon);
    expect(widget.querySelector(".bar-front-app-name")).toHaveClass("visually-hidden");
    expect(widget).toHaveTextContent("Notes");
  });

  it("is left out until an app is in front", async () => {
    await showFront("full", false, null);
    expect(screen.queryByRole("group", { name: "Front app" })).not.toBeInTheDocument();
  });

  it("is plain content: not a button and not a stop on the bar's keyboard path", async () => {
    const user = userEvent.setup();
    await showFront("full");
    const widget = await screen.findByRole("group", { name: "Front app" });
    expect(screen.queryByRole("button", { name: /front app/i })).not.toBeInTheDocument();
    expect(widget.closest("button, [tabindex]")).toBeNull();
    await act(() => emit(BAR_FOCUS_EVENT));
    for (let step = 0; step < 6; step++) {
      expect(document.activeElement?.closest(".bar-front-app")).toBeNull();
      await user.tab({ shift: true });
    }
  });

  it("opens nothing when clicked", async () => {
    const user = userEvent.setup();
    const state = { ...displayState(3), frontApp: notes };
    const calls = mockCommands({ bar_state: () => state });
    render(<BarWindow />);
    await user.click(await screen.findByRole("group", { name: "Front app" }));
    expect(calls.map(({ cmd }) => cmd)).not.toContain("bar_panel_open");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });
});

describe("Empty Workspace dimming", () => {
  beforeEach(() => mockWindows("bar-local"));
  let removeCss = () => {};
  afterEach(() => removeCss());

  it("dims only empty Workspace slots, once, and brightens them on keyboard focus", async () => {
    removeCss = applyCss("src/bar/bar.css");
    const state = displayState(4, false, "full");
    mockCommands({
      bar_state: () => ({ ...state, panel: { id: "volume", session: 2, width: 340, height: 280, inset: 0, lastStart: 400, overview: null } }),
      system_reading: () => systemReading,
      device_reading: () => ({ revision: 1, clock: null, battery: null, audio: { outputId: 1, name: "Speakers", volume: 40, volumeSettable: true, muted: false, muteSettable: true }, displayAwake: null }),
    });
    render(<BarWindow />);
    const empty = await screen.findByRole("button", { name: "Workspace 3" });
    expect(getComputedStyle(empty).color).toBe("var(--bar-ink-muted)");
    expect(getComputedStyle(empty).opacity).toBe("1");
    expect(getComputedStyle(screen.getByRole("button", { name: "Workspace 1" })).color).toBe("var(--bar-ink)");
    for (const control of [
      await screen.findByRole("button", { name: "CPU: 18%" }),
      await screen.findByRole("button", { name: "Mute" }),
    ]) {
      expect(getComputedStyle(control).opacity).toBe("1");
    }

    await act(() => emit(BAR_STATE_EVENT, { ...state, revision: 2, panel: null }));
    await act(() => emit(BAR_FOCUS_EVENT));
    act(() => empty.focus());
    expect(getComputedStyle(empty).color).toBe("var(--bar-ink)");
  });

  it("draws the current Workspace as a white pill with a bold black number and no dot", async () => {
    removeCss = applyCss("src/bar/bar.css");
    mockCommands({ bar_state: () => displayState(4, false, "full") });
    render(<BarWindow />);
    const current = await screen.findByRole("button", { name: "Workspace Code" });
    const pill = getComputedStyle(current);
    expect(pill.backgroundColor).toBe("rgb(255, 255, 255)");
    expect(pill.color).toBe("rgb(0, 0, 0)");
    const rules = Array.from(document.styleSheets).flatMap((sheet) => Array.from(sheet.cssRules)) as CSSStyleRule[];
    expect(rules.find((rule) => rule.selectorText === ".bar-slot[aria-current]")?.style.fontWeight).toBe("750");
    expect(rules.find((rule) => rule.selectorText === ".bar-slot[aria-current]::after")?.style.content).toBe("none");
    await act(() => emit(BAR_FOCUS_EVENT));
    act(() => current.focus());
    expect(getComputedStyle(current).color).toBe("rgb(0, 0, 0)");
  });
});

describe("Closing a panel with Escape", () => {
  beforeEach(() => mockWindows("bar-local"));

  it.each([
    { name: "CPU: 18%", id: "cpu", inside: () => screen.getByRole("heading", { name: "CPU", level: 2 }) },
    { name: /^Volume:/, id: "volume", inside: () => screen.getByRole("slider", { name: "Volume" }) },
  ] as const)("returns focus to the $id reading", async ({ name, inside }) => {
    const user = userEvent.setup();
    const state = displayState(3, false, "full");
    let revision = state.revision;
    const push = (panel: BarPanel | null) => emit(BAR_STATE_EVENT, { ...state, revision: ++revision, panel });
    mockCommands({
      bar_state: () => state,
      bar_release: () => null,
      bar_panel_open: async ({ id }: { id: BarPanelId }) => { await push({ ...systemPanel, id }); return null; },
      bar_panel_close: async () => { await push(null); return null; },
      system_reading: () => systemReading,
      device_reading: () => ({ revision: 1, clock: null, battery: null, audio: { outputId: 1, name: "Speakers", volume: 40, volumeSettable: true, muted: false, muteSettable: true }, displayAwake: null }),
      audio_outputs: () => [],
    });
    render(<BarWindow />);
    await act(() => emit(BAR_FOCUS_EVENT));
    const reading = await screen.findByRole("button", { name });
    reading.focus();
    await user.keyboard("{Enter}");
    await screen.findByRole("dialog");
    await waitFor(() => expect(inside()).toHaveFocus());
    expect(reading).toHaveAttribute("aria-expanded", "true");
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    await waitFor(() => expect(reading).toHaveFocus());
    expect(reading).toHaveAttribute("aria-expanded", "false");
  });
});

describe("Capsule motion", () => {
  const originalAnimate = Element.prototype.animate;
  const animate = vi.fn();
  beforeEach(() => {
    mockWindows("bar-local");
    animate.mockReset().mockReturnValue({ cancel: vi.fn(), finished: Promise.resolve() });
    Element.prototype.animate = animate;
  });
  afterEach(() => {
    Element.prototype.animate = originalAnimate;
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  it("glides the current marker to its new slot, and switches at once under Reduce motion", async () => {
    vi.stubGlobal("matchMedia", () => ({ matches: false }));
    const state = displayState(4);
    mockCommands({ bar_state: () => state });
    render(<BarWindow />);
    await screen.findByRole("button", { name: "Workspace Code" });
    const moved = { ...state, revision: 2, workspaces: { ...state.workspaces, rows: state.workspaces.rows.map((row) => ({ ...row, showing: row.name === "1" || row.name === "2", displayId: row.name === "1" ? "local" : row.displayId })) } };
    vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue(new DOMRect(100, 4, 26, 22));
    await act(() => emit(BAR_STATE_EVENT, moved));
    expect(screen.getByRole("button", { name: "Workspace 1" })).toHaveAttribute("aria-current", "true");
    expect(animate).toHaveBeenCalledWith([{ transform: "translateX(-100px)" }, { transform: "none" }], expect.objectContaining({ duration: 210, easing: "cubic-bezier(.3, .7, .1, 1)" }));

    vi.stubGlobal("matchMedia", () => ({ matches: true }));
    animate.mockClear();
    await act(() => emit(BAR_STATE_EVENT, { ...state, revision: 3 }));
    expect(animate).not.toHaveBeenCalled();
  });

  it("glides a Rail preset's marker down its column", async () => {
    vi.stubGlobal("matchMedia", () => ({ matches: false }));
    const base = displayState(4, false, "rail-left", [{ id: "workspaces", enabled: true }]);
    const state: BarState = {
      ...base,
      display: {
        ...base.display,
        shape: { side: "left", length: "full", thickness: 44, margin: 0, radius: 0, align: "centre", finish: "plain", start: ["workspaces"], centre: [], end: [] },
      },
    };
    mockCommands({ bar_state: () => state });
    render(<BarWindow />);
    await screen.findByRole("button", { name: "Workspace Code" });
    const moved = { ...state, revision: 2, workspaces: { ...state.workspaces, rows: state.workspaces.rows.map((row) => ({ ...row, showing: row.name === "1", displayId: row.name === "1" ? "local" : row.displayId })) } };
    vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue(new DOMRect(7, 100, 30, 28));
    await act(() => emit(BAR_STATE_EVENT, moved));
    expect(animate).toHaveBeenCalledWith([{ transform: "translateY(-100px)" }, { transform: "none" }], expect.objectContaining({ duration: 210 }));
  });

  it("runs the notch sweep the way the marker went, and leaves it out when Notch sweep is off", async () => {
    vi.stubGlobal("matchMedia", () => ({ matches: false }));
    const state = displayState(4);
    mockCommands({ bar_state: () => state });
    const { unmount } = render(<BarWindow />);
    await screen.findByRole("button", { name: "Workspace Code" });
    const light = document.querySelector<HTMLElement>(".bar-sweep > i");
    expect(light).not.toBeNull();
    const moved = { ...state, revision: 2, workspaces: { ...state.workspaces, rows: state.workspaces.rows.map((row) => ({ ...row, showing: row.name === "1", displayId: row.name === "1" ? "local" : row.displayId })) } };
    vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue(new DOMRect(100, 4, 26, 22));
    await act(() => emit(BAR_STATE_EVENT, moved));
    const sweep = animate.mock.calls.filter((_, index) => animate.mock.contexts[index] === light);
    expect(sweep).toHaveLength(1);
    expect(sweep[0][0][0]).toMatchObject({ transform: "translateX(-100%)", opacity: 0 });
    expect(sweep[0][0][2]).toMatchObject({ transform: "translateX(250%)", opacity: 0 });
    unmount();

    const { DEFAULT_PRESET, storedPreset } = await import("./preset");
    const off = { ...state, display: { ...state.display, preset: storedPreset({ ...DEFAULT_PRESET, sweep: false }) } };
    mockCommands({ bar_state: () => off });
    render(<BarWindow />);
    await screen.findByRole("button", { name: "Workspace Code" });
    expect(document.querySelector(".bar-sweep")).toBeNull();
  });

  it("shrinks a panel into its capsule before closing it", async () => {
    const user = userEvent.setup();
    vi.stubGlobal("matchMedia", () => ({ matches: false }));
    const state = displayState(3);
    const calls = mockCommands({
      bar_state: () => ({ ...state, panel: { id: "battery", session: 1, width: 340, height: 300, inset: 0, lastStart: 400, overview: null } }),
      bar_panel_close: () => null,
      device_reading: () => ({ revision: 1, clock: null, battery: { percent: 50, power: { kind: "discharging", minutes: 90 } }, audio: null, displayAwake: null }),
      battery_health: () => null,
      battery_history: () => [],
    });
    render(<BarWindow />);
    await screen.findByRole("dialog", { name: "Battery" });
    await user.click(screen.getByRole("button", { name: /^Battery:/ }));
    await waitFor(() => expect(calls).toContainEqual(expect.objectContaining({ cmd: "bar_panel_close" })));
    expect(animate).toHaveBeenCalledWith(expect.arrayContaining([expect.objectContaining({ opacity: 0, transform: "scale(.92)" })]), expect.objectContaining({ duration: 210 }));
  });
});

describe("Parked bar windows", () => {
  beforeEach(() => mockWindows("bar-local"));

  it("unmount their page when parked and come back with the next state", async () => {
    const state = displayState(3, true, "capsules");
    mockCommands({ bar_state: () => state });
    render(<BarWindow />);
    await screen.findByRole("main");
    await act(() => emit(BAR_PARKED_EVENT));
    expect(screen.queryByRole("main")).not.toBeInTheDocument();
    await act(() => emit(BAR_STATE_EVENT, { ...state, revision: state.revision + 1 }));
    expect(await screen.findByRole("main")).toBeInTheDocument();
  });

  it("skips system, device, and AI reading commands on a notch tab and skips AI readings when disabled", async () => {
    mockWindows("bar-local-tab");
    const tabCalls = mockCommands({
      bar_state: () => displayState(3, true, "notch-tab"),
    });
    const { unmount } = render(<BarWindow />);
    expect(await screen.findByRole("navigation", { name: "Workspaces" })).toBeInTheDocument();
    expect(tabCalls.some(({ cmd }) => cmd === "system_reading" || cmd === "device_reading" || cmd === "ai_usage")).toBe(false);
    unmount();

    mockWindows("bar-local");
    const barCalls = mockCommands({
      bar_state: () => displayState(3, true, "capsules", [{ id: "ai", enabled: false }]),
    });
    render(<BarWindow />);
    expect(await screen.findByRole("main")).toBeInTheDocument();
    expect(barCalls.some(({ cmd }) => cmd === "ai_usage")).toBe(false);
  });

  it("morphs the centre notch into circular-ring Bench progress, hands off its profileId, and keeps keyboard focus out of hidden slots", async () => {
    const user = userEvent.setup();
    const state = displayState(4, true, "capsules");
    const calls = mockCommands({
      bar_state: () => state,
      bar_bench_expand: () => null,
      bar_open_benches: () => null,
    });
    render(<BarWindow />);
    const nav = await screen.findByRole("navigation", { name: "Workspaces" });
    expect(nav).not.toHaveAttribute("data-bench");

    await act(() => emit(BAR_STATE_EVENT, {
      ...state,
      revision: 2,
      bench: {
        id: 1,
        sequence: 2,
        profileId: "dev",
        profileName: "Dev",
        color: 6,
        glyph: "diamond",
        mode: "activate",
        state: "running",
        settled: 14,
        total: 37,
        failed: 0,
        unplaced: 0,
        unavailable: 0,
        layoutIssue: false,
        currentLabel: "pnpm dev",
        currentKind: "command",
        currentIcon: null,
        landingDesk: "2",
        detail: null,
        durationMs: 900,
      },
    }));

    expect(nav).toHaveAttribute("data-bench", "open");
    expect(screen.getByText("pnpm dev")).toBeInTheDocument();
    expect(screen.getByText("14 / 37")).toBeInTheDocument();
    expect(screen.getByText("38%")).toBeInTheDocument();
    expect(nav.querySelectorAll(".bar-workspace-row[inert]")).toHaveLength(2);
    await waitFor(() => expect(calls).toContainEqual({ cmd: "bar_bench_expand", payload: { expanded: true } }));

    await act(() => emit(BAR_STATE_EVENT, {
      ...state,
      revision: 3,
      bench: {
        id: 1,
        sequence: 3,
        profileId: "dev",
        profileName: "Dev",
        color: 6,
        glyph: "diamond",
        mode: "activate",
        state: "finished",
        settled: 35,
        total: 37,
        failed: 2,
        unplaced: 0,
        unavailable: 0,
        layoutIssue: false,
        currentLabel: null,
        currentKind: null,
        currentIcon: null,
        landingDesk: "2",
        detail: "Docker: not installed",
        durationMs: 2100,
      },
    }));

    expect(screen.getByText("2 problems")).toBeInTheDocument();
    await act(() => emit(BAR_FOCUS_EVENT, "first"));
    const details = screen.getByRole("button", { name: "Details" });
    expect(details).toHaveFocus();
    await user.click(details);
    await waitFor(() => expect(calls).toContainEqual({ cmd: "bar_open_benches", payload: { profileId: "dev" } }));
  });

  it("shows the fast-run rim flash without expanding in Centre Wing and left-placed Workspaces", async () => {
    const fastBench = {
      id: 40,
      sequence: 4,
      profileId: "dev",
      profileName: "Dev",
      color: 6,
      glyph: "diamond",
      mode: "activate" as const,
      state: "finished" as const,
      settled: 2,
      total: 2,
      failed: 0,
      unplaced: 0,
      unavailable: 0,
      layoutIssue: false,
      currentLabel: null,
      currentKind: null,
      currentIcon: null,
      landingDesk: "2",
      detail: null,
      durationMs: 120,
    };

    const wingState = { ...displayState(4, true, "centre-wing"), wing: { id: 1, appeared: true } };
    const wingCalls = mockCommands({ bar_state: () => wingState, bar_bench_expand: () => null });
    const wing = render(<BarWindow />);
    await screen.findByRole("button", { name: "Workspace Code" });
    await act(() => emit(BAR_STATE_EVENT, { ...wingState, revision: 2, bench: { ...fastBench, state: "running", settled: 0, durationMs: 0 } }));
    await act(() => emit(BAR_STATE_EVENT, { ...wingState, revision: 3, bench: fastBench }));
    expect(wing.container.querySelector(".centre-wing > .bar-bench-fast-rim")).not.toBeNull();
    expect(wingCalls.some((call) => call.cmd === "bar_bench_expand")).toBe(false);
    wing.unmount();

    const { DEFAULT_PRESET, storedPreset } = await import("./preset");
    const leftState = {
      ...displayState(4, true, "capsules"),
      display: { ...displayState(4, true, "capsules").display, preset: storedPreset({ ...DEFAULT_PRESET, wsPlace: "left" }) },
    };
    const leftCalls = mockCommands({ bar_state: () => leftState, bar_bench_expand: () => null });
    const leftView = render(<BarWindow />);
    await screen.findByRole("navigation", { name: "Workspaces" });
    await act(() => emit(BAR_STATE_EVENT, { ...leftState, revision: 2, bench: { ...fastBench, id: 41, state: "running", settled: 0, durationMs: 0 } }));
    await act(() => emit(BAR_STATE_EVENT, { ...leftState, revision: 3, bench: { ...fastBench, id: 41 } }));
    expect(leftView.container.querySelector(".bar-workspaces-capsule > .bar-bench-fast-rim")).not.toBeNull();
    expect(leftCalls.some((call) => call.cmd === "bar_bench_expand")).toBe(false);
    leftView.unmount();

    const emptyWidgets: BarWidgetSetting[] = [
      "workspaces", "frontApp", "cpu", "memory", "ai", "battery", "volume", "clock",
    ].map((id) => ({ id, enabled: false }));
    const emptyWingState = { ...displayState(0, false, "centre-wing", emptyWidgets), wing: { id: 2, appeared: true } };
    const emptyWingCalls = mockCommands({ bar_state: () => emptyWingState, bar_bench_expand: () => null });
    const emptyWing = render(<BarWindow />);
    await screen.findByRole("main");
    await act(() => emit(BAR_STATE_EVENT, { ...emptyWingState, revision: 2, bench: { ...fastBench, id: 42, state: "running", settled: 0, durationMs: 0 } }));
    await act(() => emit(BAR_STATE_EVENT, { ...emptyWingState, revision: 3, bench: { ...fastBench, id: 42 } }));
    expect(emptyWing.container.querySelector(".centre-wing > .bar-bench-fast-rim")).not.toBeNull();
    expect(emptyWingCalls.some((call) => call.cmd === "bar_bench_expand")).toBe(false);
  });
});

describe("The opt-in Network widget", () => {
  beforeEach(() => mockWindows("bar-local"));

  const reading = {
    revision: 1,
    connection: { kind: "wifi", name: "Home", strength: 4, address: "192.168.1.20", nameAccess: null },
    speed: null,
  } as const;

  it("asks for no reading while it is hidden", async () => {
    const state = displayState(3, false, "full", [{ id: "network", enabled: false }]);
    const calls = mockCommands({ bar_state: () => state, network_reading: () => reading });
    render(<BarWindow />);
    await screen.findByRole("main");
    expect(screen.queryByRole("button", { name: /^Network/ })).toBeNull();
    expect(calls.some(({ cmd }) => cmd === "network_reading")).toBe(false);
  });

  it.each(["monolith", "halo"])("redraws in %s when the connection changes", async (skin) => {
    const base = displayState(3, false, "full", [{ id: "network", enabled: true }]);
    const state: BarState = {
      ...base,
      display: {
        ...base.display,
        preset: { ...storedPreset(DEFAULT_PRESET), skin },
        shape: {
          side: "top", length: "full", thickness: 30, margin: 0, radius: 0, align: "centre", finish: "plain",
          start: ["workspaces"], centre: [], end: ["network"],
        },
      },
    };
    mockCommands({ bar_state: () => state, network_reading: () => reading });
    render(<BarWindow />);
    await screen.findByRole("button", { name: "Network: Wi-Fi, Home, excellent signal" });
    await act(() => emit("bar://network-reading/bar-local", {
      ...reading, revision: 2, connection: { ...reading.connection, kind: "offline", name: null, strength: null, address: null },
    }));
    expect(screen.getByRole("button", { name: "Network: Offline" })).toBeInTheDocument();
  });

  it("opens its panel from the bar", async () => {
    const user = userEvent.setup();
    const state = displayState(3, false, "full", [{ id: "network", enabled: true }]);
    const calls = mockCommands({ bar_state: () => state, network_reading: () => reading, bar_panel_open: () => null });
    render(<BarWindow />);
    await user.click(await screen.findByRole("button", { name: "Network: Wi-Fi, Home, excellent signal" }));
    await waitFor(() => expect(calls).toContainEqual({ cmd: "bar_panel_open", payload: { id: "network" } }));
    await act(() => emit(BAR_STATE_EVENT, {
      ...state, revision: state.revision + 1,
      panel: { id: "network", session: 1, width: 320, height: 300, inset: 0, lastStart: 400, overview: null },
    }));
    const panel = await screen.findByRole("dialog", { name: "Network" });
    expect(await within(panel).findByText("192.168.1.20")).toBeInTheDocument();
  });
});

describe("The opt-in Bluetooth widget", () => {
  beforeEach(() => mockWindows("bar-local"));

  const reading = {
    revision: 1,
    bluetooth: {
      state: "connected",
      devices: [{ id: "buds", name: "Buds", kind: "audio", connected: true, battery: 80, switchable: true }],
    },
  } as const;

  it("asks for no reading while it is hidden", async () => {
    const state = displayState(3, false, "full", [{ id: "bluetooth", enabled: false }]);
    const calls = mockCommands({ bar_state: () => state });
    render(<BarWindow />);
    await screen.findByRole("main");
    expect(screen.queryByRole("button", { name: /^Bluetooth/ })).toBeNull();
    expect(calls.some(({ cmd }) => cmd === "bluetooth_reading")).toBe(false);
  });

  it.each(["monolith", "halo"])("redraws in %s when Bluetooth changes", async (skin) => {
    const base = displayState(3, false, "full", [{ id: "bluetooth", enabled: true }]);
    const state: BarState = {
      ...base,
      display: {
        ...base.display,
        preset: { ...storedPreset(DEFAULT_PRESET), skin },
        shape: {
          side: "top", length: "full", thickness: 30, margin: 0, radius: 0, align: "centre", finish: "plain",
          start: ["workspaces"], centre: [], end: ["bluetooth"],
        },
      },
    };
    mockCommands({ bar_state: () => state, bluetooth_reading: () => ({ revision: 1, bluetooth: { state: "on", devices: [] } }) });
    render(<BarWindow />);
    await screen.findByRole("button", { name: "Bluetooth: On" });
    await act(() => emit("bar://bluetooth-reading/bar-local", { ...reading, revision: 2 }));
    expect(screen.getByRole("button", { name: "Bluetooth: Connected to Buds (80%)" })).toBeInTheDocument();
  });

  it("opens its panel from the bar", async () => {
    const user = userEvent.setup();
    const state = displayState(3, false, "full", [{ id: "bluetooth", enabled: true }]);
    const calls = mockCommands({
      bar_state: () => state,
      bluetooth_reading: () => ({ ...reading, bluetooth: { ...reading.bluetooth, devices: [...reading.bluetooth.devices] } }),
      bar_panel_open: () => null,
    });
    render(<BarWindow />);
    await user.click(await screen.findByRole("button", { name: "Bluetooth: Connected to Buds (80%)" }));
    await waitFor(() => expect(calls).toContainEqual({ cmd: "bar_panel_open", payload: { id: "bluetooth" } }));
    await act(() => emit(BAR_STATE_EVENT, {
      ...state, revision: state.revision + 1,
      panel: { id: "bluetooth", session: 1, width: 340, height: 300, inset: 0, lastStart: 400, overview: null },
    }));
    const panel = await screen.findByRole("dialog", { name: "Bluetooth" });
    expect(await within(panel).findByRole("button", { name: "Disconnect Buds" })).toBeInTheDocument();
  });
});

describe("The opt-in Teams widget", () => {
  beforeEach(() => mockWindows("bar-local"));

  const reading = { revision: 1, status: { running: true, inCall: true, unread: { any: true, count: 2 } } };

  it("asks for no reading while it is hidden", async () => {
    const state = displayState(3, false, "full", [{ id: "teams", enabled: false }]);
    const calls = mockCommands({ bar_state: () => state, teams_reading: () => reading });
    render(<BarWindow />);
    await screen.findByRole("main");
    expect(screen.queryByRole("button", { name: /^Teams/ })).toBeNull();
    expect(calls.some(({ cmd }) => cmd === "teams_reading")).toBe(false);
  });

  it.each(["monolith", "halo"])("redraws in %s when Teams closes", async (skin) => {
    const base = displayState(3, false, "full", [{ id: "teams", enabled: true }]);
    const state: BarState = {
      ...base,
      display: {
        ...base.display,
        preset: { ...storedPreset(DEFAULT_PRESET), skin },
        shape: {
          side: "top", length: "full", thickness: 30, margin: 0, radius: 0, align: "centre", finish: "plain",
          start: ["workspaces"], centre: [], end: ["teams"],
        },
      },
    };
    mockCommands({ bar_state: () => state, teams_reading: () => reading });
    render(<BarWindow />);
    await screen.findByRole("button", { name: "Teams: In a call, 2 unread" });
    await act(() => emit("bar://teams-reading/bar-local", {
      revision: 2, status: { running: false, inCall: null, unread: null },
    }));
    expect(screen.getByRole("button", { name: "Teams: Not running" })).toBeInTheDocument();
  });

  it("opens its panel from the bar", async () => {
    const user = userEvent.setup();
    const state = displayState(3, false, "full", [{ id: "teams", enabled: true }]);
    const calls = mockCommands({ bar_state: () => state, teams_reading: () => reading, bar_panel_open: () => null });
    render(<BarWindow />);
    await user.click(await screen.findByRole("button", { name: "Teams: In a call, 2 unread" }));
    await waitFor(() => expect(calls).toContainEqual({ cmd: "bar_panel_open", payload: { id: "teams" } }));
    await act(() => emit(BAR_STATE_EVENT, {
      ...state, revision: state.revision + 1,
      panel: { id: "teams", session: 1, width: 300, height: 220, inset: 0, lastStart: 400, overview: null },
    }));
    const panel = await screen.findByRole("dialog", { name: "Teams" });
    expect(await within(panel).findByRole("button", { name: "Open Teams" })).toBeInTheDocument();
  });
});

describe("The opt-in GitHub widget", () => {
  beforeEach(() => mockWindows("bar-local"));
  const reading: GithubReading = { revision: 1, status: "empty", repositories: [] };
  const githubPanel: BarPanel = { id: "github", session: 1, width: 428, height: 220, inset: 0, lastStart: 400, overview: null };

  function setup() {
    const state = displayState(3, false, "full", [{ id: "github", enabled: true }]);
    const calls = mockCommands({
      bar_state: () => state, github_reading: () => reading, bar_panel_open: () => null, bar_panel_pin: () => null, bar_panel_close: () => null,
    });
    render(<BarWindow />);
    const show = (panel: BarPanel | null, revision: number) => act(() => emit(BAR_STATE_EVENT, { ...state, revision: state.revision + revision, panel }));
    return { calls, show };
  }

  it("shows the summary on hover and the full panel once the capsule is clicked", async () => {
    const { calls, show } = setup();
    const capsule = await screen.findByRole("button", { name: "GitHub: No repositories yet" });
    fireEvent.pointerMove(capsule);
    await waitFor(() => expect(calls).toContainEqual({ cmd: "bar_panel_open", payload: { id: "github", hover: true } }));
    await show(githubPanel, 1);
    const panel = await screen.findByRole("dialog", { name: "GitHub" });
    expect(await within(panel).findByRole("tooltip")).toHaveTextContent("Add a repository to see its builds, pull requests and issues.");
    fireEvent.click(capsule);
    await waitFor(() => expect(calls.filter(({ cmd }) => cmd === "bar_panel_pin")).toHaveLength(1));
    expect(await within(panel).findByRole("button", { name: /Configure/ })).toBeInTheDocument();
    expect(within(panel).queryByRole("tooltip")).toBeNull();
  });

  it("shows the full panel when a key opens it after a hover summary closed some other way", async () => {
    const { calls, show } = setup();
    fireEvent.pointerMove(await screen.findByRole("button", { name: "GitHub: No repositories yet" }));
    await waitFor(() => expect(calls).toContainEqual({ cmd: "bar_panel_open", payload: { id: "github", hover: true } }));
    await show(githubPanel, 1);
    expect(await screen.findByRole("tooltip")).toBeInTheDocument();
    await show(null, 2);
    await show({ ...githubPanel, session: 2 }, 3);
    const panel = await screen.findByRole("dialog", { name: "GitHub" });
    expect(await within(panel).findByRole("button", { name: /Configure/ })).toBeInTheDocument();
    expect(screen.queryByRole("tooltip")).toBeNull();
  });

  it("shows the full panel when a key replaces a hover-opened panel with GitHub", async () => {
    const { calls, show } = setup();
    fireEvent.pointerMove(await screen.findByRole("button", { name: "GitHub: No repositories yet" }));
    await waitFor(() => expect(calls).toContainEqual({ cmd: "bar_panel_open", payload: { id: "github", hover: true } }));
    await show(githubPanel, 1);
    expect(await screen.findByRole("tooltip")).toBeInTheDocument();
    await show({ ...githubPanel, id: "clock", session: 2 }, 2);
    await show({ ...githubPanel, session: 3 }, 3);
    const panel = await screen.findByRole("dialog", { name: "GitHub" });
    expect(await within(panel).findByRole("button", { name: /Configure/ })).toBeInTheDocument();
    expect(screen.queryByRole("tooltip")).toBeNull();
  });

  it("shows the summary when the keyboard reaches the capsule", async () => {
    const { calls } = setup();
    const capsule = await screen.findByRole("button", { name: "GitHub: No repositories yet" });
    await act(() => emit(BAR_FOCUS_EVENT));
    await waitFor(() => expect(screen.getByRole("main")).toHaveAttribute("data-keyboard", "true"));
    act(() => capsule.focus());
    await waitFor(() => expect(calls).toContainEqual({ cmd: "bar_panel_open", payload: { id: "github", hover: true } }));
  });
});
