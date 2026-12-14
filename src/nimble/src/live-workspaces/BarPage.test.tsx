import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import { HostContext, type Host } from "../app/platform";
import { ToastProvider } from "../app/toasts";
import { usage } from "../bar/ai-usage/fixtures";
import { resetSettings } from "../runtime/settingStore";
import {
  HISENSE, MACBOOK, mapDisplays, mockBarSettings, ownerSetup, STUDIO, threeDisplaySetup, topOnlySetup, type FakeBarSettings,
} from "../test/mockBarSettings";
import { mockCommands } from "../test/mockCommands";
import type { WorkspaceSnapshot } from "./api";
import type { Page } from "./page";
import WorkspacesPage from "./WorkspacesPage";

const MAC: Host = { platform: "macos", wayland: false };

function backend(setup: FakeBarSettings) {
  const bar = mockBarSettings(setup);
  const snapshot: WorkspaceSnapshot = {
    folder: "/n", revision: "r1", upgraded: false, upgradeError: null, problem: null, notice: null, benches: [], overlay: "",
    workspaces: [], tiling: { layout: "tiles" }, leaderKeys: [],
    status: { ownership: "manager", enabled: true, permission: true, displays: mapDisplays(setup) },
  };
  const calls = mockCommands({
    live_workspace_request: ({ request }) => request.kind === "status" ? snapshot.status : snapshot,
    bar_settings: bar.handler,
    runtime_request: () => ({ revision: "r1" }) as never,
    ai_usage: () => usage(),
  });
  return { bar, calls };
}

function open(start: Page = { kind: "bar" }, host: Host = MAC) {
  return render(<HostContext.Provider value={host}><ToastProvider><WorkspacesPage start={start} /></ToastProvider></HostContext.Provider>);
}

const presets = (name: string) => screen.findByRole("radiogroup", { name: `Preset for ${name}` });
const capsules = (name: string) => screen.findByRole("list", { name: `What shows on ${name}` });

async function reopen(view: ReturnType<typeof open>, start?: Page) {
  view.unmount();
  return open(start);
}

describe("the Workspace bar page", () => {
  beforeEach(() => {
    localStorage.clear();
    resetSettings({ aiUsage: { accounts: [] } });
  });

  it("selects a display on the map and shows its heading, preset and capsules", async () => {
    const user = userEvent.setup();
    backend(ownerSetup());
    open();
    expect(await screen.findByRole("heading", { name: MACBOOK.name, level: 2 })).toBeInTheDocument();
    expect(screen.getByText("Choose a preset for each display. Tiled windows leave room for the bar.")).toBeInTheDocument();
    await user.click(await screen.findByRole("button", { name: HISENSE.name }));
    expect(await screen.findByRole("heading", { name: HISENSE.name, level: 2 })).toBeInTheDocument();
    expect(within(await presets(HISENSE.name)).getByRole("radio", { name: "Use the default · Nimble, Top" })).toBeChecked();
    expect(within(await capsules(HISENSE.name)).getByRole("switch", { name: `Show CPU on ${HISENSE.name}` })).toBeChecked();
  });

  it("turns the bar off, says so on reopening, and still lets each display be set up", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    const view = open();
    await user.click(await screen.findByRole("switch", { name: "Show the Workspace bar" }));
    await waitFor(() => expect(bar.setup().enabled).toBe(false));
    await reopen(view);
    expect(await screen.findByText("Off. Windows use the full height of each display.")).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Show the Workspace bar" })).not.toBeChecked();
    expect(screen.getByText("The Workspace bar is off.")).toBeInTheDocument();
    expect(within(await presets(MACBOOK.name)).getByRole("radio", { name: "Strip" })).toBeInTheDocument();
    expect(within(await capsules(MACBOOK.name)).getByRole("switch", { name: `Show Clock on ${MACBOOK.name}` })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Turn on" }));
    await waitFor(() => expect(bar.setup().enabled).toBe(true));
  });

  it("chooses a preset at once, keeps it on reopening, and undoes it", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    const view = open({ kind: "bar", display: HISENSE.id });
    await user.click(within(await presets(HISENSE.name)).getByRole("radio", { name: "Strip" }));
    await waitFor(() => expect(bar.requests).toContainEqual({ display: { id: HISENSE.id, preset: "strip" } }));
    expect(await screen.findByText(`${HISENSE.name} uses Strip.`)).toBeInTheDocument();
    await reopen(view, { kind: "bar", display: HISENSE.id });
    expect(within(await presets(HISENSE.name)).getByRole("radio", { name: "Strip" })).toBeChecked();
    expect(screen.getByText(`${HISENSE.name} has its own preset. Other external displays use Nimble.`)).toBeInTheDocument();
    await user.click(within(await presets(HISENSE.name)).getByRole("radio", { name: "Rail" }));
    expect(await screen.findByText(`${HISENSE.name} uses Rail, on the outer side.`)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Undo" }));
    await waitFor(() => expect(bar.setup().displays.find(({ id }) => id === HISENSE.id)?.own).toEqual({ preset: "strip" }));
  });

  it("says a display has its own preset only when it differs from the default for its kind", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    open({ kind: "bar", display: MACBOOK.id });
    const card = await presets(MACBOOK.name);
    await user.click(within(card).getByRole("radio", { name: "Nimble" }));
    await waitFor(() => expect(bar.setup().displays.find(({ id }) => id === MACBOOK.id)?.own).toMatchObject({ preset: "nimble" }));
    expect(within(card).getByRole("radio", { name: "Nimble" })).toBeChecked();
    expect(screen.queryByText(/has its own preset/)).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^Use Nimble on every/ })).not.toBeInTheDocument();
    await user.click(within(card).getByRole("radio", { name: "Card" }));
    expect(await screen.findByText(`${MACBOOK.name} has its own preset. Other built-in displays with a notch use Nimble.`)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Use Card on every built-in display with a notch" })).toBeInTheDocument();
  });

  it("goes back to the default and makes a display's choice the default for its kind", async () => {
    const user = userEvent.setup();
    const { bar } = backend(threeDisplaySetup());
    open({ kind: "bar", display: STUDIO.id });
    const group = await presets(STUDIO.name);
    expect(within(group).getByRole("radio", { name: "Rail" })).toBeChecked();
    await user.click(screen.getByRole("button", { name: "Use Rail on every external display" }));
    await waitFor(() => expect(bar.setup().rules.external).toEqual({ preset: "rail", position: "outer" }));
    expect(await screen.findByText("Rail is now the default for external displays.")).toBeInTheDocument();
    expect(within(group).getByRole("radio", { name: "Use the default · Rail, Outer side" })).toBeChecked();
    await user.click(screen.getByRole("button", { name: "Undo" }));
    await waitFor(() => expect(bar.setup().rules.external).toEqual({ preset: "nimble", position: "top" }));
    await waitFor(() => expect(bar.setup().displays.find(({ id }) => id === STUDIO.id)?.own).toEqual({ preset: "rail", position: "outer" }));
    await user.click(within(group).getByRole("radio", { name: "Use the default · Nimble, Top" }));
    await waitFor(() => expect(bar.setup().displays.find(({ id }) => id === STUDIO.id)?.own).toBeUndefined());
    expect(await screen.findByText(`${STUDIO.name} uses the default again.`)).toBeInTheDocument();
  });

  it("shows every shipped preset with its line, and Card, Islands and Pill at the top or bottom", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    open({ kind: "bar", display: HISENSE.id });
    const group = await presets(HISENSE.name);
    const tiles = within(group).getAllByRole("radio").filter((radio) => !radio.textContent?.startsWith("Use the default"));
    expect(tiles.map((tile) => tile.getAttribute("aria-label"))).toEqual(["Nimble", "Strip", "Card", "Islands", "Pill", "Rail"]);
    expect(within(group).getByRole("radio", { name: "Card" })).toHaveAccessibleDescription("One floating glass card");
    expect(within(group).getByRole("radio", { name: "Pill" })).toHaveAccessibleDescription("One small pill");
    expect(within(group).getByRole("radio", { name: "Islands" })).toHaveAccessibleDescription("Three glass islands");
    await user.click(within(group).getByRole("radio", { name: "Islands" }));
    await waitFor(() => expect(bar.requests).toContainEqual({ display: { id: HISENSE.id, preset: "islands" } }));
    const position = await screen.findByRole("radiogroup", { name: "Position" });
    await waitFor(() => expect(within(position).getAllByRole("radio").map((radio) => radio.textContent)).toEqual(["Top", "Bottom"]));
  });

  it("moves the bar with Arrow keys through the presets", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    open({ kind: "bar", display: HISENSE.id });
    const inherit = within(await presets(HISENSE.name)).getByRole("radio", { name: "Use the default · Nimble, Top" });
    inherit.focus();
    await user.keyboard("{ArrowRight}");
    await waitFor(() => expect(bar.requests).toContainEqual({ display: { id: HISENSE.id, preset: "nimble" } }));
  });

  it("offers only the chosen preset's positions, and Outer side only beside another display", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    const view = open({ kind: "bar", display: HISENSE.id });
    await user.click(within(await presets(HISENSE.name)).getByRole("radio", { name: "Strip" }));
    const position = await screen.findByRole("radiogroup", { name: "Position" });
    await waitFor(() => expect(within(position).getAllByRole("radio").map((radio) => radio.textContent)).toEqual(["Top", "Bottom"]));
    await user.click(within(await presets(HISENSE.name)).getByRole("radio", { name: "Rail" }));
    await waitFor(() => expect(within(position).getAllByRole("radio").map((radio) => radio.textContent)).toEqual(["Left", "Right", "Outer side"]));
    expect(within(position).getByRole("radio", { name: "Outer side" })).toHaveAccessibleDescription("The side away from your other displays");
    await user.click(within(position).getByRole("radio", { name: "Right" }));
    await waitFor(() => expect(bar.requests).toContainEqual({ display: { id: HISENSE.id, position: "right" } }));
    expect(await screen.findByText(`${HISENSE.name} has Rail on the right.`)).toBeInTheDocument();
    view.unmount();
    backend({ ...ownerSetup(), displays: [{ ...MACBOOK, own: { preset: "rail", position: "outer" } }] });
    open();
    const single = await screen.findByRole("radiogroup", { name: "Position" });
    expect(within(single).getAllByRole("radio").map((radio) => radio.textContent)).toEqual(["Left", "Right"]);
    expect(within(single).getByRole("radio", { name: "Left" })).toBeChecked();
    expect(screen.getByText("Choose how the bar looks. Tiled windows leave room for it.")).toBeInTheDocument();
  });

  it("says why a preset or position this desktop can't place is unavailable, and won't choose it", async () => {
    const user = userEvent.setup();
    const setup = topOnlySetup();
    const { bar } = backend(setup);
    open({ kind: "bar", display: "HDMI-1" });
    const group = await presets(HISENSE.name);
    expect(await screen.findByText("This desktop shows the Workspace bar only at the top, so this display uses Nimble at the top.")).toBeInTheDocument();
    const rail = within(group).getByRole("radio", { name: "Rail" });
    expect(rail).toHaveAttribute("aria-disabled", "true");
    expect(rail).toHaveAccessibleDescription("This desktop shows the Workspace bar only at the top.");
    await user.click(within(group).getByRole("radio", { name: "Nimble" }));
    await waitFor(() => expect(bar.requests).toContainEqual({ display: { id: "HDMI-1", preset: "nimble" } }));
    const before = bar.requests.length;
    await user.click(rail);
    const left = within(await screen.findByRole("radiogroup", { name: "Position" })).getByRole("radio", { name: "Left" });
    expect(left).toBeDisabled();
    expect(left).toHaveAccessibleDescription("This desktop shows the Workspace bar only at the top.");
    expect(bar.requests).toHaveLength(before);
  });

  it("lists preset files with Open presets folder, and the files Nimble skipped", async () => {
    const user = userEvent.setup();
    const { bar } = backend({
      ...ownerSetup(), files: [{ id: "night", name: "Night", position: "top" }],
      problems: [{ file: "broken.toml", message: "line 12, edge must be top, bottom, left, right or outer." }],
    });
    open();
    const group = await presets(MACBOOK.name);
    expect(within(group).getByRole("radio", { name: "Night" })).toHaveAccessibleDescription("presets/night.toml");
    expect(within(group).getByRole("radio", { name: "broken.toml, can’t be read" })).toHaveAttribute("aria-disabled", "true");
    expect(screen.getByText(/Nimble skipped/)).toHaveTextContent("Nimble skipped presets/broken.toml: line 12, edge must be top, bottom, left, right or outer.");
    await user.click(within(group).getByRole("radio", { name: "Night" }));
    expect(await screen.findByText("Set in the file")).toBeInTheDocument();
    await user.click(within(group).getByRole("button", { name: "Open presets folder" }));
    expect(bar.requests).toContainEqual({ revealPresetsFolder: true });
  });

  it("asks to put a preset file in the folder when there are none", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    open();
    expect(await screen.findByText(/Put a preset file in the/)).toHaveTextContent("Put a preset file in the presets folder and it shows here.");
    await user.click(screen.getByRole("button", { name: "Open presets folder" }));
    await waitFor(() => expect(bar.requests).toContainEqual({ revealPresetsFolder: true }));
  });

  it("switches a capsule off for one display, keeps the order, and brings back the preset's capsules with Undo", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    const view = open();
    const list = await capsules(MACBOOK.name);
    expect(within(list).getAllByRole("switch").map((control) => control.getAttribute("aria-label"))).toEqual(
      ["Front app", "AI usage", "Workspaces", "CPU", "Memory", "Battery", "Volume", "Clock"].map((name) => `Show ${name} on ${MACBOOK.name}`));
    expect(within(list).getByRole("switch", { name: `Show Workspaces on ${MACBOOK.name}` })).toHaveAccessibleDescription("At the notch");
    await user.click(within(list).getByRole("switch", { name: `Show CPU on ${MACBOOK.name}` }));
    await waitFor(() => expect(bar.setup().displays[0].widgets).toEqual(MACBOOK.widgets!.map(({ id }) => ({ id, enabled: id !== "cpu" }))));
    await reopen(view);
    expect(within(await capsules(MACBOOK.name)).getByRole("switch", { name: `Show CPU on ${MACBOOK.name}` })).not.toBeChecked();
    await user.click(screen.getByRole("button", { name: "Use Nimble’s capsules" }));
    await waitFor(() => expect(bar.setup().displays[0].widgets).toBeUndefined());
    await user.click(await screen.findByRole("button", { name: "Undo" }));
    await waitFor(() => expect(bar.setup().displays[0].widgets?.find(({ id }) => id === "cpu")).toEqual({ id: "cpu", enabled: false }));
  });

  it("moves a capsule within its place from the keyboard, says where it went, and keeps the order on reopening", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    const view = open();
    const list = await capsules(MACBOOK.name);
    const grip = within(list).getByRole("button", { name: "Move Memory" });
    expect(grip).toHaveAccessibleDescription("In the order they appear. Drag a handle to move one within its place, or focus it and press the Up or Down arrow key.");
    grip.focus();
    await user.keyboard("{ArrowUp}");
    await waitFor(() => expect(bar.setup().displays[0].widgets?.map(({ id }) => id)).toEqual(
      ["memory", "workspaces", "frontApp", "cpu", "ai", "battery", "volume", "clock"]));
    expect(await screen.findByText("Memory moved above CPU.")).toBeInTheDocument();
    await waitFor(() => expect(within(list).getByRole("button", { name: "Move Memory" })).toHaveFocus());
    await reopen(view);
    expect(within(await capsules(MACBOOK.name)).getAllByRole("switch").map((control) => control.getAttribute("aria-label"))).toEqual(
      ["Front app", "AI usage", "Workspaces", "Memory", "CPU", "Battery", "Volume", "Clock"].map((name) => `Show ${name} on ${MACBOOK.name}`));
  });

  it("moves a capsule by dragging its handle, and leaves the order alone when the drag is cancelled", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    open();
    const list = await capsules(MACBOOK.name);
    const grip = within(list).getByRole("button", { name: "Move Battery" });
    await user.pointer([{ keys: "[MouseLeft>]", target: grip, coords: { clientY: 0 } }, { target: grip, coords: { clientY: -10 } }]);
    await user.keyboard("{Escape}");
    await user.pointer({ keys: "[/MouseLeft]", target: grip });
    expect(bar.requests.filter((request) => request.display?.widgets)).toHaveLength(0);
    await user.pointer([{ keys: "[MouseLeft>]", target: grip, coords: { clientY: 0 } }, { target: grip, coords: { clientY: -10 } }]);
    expect(within(list).getAllByRole("switch").slice(3).map((control) => control.getAttribute("aria-label"))).toEqual(
      ["Battery", "CPU", "Memory", "Volume", "Clock"].map((name) => `Show ${name} on ${MACBOOK.name}`));
    await user.pointer({ keys: "[/MouseLeft]", target: grip });
    await waitFor(() => expect(bar.setup().displays[0].widgets?.map(({ id }) => id)).toEqual(
      ["battery", "workspaces", "frontApp", "cpu", "ai", "memory", "volume", "clock"]));
    expect(await screen.findByText("Battery moved above CPU.")).toBeInTheDocument();
  });

  it("keeps a capsule in its place: the first and last in a place go no further", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    open();
    const list = await capsules(MACBOOK.name);
    within(list).getByRole("button", { name: "Move CPU" }).focus();
    await user.keyboard("{ArrowUp}");
    expect(await screen.findByText("CPU is already first in Right.")).toBeInTheDocument();
    within(list).getByRole("button", { name: "Move AI usage" }).focus();
    await user.keyboard("{ArrowDown}");
    expect(await screen.findByText("AI usage is already last in Left.")).toBeInTheDocument();
    expect(within(list).queryByRole("button", { name: "Move Workspaces" })).toBeNull();
    expect(bar.requests.filter((request) => request.display?.widgets)).toHaveLength(0);
  });

  it("keeps a capsule's place in the order when it is switched off and on", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    open();
    const list = await capsules(MACBOOK.name);
    within(list).getByRole("button", { name: "Move Clock" }).focus();
    await user.keyboard("{ArrowUp}");
    const order = ["cpu", "workspaces", "frontApp", "memory", "ai", "battery", "clock", "volume"];
    await waitFor(() => expect(bar.setup().displays[0].widgets?.map(({ id }) => id)).toEqual(order));
    await user.click(within(list).getByRole("switch", { name: `Show Clock on ${MACBOOK.name}` }));
    await waitFor(() => expect(bar.setup().displays[0].widgets?.find(({ id }) => id === "clock")?.enabled).toBe(false));
    await user.click(within(list).getByRole("switch", { name: `Show Clock on ${MACBOOK.name}` }));
    await waitFor(() => expect(bar.setup().displays[0].widgets?.find(({ id }) => id === "clock")?.enabled).toBe(true));
    expect(bar.setup().displays[0].widgets?.map(({ id }) => id)).toEqual(order);
  });

  it("opens AI usage in a dialog that hands focus back on Escape", async () => {
    const user = userEvent.setup();
    backend(ownerSetup());
    open();
    const configure = within(await capsules(MACBOOK.name)).getByRole("button", { name: "Configure AI usage" });
    expect(screen.getByText("Uses the network")).toBeInTheDocument();
    await user.click(configure);
    const dialog = screen.getByRole("dialog", { name: "AI usage" });
    expect(within(dialog).getByRole("radiogroup", { name: "Show" })).toBeInTheDocument();
    expect(within(dialog).getByRole("combobox", { name: "Check every" })).toBeInTheDocument();
    expect(within(dialog).getByRole("button", { name: "Add account" })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(configure).toHaveFocus();
  });

  it("leaves out AI usage where this system doesn't draw it", async () => {
    backend({ ...ownerSetup(), capsules: ["frontApp", "workspaces", "cpu", "memory", "battery", "volume", "clock"] });
    open();
    const list = await capsules(MACBOOK.name);
    expect(within(list).queryByRole("switch", { name: `Show AI usage on ${MACBOOK.name}` })).toBeNull();
    expect(screen.queryByRole("button", { name: "Configure AI usage" })).toBeNull();
  });

  it("asks for the macOS menu bar setting and opens it", async () => {
    const user = userEvent.setup();
    const { bar } = backend({ ...ownerSetup(), menuBarAutoHide: false });
    open();
    await user.click(await screen.findByRole("button", { name: "Open System Settings" }));
    expect(bar.requests).toContainEqual({ openMenuBarSettings: true });
  });

  it("leaves out the macOS menu bar notice on Linux", async () => {
    backend({ ...ownerSetup(), menuBarAutoHide: false });
    open({ kind: "bar" }, { platform: "linux", wayland: true, bar: { showsBar: true, menuBar: false, reservesSpace: true } });
    await presets(MACBOOK.name);
    expect(screen.queryByRole("button", { name: "Open System Settings" })).toBeNull();
  });

  it("turns layout changes off and on, and picks their style and how long they stay", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    open();
    await user.click(await screen.findByRole("radio", { name: "All layouts" }));
    await waitFor(() => expect(bar.setup().layoutNotice).toEqual({ enabled: true, style: "all", stayMs: 1500 }));
    expect(screen.getByText(/^Tiles, Accordion, Scrolling and Zones drop/)).toBeInTheDocument();
    const stays = screen.getByRole("slider", { name: "Stays for" });
    for (const value of ["1700", "1900", "2500"]) fireEvent.change(stays, { target: { value } });
    await waitFor(() => expect(bar.setup().layoutNotice.stayMs).toBe(2500));
    expect(bar.requests.filter((request) => request.layoutNotice?.stayMs !== undefined && request.layoutNotice.stayMs !== 1500)).toHaveLength(1);
    await user.click(screen.getByRole("switch", { name: "Show layout changes" }));
    await waitFor(() => expect(screen.queryByRole("radiogroup", { name: "Style" })).toBeNull());
    expect(bar.setup().layoutNotice.enabled).toBe(false);
  });

  it("names the preset each display shows in the menu", async () => {
    backend(threeDisplaySetup());
    open();
    expect(await screen.findByText("On · 2 presets")).toBeInTheDocument();
  });
});

describe("the Displays page's Workspace bar card", () => {
  beforeEach(() => localStorage.clear());

  it("describes the display's bar and opens the bar page with that display selected", async () => {
    const user = userEvent.setup();
    backend(threeDisplaySetup());
    open({ kind: "displays", display: STUDIO.id });
    const card = await screen.findByRole("region", { name: "Workspace bar" });
    await waitFor(() => expect(card).toHaveTextContent("Rail · Outer side"));
    expect(card).toHaveTextContent("Only this display. Other external displays use Nimble.");
    expect(card).toHaveTextContent("Shows Workspaces, Front app, CPU, Memory, Volume, Clock and AI usage.");
    await user.click(within(card).getByRole("button", { name: "Open Workspace bar" }));
    expect(await screen.findByRole("heading", { name: STUDIO.name, level: 2 })).toBeInTheDocument();
    expect(within(await presets(STUDIO.name)).getByRole("radio", { name: "Rail" })).toBeChecked();
  });

  it("says when the bar is off on every display", async () => {
    backend({ ...ownerSetup(), enabled: false });
    open({ kind: "displays", display: MACBOOK.id });
    expect(await screen.findByText("Off on every display.")).toBeInTheDocument();
  });
});
