import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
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

const presets = (name: string) => screen.findByRole("radiogroup", { name: `Theme for ${name}` });
const capsules = async (name: string) => {
  await presets(name);
  if (!screen.queryByRole("dialog", { name: "What shows" })) await userEvent.click(screen.getByRole("button", { name: "Choose capsules…" }));
  return screen.findByRole("group", { name: `What shows on ${name}` });
};
const closeCapsules = () => userEvent.click(within(screen.getByRole("dialog", { name: "What shows" })).getByRole("button", { name: "Done" }));
const column = (shows: HTMLElement, name: string) => within(shows).getByRole("list", { name });
const names = (list: HTMLElement) => within(list).getAllByRole("switch").map((control) => control.getAttribute("aria-label")!.replace(/^Show (.+) on .+$/, "$1"));
const saved = (bar: ReturnType<typeof mockBarSettings>) => (bar.setup().displays.find(({ widgets }) => widgets)?.widgets ?? [])
  .map(({ id, enabled, zone }) => `${id}:${zone}${enabled ? "" : ":off"}`);
const HELP = "Drag a handle to move a capsule up, down or to another side, or click it to choose where.";

function place(shows: HTMLElement, name: string, left: number) {
  const list = column(shows, name);
  const section = list.closest("section")!;
  section.getBoundingClientRect = () => ({ left, right: left + 280, top: 0, bottom: 400, width: 280, height: 400, x: left, y: 0, toJSON: () => ({}) });
  return list;
}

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
    expect(screen.getByText("Choose a theme for each display. Tiled windows leave room for the bar.")).toBeInTheDocument();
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
    expect(screen.getByText(`${HISENSE.name} has its own theme. Other external displays use Nimble.`)).toBeInTheDocument();
    await user.click(within(await presets(HISENSE.name)).getByRole("radio", { name: "Rail" }));
    expect(await screen.findByText(`${HISENSE.name} uses Rail, on the outer side.`)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Undo" }));
    await waitFor(() => expect(bar.setup().displays.find(({ id }) => id === HISENSE.id)?.own).toEqual({ preset: "strip" }));
  });

  it.each([["full", "Full width"], ["centre-wing", "Centre wing"]] as const)(
    "brings back a %s layout saved before presets when a preset choice is undone",
    async (arrangement, words) => {
      const user = userEvent.setup();
      const hisense = { ...HISENSE, own: { preset: "nimble", position: "top" as const }, arrangement };
      const { bar } = backend({ ...ownerSetup(), displays: [MACBOOK, hisense] });
      open({ kind: "bar", display: HISENSE.id });
      expect(await screen.findByText(`Nimble · ${words}`)).toBeInTheDocument();
      await user.click(within(await presets(HISENSE.name)).getByRole("radio", { name: "Strip" }));
      expect(await screen.findByText(`${HISENSE.name} uses Strip.`)).toBeInTheDocument();
      expect(screen.queryByText(`Nimble · ${words}`)).not.toBeInTheDocument();
      await user.click(screen.getByRole("button", { name: "Undo" }));
      await waitFor(() => expect(bar.requests).toContainEqual({ display: { id: HISENSE.id, layout: arrangement } }));
      expect(await screen.findByText(`Nimble · ${words}`)).toBeInTheDocument();
    },
  );

  it("says a display has its own preset only when it differs from the default for its kind", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    open({ kind: "bar", display: MACBOOK.id });
    const card = await presets(MACBOOK.name);
    await user.click(within(card).getByRole("radio", { name: "Nimble" }));
    await waitFor(() => expect(bar.setup().displays.find(({ id }) => id === MACBOOK.id)?.own).toMatchObject({ preset: "nimble" }));
    expect(within(card).getByRole("radio", { name: "Nimble" })).toBeChecked();
    expect(screen.queryByText(/has its own theme/)).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^Use Nimble on every/ })).not.toBeInTheDocument();
    await user.click(within(card).getByRole("radio", { name: "Card" }));
    expect(await screen.findByText(`${MACBOOK.name} has its own theme. Other built-in displays with a notch use Nimble.`)).toBeInTheDocument();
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

  it("remembers a palette for each theme and restores the original colours", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    const view = open();
    const group = await presets(MACBOOK.name);
    await user.click(within(group).getByRole("radio", { name: "Monolith" }));
    const picker = await screen.findByRole("radiogroup", { name: "Monolith palette" });
    expect(within(picker).getAllByRole("radio")).toHaveLength(6);
    await user.click(within(picker).getByRole("radio", { name: "Lagoon" }));
    await user.click(within(group).getByRole("radio", { name: "Ember" }));
    await user.click(await screen.findByRole("radio", { name: "Saffron" }));
    await waitFor(() => expect(bar.setup().palettes).toEqual({ monolith: "Lagoon", ember: "Saffron", focus: "ember" }));
    await reopen(view);
    expect(await screen.findByRole("radio", { name: "Saffron" })).toBeChecked();
    await user.click(screen.getByRole("radio", { name: "Original" }));
    await waitFor(() => expect(bar.setup().palettes?.ember).toBe(""));
  });

  it("shows every shipped preset with its line, and Card, Islands and Pill at the top or bottom", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    open({ kind: "bar", display: HISENSE.id });
    const group = await presets(HISENSE.name);
    const tiles = within(group).getAllByRole("radio").filter((radio) => !radio.textContent?.startsWith("Use the default"));
    expect(tiles.map((tile) => tile.getAttribute("aria-label"))).toEqual(["Nimble", "Strip", "Card", "Islands", "Pill", "Rail", "Monolith", "Ember"]);
    expect(within(group).getByRole("radio", { name: "Card" })).toHaveAccessibleDescription("One floating glass card");
    expect(within(group).getByRole("radio", { name: "Pill" })).toHaveAccessibleDescription("One small pill");
    expect(within(group).getByRole("radio", { name: "Islands" })).toHaveAccessibleDescription("Three glass islands");
    await user.click(within(group).getByRole("radio", { name: "Islands" }));
    await waitFor(() => expect(bar.requests).toContainEqual({ display: { id: HISENSE.id, preset: "islands" } }));
    const position = await screen.findByRole("radiogroup", { name: "Position" });
    await waitFor(() => expect(within(position).getAllByRole("radio").map((radio) => radio.textContent)).toEqual(["Top", "Bottom"]));
  });

  it("tries a preset on the display above while its tile is pointed at, and goes back after", async () => {
    const user = userEvent.setup();
    backend(ownerSetup());
    open();
    const group = await presets(MACBOOK.name);
    const map = screen.getByRole("region", { name: "Your displays" });
    expect(map).toHaveTextContent(`${MACBOOK.name}MainNimble`);
    await user.hover(within(group).getByRole("radio", { name: "Rail" }));
    expect(map).toHaveTextContent("Trying Rail");
    expect(map.querySelector('main.workspace-bar[data-side="left"]')).not.toBeNull();
    await user.unhover(group);
    expect(map).not.toHaveTextContent("Trying");
    expect(map.querySelector('main.workspace-bar[data-side="left"]')).toBeNull();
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
    expect(await screen.findByText(/Put a theme file in the/)).toHaveTextContent("Put a theme file in the presets folder and it shows here.");
    await user.click(screen.getByRole("button", { name: "Open presets folder" }));
    await waitFor(() => expect(bar.requests).toContainEqual({ revealPresetsFolder: true }));
  });

  it("switches a capsule off for one display, keeps where each sits, and brings back the preset's capsules with Undo", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    const view = open();
    const shows = await capsules(MACBOOK.name);
    expect(within(shows).getAllByRole("heading").map((heading) => heading.textContent)).toEqual(["Left", "At the notch", "Right"]);
    expect(names(column(shows, "Left"))).toEqual(["Front app", "AI usage"]);
    expect(names(column(shows, "At the notch"))).toEqual(["Workspaces"]);
    expect(names(column(shows, "Right"))).toEqual(["CPU", "Memory", "Battery", "Volume", "Clock"]);
    await user.click(within(shows).getByRole("switch", { name: `Show CPU on ${MACBOOK.name}` }));
    await waitFor(() => expect(saved(bar)).toEqual([
      "frontApp:start", "ai:start", "workspaces:centre", "cpu:end:off", "memory:end", "battery:end", "volume:end", "clock:end",
    ]));
    await reopen(view);
    expect(within(await capsules(MACBOOK.name)).getByRole("switch", { name: `Show CPU on ${MACBOOK.name}` })).not.toBeChecked();
    await user.click(screen.getByRole("button", { name: "Use Nimble’s capsules" }));
    await waitFor(() => expect(bar.setup().displays[0].widgets).toBeUndefined());
    const undo = await screen.findByRole("button", { name: "Undo" });
    expect(undo).toHaveFocus();
    expect(screen.getByText(`${MACBOOK.name} shows Nimble’s capsules again.`)).toBeInTheDocument();
    await user.click(undo);
    await waitFor(() => expect(bar.setup().displays[0].widgets?.find(({ id }) => id === "cpu")).toEqual({ id: "cpu", enabled: false, zone: "end" }));
  });

  it("moves Clock to the left from the keyboard, says where it went, and keeps it there on reopening", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    const view = open();
    const shows = await capsules(MACBOOK.name);
    const grip = within(shows).getByRole("button", { name: "Move Clock" });
    expect(grip).toHaveAccessibleDescription(HELP);
    grip.focus();
    await user.keyboard("{ArrowLeft}");
    await waitFor(() => expect(bar.setup().displays[0].widgets?.find(({ id }) => id === "clock")).toEqual({ id: "clock", enabled: true, zone: "start" }));
    expect(await screen.findByText("Clock moved to Left, third of 3.")).toBeInTheDocument();
    await waitFor(() => expect(within(shows).getByRole("button", { name: "Move Clock" })).toHaveFocus());
    expect(names(column(shows, "Left"))).toEqual(["Front app", "AI usage", "Clock"]);
    await user.keyboard("{ArrowUp}{ArrowUp}");
    expect(await screen.findByText("Clock is now first of 3 in Left.")).toBeInTheDocument();
    await waitFor(() => expect(saved(bar).slice(0, 3)).toEqual(["clock:start", "frontApp:start", "ai:start"]));
    await reopen(view);
    const again = await capsules(MACBOOK.name);
    expect(names(column(again, "Left"))).toEqual(["Clock", "Front app", "AI usage"]);
    expect(names(column(again, "Right"))).toEqual(["CPU", "Memory", "Battery", "Volume"]);
  });

  it("keeps a capsule out of a place it can't go, whether dragged, moved from the keyboard or from its menu", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    open();
    const shows = await capsules(MACBOOK.name);
    const notch = place(shows, "At the notch", 300);
    place(shows, "Left", 0);
    place(shows, "Right", 600);
    const grip = within(shows).getByRole("button", { name: "Move Clock" });
    await user.pointer([{ keys: "[MouseLeft>]", target: grip, coords: { clientX: 650, clientY: 10 } }, { target: notch, coords: { clientX: 350, clientY: 10 } }]);
    expect(notch.closest("section")).toHaveAttribute("data-refuse");
    await user.pointer({ keys: "[/MouseLeft]", target: notch, coords: { clientX: 350, clientY: 10 } });
    expect(bar.requests.filter((request) => request.display?.widgets)).toHaveLength(0);
    expect(names(column(shows, "Right"))).toContain("Clock");
    await user.click(within(shows).getByRole("button", { name: "Move Clock" }));
    const menu = screen.getByRole("menu", { name: "Move Clock" });
    expect(within(menu).getAllByRole("menuitem").map((item) => item.textContent)).toEqual(["Move up↑", "Move down↓", "Move to Left←"]);
    await user.keyboard("{Escape}");
    within(shows).getByRole("button", { name: "Move Front app" }).focus();
    await user.keyboard("{ArrowRight}");
    expect(await screen.findByText("Front app moved to Right, first of 6.")).toBeInTheDocument();
    await waitFor(() => expect(saved(bar).slice(0, 3)).toEqual(["ai:start", "workspaces:centre", "frontApp:end"]));
    within(shows).getByRole("button", { name: "Move Workspaces" }).focus();
    await user.keyboard("{ArrowUp}");
    expect(await screen.findByText("Workspaces is already first in At the notch.")).toBeInTheDocument();
  });

  it("moves a capsule to another side by dragging its handle, and leaves it alone when the drag is cancelled", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    open({ kind: "bar", display: HISENSE.id });
    const shows = await capsules(HISENSE.name);
    const left = place(shows, "Left", 0);
    place(shows, "Centre", 300);
    place(shows, "Right", 600);
    const grip = within(shows).getByRole("button", { name: "Move Battery" });
    await user.pointer([{ keys: "[MouseLeft>]", target: grip, coords: { clientX: 650, clientY: 10 } }, { target: left, coords: { clientX: 50, clientY: 500 } }]);
    await user.keyboard("{Escape}");
    await user.pointer({ keys: "[/MouseLeft]", target: grip });
    expect(bar.requests.filter((request) => request.display?.widgets)).toHaveLength(0);
    expect(names(column(shows, "Right"))).toContain("Battery");
    await user.pointer([{ keys: "[MouseLeft>]", target: grip, coords: { clientX: 650, clientY: 10 } }, { target: left, coords: { clientX: 50, clientY: 500 } }]);
    expect(left.closest("section")).toHaveAttribute("data-over");
    expect(names(column(shows, "Right"))).toContain("Battery");
    await user.pointer({ keys: "[/MouseLeft]", target: grip });
    await waitFor(() => expect(bar.setup().displays[1].widgets?.find(({ id }) => id === "battery")).toEqual({ id: "battery", enabled: true, zone: "start" }));
    expect(await screen.findByText("Battery moved to Left, third of 3.")).toBeInTheDocument();
    expect(names(column(shows, "Left"))).toEqual(["Front app", "AI usage", "Battery"]);
  });

  it("moves a capsule from its menu without dragging or arrow keys", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    open({ kind: "bar", display: HISENSE.id });
    const shows = await capsules(HISENSE.name);
    await user.click(within(shows).getByRole("button", { name: "Move Clock" }));
    await user.click(within(screen.getByRole("menu", { name: "Move Clock" })).getByRole("menuitem", { name: /^Move to Centre/ }));
    await waitFor(() => expect(bar.setup().displays[1].widgets?.find(({ id }) => id === "clock")?.zone).toBe("centre"));
    expect(names(column(shows, "Centre"))).toEqual(["Workspaces", "Clock"]);
    expect(within(shows).getByRole("button", { name: "Move Clock" })).toHaveFocus();
  });

  it("keeps a capsule's place when it is switched off and on", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    open();
    const shows = await capsules(MACBOOK.name);
    within(shows).getByRole("button", { name: "Move Clock" }).focus();
    await user.keyboard("{ArrowUp}");
    const order = ["frontApp:start", "ai:start", "workspaces:centre", "cpu:end", "memory:end", "battery:end", "clock:end", "volume:end"];
    await waitFor(() => expect(saved(bar)).toEqual(order));
    await user.click(within(shows).getByRole("switch", { name: `Show Clock on ${MACBOOK.name}` }));
    await waitFor(() => expect(bar.setup().displays[0].widgets?.find(({ id }) => id === "clock")?.enabled).toBe(false));
    await user.click(within(shows).getByRole("switch", { name: `Show Clock on ${MACBOOK.name}` }));
    await waitFor(() => expect(bar.setup().displays[0].widgets?.find(({ id }) => id === "clock")?.enabled).toBe(true));
    expect(saved(bar)).toEqual(order);
  });

  it("puts every capsule back on its preset's side with the reset", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    open({ kind: "bar", display: HISENSE.id });
    const shows = await capsules(HISENSE.name);
    expect(screen.queryByRole("button", { name: "Use Nimble’s capsules" })).toBeNull();
    within(shows).getByRole("button", { name: "Move Clock" }).focus();
    await user.keyboard("{ArrowLeft}{ArrowLeft}");
    await waitFor(() => expect(names(column(shows, "Left"))).toContain("Clock"));
    await user.click(await screen.findByRole("button", { name: "Use Nimble’s capsules" }));
    await waitFor(() => expect(bar.setup().displays[1].widgets).toBeUndefined());
    await waitFor(() => expect(names(column(shows, "Right"))).toContain("Clock"));
    expect(names(column(shows, "Left"))).toEqual(["Front app", "AI usage"]);
  });

  it("shows a rail's places from top to bottom, and a place with nothing in it as somewhere to drop", async () => {
    const user = userEvent.setup();
    backend(threeDisplaySetup());
    open({ kind: "bar", display: STUDIO.id });
    const shows = await capsules(STUDIO.name);
    expect(within(shows).getAllByRole("heading").map((heading) => heading.textContent)).toEqual(["Top", "Middle", "Bottom"]);
    within(shows).getByRole("button", { name: "Move Front app" }).focus();
    await user.keyboard("{ArrowRight}");
    await waitFor(() => expect(within(column(shows, "Middle")).getByText("Drag a capsule here")).toBeInTheDocument());
  });

  it("shows Islands with a centre on an external display and only two sides round the notch", async () => {
    const user = userEvent.setup();
    backend(ownerSetup());
    const view = open({ kind: "bar", display: HISENSE.id });
    await user.click(within(await presets(HISENSE.name)).getByRole("radio", { name: "Islands" }));
    await waitFor(async () => expect(within(await capsules(HISENSE.name)).getAllByRole("heading").map((heading) => heading.textContent)).toEqual(["Left", "Centre", "Right"]));
    view.unmount();
    open({ kind: "bar", display: MACBOOK.id });
    await user.click(within(await presets(MACBOOK.name)).getByRole("radio", { name: "Islands" }));
    await waitFor(async () => expect(within(await capsules(MACBOOK.name)).getAllByRole("heading").map((heading) => heading.textContent)).toEqual(["Left", "Right"]));
  });

  it("keeps each preset's own arrangement on a display when switching presets and back", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    open({ kind: "bar", display: HISENSE.id });
    const group = await presets(HISENSE.name);
    await user.click(within(group).getByRole("radio", { name: "Strip" }));
    await waitFor(async () => expect(within(await capsules(HISENSE.name)).getAllByRole("heading").map((heading) => heading.textContent)).toEqual(["Left", "Centre", "Right"]));
    const shows = await capsules(HISENSE.name);
    within(shows).getByRole("button", { name: "Move Clock" }).focus();
    await user.keyboard("{ArrowLeft}{ArrowLeft}");
    await waitFor(() => expect(bar.setup().displays[1].shows?.strip?.find(({ id }) => id === "clock")?.zone).toBe("start"));
    expect(bar.setup().displays[1].widgets).toBeUndefined();
    await closeCapsules();
    await user.click(within(group).getByRole("radio", { name: "Nimble" }));
    await waitFor(async () => expect(names(column(await capsules(HISENSE.name), "Right"))).toContain("Clock"));
    await closeCapsules();
    await user.click(within(group).getByRole("radio", { name: "Strip" }));
    await waitFor(async () => expect(names(column(await capsules(HISENSE.name), "Left"))).toContain("Clock"));
  });

  it("brings back the previous preset with its own capsules when a choice is undone", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    open();
    const group = await presets(MACBOOK.name);
    await user.click(within(group).getByRole("radio", { name: "Pill" }));
    expect(await screen.findByText(`${MACBOOK.name} uses Pill.`)).toBeInTheDocument();
    const shows = await capsules(MACBOOK.name);
    await waitFor(() => expect(within(shows).getAllByRole("switch").filter((control) => (control as HTMLInputElement).checked || control.getAttribute("aria-checked") === "true")
      .map((control) => control.getAttribute("aria-label"))).toEqual(["Workspaces", "Clock", "AI usage"].map((name) => `Show ${name} on ${MACBOOK.name}`)));
    await closeCapsules();
    await user.click(screen.getByRole("button", { name: "Undo" }));
    await waitFor(() => expect(bar.setup().displays[0].own?.preset).toBe("nimble"));
    expect(bar.setup().displays[0].widgets).toEqual(MACBOOK.widgets);
    const restored = await capsules(MACBOOK.name);
    await waitFor(() => expect(names(column(restored, "Right"))).toEqual(["CPU", "Memory", "Battery", "Volume", "Clock"]));
  });

  it("steps back through the themes you browsed without stacking messages", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    open({ kind: "bar", display: HISENSE.id });
    const group = await presets(HISENSE.name);
    const card = screen.getByRole("region", { name: "Theme" });
    const own = () => bar.setup().displays.find(({ id }) => id === HISENSE.id)?.own?.preset;
    expect(within(card).queryByRole("button", { name: "Undo" })).toBeNull();
    for (const name of ["Islands", "Pill", "Monolith"]) await user.click(within(group).getByRole("radio", { name }));
    await waitFor(() => expect(own()).toBe("monolith"));
    expect(screen.getAllByText(/^HISENSE uses /)).toHaveLength(1);
    expect(within(card).getByRole("status")).toHaveTextContent(`${HISENSE.name} uses Monolith.`);
    expect(screen.queryByRole("button", { name: "Dismiss" })).toBeNull();
    await user.click(within(card).getByRole("button", { name: "Undo" }));
    await waitFor(() => expect(own()).toBe("pill"));
    await user.click(within(card).getByRole("button", { name: "Undo" }));
    await waitFor(() => expect(own()).toBe("islands"));
    await user.click(within(card).getByRole("button", { name: "Undo" }));
    await waitFor(() => expect(own()).toBeUndefined());
    expect(within(card).queryByRole("button", { name: "Undo" })).toBeNull();
    expect(card).toHaveFocus();
  });

  it("offers Undo only on the display that changed", async () => {
    const user = userEvent.setup();
    backend(ownerSetup());
    open({ kind: "bar", display: HISENSE.id });
    await user.click(within(await presets(HISENSE.name)).getByRole("radio", { name: "Strip" }));
    expect(screen.getByRole("button", { name: "Undo" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: `${MACBOOK.name}, main display` }));
    await presets(MACBOOK.name);
    expect(screen.queryByRole("button", { name: "Undo" })).toBeNull();
    await user.click(screen.getByRole("button", { name: HISENSE.name }));
    await presets(HISENSE.name);
    expect(screen.getByRole("button", { name: "Undo" })).toBeInTheDocument();
  });

  it("still reports a theme that couldn't be saved, with nothing to undo", async () => {
    const user = userEvent.setup();
    const { handler } = mockBarSettings(ownerSetup());
    mockCommands({
      live_workspace_request: () => ({
        folder: "/n", revision: "r1", upgraded: false, upgradeError: null, problem: null, notice: null, benches: [], overlay: "",
        workspaces: [], tiling: { layout: "tiles" }, leaderKeys: [],
        status: { ownership: "manager", enabled: true, permission: true, displays: mapDisplays(ownerSetup()) },
      }),
      bar_settings: (request) => {
        if (request.display) throw "settings.toml can’t be saved.";
        return handler(request);
      },
      runtime_request: () => ({ revision: "r1" }) as never,
      ai_usage: () => usage(),
    });
    open({ kind: "bar", display: HISENSE.id });
    await user.click(within(await presets(HISENSE.name)).getByRole("radio", { name: "Strip" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("settings.toml can’t be saved.");
    await waitFor(() => expect(screen.queryByRole("button", { name: "Undo" })).toBeNull());
    expect(screen.queryByText(`${HISENSE.name} uses Strip.`)).toBeNull();
  });

  it("sums up the capsules by side and opens them in a dialog that hands focus back", async () => {
    const user = userEvent.setup();
    backend(ownerSetup());
    open();
    await presets(MACBOOK.name);
    const card = screen.getByRole("region", { name: "What shows" });
    expect(within(card).queryByRole("switch")).toBeNull();
    expect(within(card).getAllByRole("term").map((term) => term.textContent)).toEqual(["Left", "At the notch", "Right"]);
    expect(within(card).getAllByRole("definition").map((shown) => shown.textContent)).toEqual(
      ["Front app, AI usage", "Workspaces", "CPU, Memory, Battery, Volume, Clock"]);
    const choose = within(card).getByRole("button", { name: "Choose capsules…" });
    await user.click(choose);
    const dialog = screen.getByRole("dialog", { name: "What shows" });
    await user.click(within(dialog).getByRole("switch", { name: `Show Workspaces on ${MACBOOK.name}` }));
    await user.click(within(dialog).getByRole("button", { name: "Done" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(choose).toHaveFocus();
    expect(within(card).getAllByRole("definition")[1]).toHaveTextContent("Nothing");
  });

  it("stacks Preset, What shows and Layout changes in one column, with no cards side by side", async () => {
    backend(ownerSetup());
    open();
    await presets(MACBOOK.name);
    const cards = ["Theme", "What shows", "Layout changes"].map((name) => screen.getByRole("region", { name }));
    for (const card of cards) expect(card.closest(".wp-deck")).toBeNull();
    expect(cards[0].compareDocumentPosition(cards[1]) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(cards[1].compareDocumentPosition(cards[2]) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(cards[0].parentElement).toBe(cards[1].parentElement);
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
    expect(screen.queryByRole("dialog", { name: "AI usage" })).toBeNull();
    expect(screen.getByRole("dialog", { name: "What shows" })).toBeInTheDocument();
    expect(configure).toHaveFocus();
  });

  it("labels AI usage's Configure button, and keeps only a gear with the same name when its row is narrow", async () => {
    backend(ownerSetup());
    const view = open();
    const button = within(await capsules(MACBOOK.name)).getByRole("button", { name: "Configure AI usage" });
    expect(button).toHaveTextContent("Configure…");
    view.unmount();
    const width = Object.getOwnPropertyDescriptor(Element.prototype, "clientWidth")!;
    Object.defineProperty(Element.prototype, "clientWidth", { configurable: true, get: () => 308 });
    vi.stubGlobal("ResizeObserver", class { constructor(private run: (entries: unknown[]) => void) {} observe(target: Element) { this.run([{ target, contentRect: { width: 308, height: 100 } }]); } unobserve() {} disconnect() {} });
    try {
      open();
      const gear = await within(await capsules(MACBOOK.name)).findByRole("button", { name: "Configure AI usage" });
      await waitFor(() => expect(gear).not.toHaveTextContent("Configure…"));
      expect(within(await capsules(MACBOOK.name)).getByRole("button", { name: "Configure AI usage" })).toHaveAttribute("title", "Configure…");
    } finally {
      Object.defineProperty(Element.prototype, "clientWidth", width);
      vi.unstubAllGlobals();
    }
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
    expect(screen.getByText("Show the new layout at the notch when a Workspace changes layout.")).toBeInTheDocument();
    expect(bar.setup().layoutNotice.enabled).toBe(false);
  });

  it("names the preset each display shows in the menu", async () => {
    backend(threeDisplaySetup());
    open();
    expect(await screen.findByText("On · 2 themes")).toBeInTheDocument();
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
