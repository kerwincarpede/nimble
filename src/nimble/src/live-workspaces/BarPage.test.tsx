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

function snapshotOf(setup: FakeBarSettings): WorkspaceSnapshot {
  return {
    folder: "/n", revision: "r1", upgraded: false, upgradeError: null, problem: null, notice: null, benches: [], overlay: "",
    workspaces: [], tiling: { layout: "tiles" }, leaderKeys: [],
    status: { ownership: "manager", enabled: true, permission: true, displays: mapDisplays(setup) },
  };
}

function backend(setup: FakeBarSettings) {
  const bar = mockBarSettings(setup);
  const snapshot = snapshotOf(setup);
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

async function reopen(view: ReturnType<typeof open>, start?: Page) {
  view.unmount();
  return open(start);
}

type Bar = ReturnType<typeof mockBarSettings>;

const themes = (name: string) => screen.findByRole("radiogroup", { name: `Theme for ${name}` });
const capsules = async (name: string) => {
  await themes(name);
  return screen.findByRole("group", { name: `What shows on ${name}` });
};
const part = (name: string) => screen.getByRole("region", { name });
const column = (shows: HTMLElement, name: string) => within(shows).getByRole("list", { name });
const places = (shows: HTMLElement) => within(shows).getAllByRole("heading").map((heading) => heading.textContent);
const names = (list: HTMLElement) => within(list).getAllByRole("switch").map((control) => control.getAttribute("aria-label")!.replace(/^Show (.+) on .+$/, "$1"));
const fake = (bar: Bar, id: string) => bar.setup().displays.find((display) => display.id === id)!;
const saved = (bar: Bar, id: string, theme = "monolith") => (fake(bar, id).shows?.[theme] ?? [])
  .map(({ id: capsule, enabled, zone }) => `${capsule}:${zone}${enabled ? "" : ":off"}`);
const HELP = "Drag a handle to move a capsule up, down or to another side, or click it to choose where.";

function place(shows: HTMLElement, name: string, left: number) {
  const list = column(shows, name);
  const section = list.closest("section")!;
  section.getBoundingClientRect = () => ({ left, right: left + 280, top: 0, bottom: 400, width: 280, height: 400, x: left, y: 0, toJSON: () => ({}) });
  return list;
}

describe("the Workspace bar page", () => {
  beforeEach(() => {
    localStorage.clear();
    resetSettings({ aiUsage: { accounts: [] } });
  });

  it("selects a display on the map and shows its heading, theme and capsules", async () => {
    const user = userEvent.setup();
    backend(ownerSetup());
    open();
    expect(await screen.findByRole("heading", { name: MACBOOK.name, level: 2 })).toBeInTheDocument();
    expect(screen.getByText("Choose a theme for each display. Tiled windows leave room for the bar.")).toBeInTheDocument();
    await user.click(await screen.findByRole("button", { name: HISENSE.name }));
    expect(await screen.findByRole("heading", { name: HISENSE.name, level: 2 })).toBeInTheDocument();
    const group = await themes(HISENSE.name);
    expect(within(group).getAllByRole("radio").map((tile) => tile.getAttribute("aria-label"))).toEqual(["Monolith", "Ember", "Halo"]);
    expect(within(group).getByRole("radio", { name: "Monolith" })).toBeChecked();
    expect(within(group).getByRole("radio", { name: "Monolith" })).toHaveAccessibleDescription("Obsidian and smoked glass Default");
    expect(within(group).getByRole("radio", { name: "Ember" })).toHaveAccessibleDescription("Warm slanted segments");
    expect(part("Theme and place")).toHaveTextContent("Monolith · the default for external displays");
    expect(within(await capsules(HISENSE.name)).getByRole("switch", { name: `Show CPU on ${HISENSE.name}` })).toBeChecked();
  });

  it("lays out the map, then the theme and layout changes beside the selected display's settings", async () => {
    backend(ownerSetup());
    open();
    await themes(MACBOOK.name);
    const map = screen.getByRole("region", { name: "Your displays" });
    const left = ["Theme", "Layout changes"].map(part);
    expect(left[0].parentElement).toBe(left[1].parentElement);
    const side = screen.getByRole("complementary", { name: MACBOOK.name });
    expect(left[0].parentElement?.nextElementSibling).toBe(side);
    expect(map.compareDocumentPosition(left[0]) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    const parts = ["Theme and place", "Monolith colours", "What shows"].map((name) => within(side).getByRole("region", { name }));
    expect(parts[0].compareDocumentPosition(parts[1]) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(parts[1].compareDocumentPosition(parts[2]) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Choose capsules…" })).toBeNull();
    expect(within(part("What shows")).getByRole("group", { name: `What shows on ${MACBOOK.name}` })).toBeInTheDocument();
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
    expect(screen.getByRole("region", { name: "Your displays" })).toHaveTextContent("No bar");
    expect(within(await themes(MACBOOK.name)).getByRole("radio", { name: "Ember" })).toBeInTheDocument();
    expect(within(await capsules(MACBOOK.name)).getByRole("switch", { name: `Show Clock on ${MACBOOK.name}` })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Turn on" }));
    await waitFor(() => expect(bar.setup().enabled).toBe(true));
    expect(await screen.findByRole("switch", { name: "Show the Workspace bar" })).toBeChecked();
  });

  it("chooses a theme at once, keeps it on reopening, and undoes a change", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    const view = open({ kind: "bar", display: HISENSE.id });
    await user.click(within(await themes(HISENSE.name)).getByRole("radio", { name: "Ember" }));
    await waitFor(() => expect(bar.requests).toContainEqual({ display: { id: HISENSE.id, preset: "ember" } }));
    expect(await screen.findByText(`${HISENSE.name} uses Ember.`)).toBeInTheDocument();
    await reopen(view, { kind: "bar", display: HISENSE.id });
    expect(within(await themes(HISENSE.name)).getByRole("radio", { name: "Ember" })).toBeChecked();
    expect(within(await themes(HISENSE.name)).getByRole("radio", { name: "Monolith" })).not.toBeChecked();
    expect(part("Theme and place")).toHaveTextContent("Ember · its own theme");
    expect(part("Theme and place")).toHaveTextContent("Other external displays use Monolith.");
    expect(part("Ember colours")).toBeInTheDocument();
    expect(within(part("Theme and place")).queryByRole("button", { name: "Undo" })).toBeNull();
    await user.click(within(screen.getByRole("radiogroup", { name: "Position" })).getByRole("radio", { name: "Bottom" }));
    await waitFor(() => expect(bar.requests).toContainEqual({ display: { id: HISENSE.id, position: "bottom" } }));
    expect(await screen.findByText(`${HISENSE.name} has Ember at the bottom.`)).toBeInTheDocument();
    await user.click(within(part("Theme and place")).getByRole("button", { name: "Undo" }));
    await waitFor(() => expect(fake(bar, HISENSE.id).own).toEqual({ preset: "ember" }));
    expect(await screen.findByText("Theme change undone.")).toBeInTheDocument();
  });

  it("does nothing when the theme a display already uses is chosen", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    open({ kind: "bar", display: HISENSE.id });
    await user.click(within(await themes(HISENSE.name)).getByRole("radio", { name: "Monolith" }));
    expect(bar.requests.filter((request) => request.display)).toEqual([]);
    expect(within(part("Theme and place")).queryByRole("button", { name: "Undo" })).toBeNull();
    expect(part("Theme and place")).toHaveTextContent("Monolith · the default for external displays");
  });

  it("says a display has its own theme only when it differs from the default for its kind", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    open({ kind: "bar", display: MACBOOK.id });
    const group = await themes(MACBOOK.name);
    expect(within(group).getByRole("radio", { name: "Monolith" })).toBeChecked();
    expect(part("Theme and place")).toHaveTextContent("Monolith · the default for built-in displays with a notch");
    expect(screen.queryByRole("button", { name: "Use the default" })).toBeNull();
    expect(screen.queryByRole("button", { name: /^Make .+ the default$/ })).toBeNull();
    await user.click(within(group).getByRole("radio", { name: "Ember" }));
    await waitFor(() => expect(fake(bar, MACBOOK.id).own).toEqual({ preset: "ember" }));
    expect(part("Theme and place")).toHaveTextContent("Ember · its own theme");
    expect(part("Theme and place")).toHaveTextContent("Other built-in displays with a notch use Monolith.");
    expect(screen.getByRole("button", { name: "Use the default" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Make Ember the default" })).toBeInTheDocument();
  });

  it("makes a display's choice the default for its kind, undoes that, and goes back to the default", async () => {
    const user = userEvent.setup();
    const { bar } = backend(threeDisplaySetup());
    open({ kind: "bar", display: STUDIO.id });
    expect(within(await themes(STUDIO.name)).getByRole("radio", { name: "Monolith" })).toBeChecked();
    expect(part("Theme and place")).toHaveTextContent("Monolith · its own theme");
    expect(part("Theme and place")).toHaveTextContent("Other external displays use Monolith.");
    await user.click(screen.getByRole("button", { name: "Make Monolith the default" }));
    await waitFor(() => expect(bar.setup().rules.external).toEqual({ preset: "monolith", position: "outer" }));
    expect(await screen.findByText("Monolith is now the default for external displays.")).toBeInTheDocument();
    expect(part("Theme and place")).toHaveTextContent("Monolith · the default for external displays");
    expect(screen.queryByRole("button", { name: "Use the default" })).toBeNull();
    await user.click(within(part("Theme and place")).getByRole("button", { name: "Undo" }));
    await waitFor(() => expect(bar.setup().rules.external).toEqual({ preset: "monolith", position: "top" }));
    await waitFor(() => expect(fake(bar, STUDIO.id).own).toEqual({ preset: "monolith", position: "outer" }));
    await user.click(await screen.findByRole("button", { name: "Use the default" }));
    await waitFor(() => expect(fake(bar, STUDIO.id).own).toBeUndefined());
    expect(await screen.findByText(`${STUDIO.name} uses the default again.`)).toBeInTheDocument();
    expect(within(screen.getByRole("radiogroup", { name: "Position" })).getByRole("radio", { name: "Top" })).toBeChecked();
  });

  it("remembers a palette for each theme and restores the original colours", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    const view = open();
    const group = await themes(MACBOOK.name);
    const monolith = screen.getByRole("radiogroup", { name: "Monolith palette" });
    expect(within(monolith).getAllByRole("radio").map((radio) => radio.textContent)).toEqual(["Original", "Lagoon", "Iris", "Glacier", "Orchid", "Lichen"]);
    expect(within(monolith).getByRole("radio", { name: "Original" })).toBeChecked();
    await user.click(within(monolith).getByRole("radio", { name: "Lagoon" }));
    await waitFor(() => expect(bar.requests).toContainEqual({ palette: { skin: "monolith", name: "Lagoon" } }));
    await user.click(within(group).getByRole("radio", { name: "Ember" }));
    const ember = await screen.findByRole("radiogroup", { name: "Ember palette" });
    expect(within(ember).getAllByRole("radio")).toHaveLength(7);
    await user.click(within(ember).getByRole("radio", { name: "Saffron" }));
    await waitFor(() => expect(bar.setup().palettes).toEqual({ monolith: "Lagoon", ember: "Saffron", halo: "", focus: "ember" }));
    expect(part("Ember colours")).toHaveTextContent("Drawn in Ember’s accent on every display.");
    await reopen(view);
    expect(within(await screen.findByRole("radiogroup", { name: "Ember palette" })).getByRole("radio", { name: "Saffron" })).toBeChecked();
    await user.click(screen.getByRole("radio", { name: "Original" }));
    await waitFor(() => expect(bar.setup().palettes?.ember).toBe(""));
    await user.click(within(await themes(MACBOOK.name)).getByRole("radio", { name: "Monolith" }));
    expect(within(await screen.findByRole("radiogroup", { name: "Monolith palette" })).getByRole("radio", { name: "Lagoon" })).toBeChecked();
    expect(part("Monolith colours")).toHaveTextContent("Drawn in Ember’s accent. Choose a palette here to use Monolith’s.");
  });

  it("offers Halo in the gallery with its drawing, and its six palettes and focus for dark and light", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    open();
    const group = await themes(MACBOOK.name);
    const tile = within(group).getByRole("radio", { name: "Halo" });
    expect(tile).toHaveAccessibleDescription("A centred island of icons");
    expect(tile.querySelector("svg.bp-sample[data-skin='halo']")).toBeTruthy();
    expect(tile.querySelector(".bp-shape")).toBeTruthy();
    await user.click(tile);
    await waitFor(() => expect(bar.requests).toContainEqual(expect.objectContaining({ display: expect.objectContaining({ preset: "halo" }) })));
    const halo = await screen.findByRole("radiogroup", { name: "Halo palette" });
    expect(within(halo).getAllByRole("radio").map((radio) => radio.textContent)).toEqual(["Original", "Orchid", "Dusk", "Frost", "Moss", "Graphite"]);
    const slider = screen.getByRole("slider", { name: "Halo focus opacity" });
    expect(slider).toHaveValue("50");
    expect(part("Halo colours")).toHaveTextContent("75% on light.");
    await user.click(within(halo).getByRole("radio", { name: "Frost" }));
    await waitFor(() => expect(bar.requests).toContainEqual({ palette: { skin: "halo", name: "Frost" } }));
    fireEvent.change(slider, { target: { value: "40" } });
    expect(part("Halo colours")).not.toHaveTextContent("on light");
    await waitFor(() => expect(bar.setup().focusOpacity).toEqual({ halo: 40 }));
  });

  it("shows each theme's focus opacity and saves a new one once the slider settles", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    const view = open();
    await themes(MACBOOK.name);
    const monolith = screen.getByRole("slider", { name: "Monolith focus opacity" });
    expect(monolith).toHaveAttribute("min", "10");
    expect(monolith).toHaveAttribute("max", "100");
    expect(monolith).toHaveAttribute("step", "5");
    expect(monolith).toHaveValue("90");
    expect(part("Monolith colours")).toHaveTextContent("Uses the Focus highlight colour.");
    for (const value of ["80", "70", "60"]) fireEvent.change(monolith, { target: { value } });
    expect(part("Monolith colours")).toHaveTextContent("60%");
    expect(bar.requests.filter((request) => request.focusOpacity)).toEqual([]);
    await waitFor(() => expect(bar.requests.filter((request) => request.focusOpacity)).toEqual([{ focusOpacity: { skin: "monolith", opacity: 60 } }]));
    await user.click(screen.getByRole("button", { name: HISENSE.name }));
    await user.click(within(await themes(HISENSE.name)).getByRole("radio", { name: "Ember" }));
    const ember = await screen.findByRole("slider", { name: "Ember focus opacity" });
    expect(ember).toHaveValue("55");
    fireEvent.change(ember, { target: { value: "35" } });
    await waitFor(() => expect(bar.setup().focusOpacity).toEqual({ monolith: 60, ember: 35 }));
    await reopen(view);
    await themes(MACBOOK.name);
    expect(screen.getByRole("slider", { name: "Monolith focus opacity" })).toHaveValue("60");
  });

  it("tries a theme on the display above while its tile is pointed at, and goes back after", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    open();
    const group = await themes(MACBOOK.name);
    const map = screen.getByRole("region", { name: "Your displays" });
    expect(map).toHaveTextContent(`${MACBOOK.name}MainMonolith`);
    await user.hover(within(group).getByRole("radio", { name: "Ember" }));
    expect(map).toHaveTextContent("Trying Ember");
    expect(map.querySelector('main.workspace-bar[data-skin="ember"]')).not.toBeNull();
    await user.unhover(group);
    expect(map).not.toHaveTextContent("Trying");
    expect(map.querySelector('main.workspace-bar[data-skin="ember"]')).toBeNull();
    await user.hover(within(group).getByRole("radio", { name: "Monolith" }));
    expect(map).not.toHaveTextContent("Trying");
    expect(bar.requests.filter((request) => request.display)).toEqual([]);
  });

  it("moves through the themes with Arrow keys", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    open({ kind: "bar", display: HISENSE.id });
    const monolith = within(await themes(HISENSE.name)).getByRole("radio", { name: "Monolith" });
    expect(monolith).toHaveAttribute("tabindex", "0");
    monolith.focus();
    await user.keyboard("{ArrowRight}");
    await waitFor(() => expect(bar.requests).toContainEqual({ display: { id: HISENSE.id, preset: "ember" } }));
    expect(within(await themes(HISENSE.name)).getByRole("radio", { name: "Ember" })).toHaveFocus();
  });

  it("offers every position, and Outer side only beside another display", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    const view = open({ kind: "bar", display: HISENSE.id });
    await themes(HISENSE.name);
    const position = screen.getByRole("radiogroup", { name: "Position" });
    expect(within(position).getAllByRole("radio").map((radio) => radio.textContent)).toEqual(["Top", "Bottom", "Left", "Right", "Outer side"]);
    expect(within(position).getByRole("radio", { name: "Top" })).toBeChecked();
    expect(within(position).getByRole("radio", { name: "Outer side" })).toHaveAccessibleDescription("The side away from your other displays");
    await user.click(within(position).getByRole("radio", { name: "Right" }));
    await waitFor(() => expect(bar.requests).toContainEqual({ display: { id: HISENSE.id, position: "right" } }));
    expect(await screen.findByText(`${HISENSE.name} has Monolith on the right.`)).toBeInTheDocument();
    await user.click(within(await themes(HISENSE.name)).getByRole("radio", { name: "Ember" }));
    await waitFor(() => expect(bar.requests).toContainEqual({ display: { id: HISENSE.id, preset: "ember", position: "right" } }));
    expect(await screen.findByText(`${HISENSE.name} uses Ember.`)).toBeInTheDocument();
    expect(within(position).getByRole("radio", { name: "Right" })).toBeChecked();
    view.unmount();
    backend({ ...ownerSetup(), displays: [{ ...MACBOOK, own: { preset: "monolith", position: "outer" } }] });
    open();
    const single = await screen.findByRole("radiogroup", { name: "Position" });
    expect(within(single).getAllByRole("radio").map((radio) => radio.textContent)).toEqual(["Top", "Bottom", "Left", "Right"]);
    expect(within(single).getByRole("radio", { name: "Left" })).toBeChecked();
    expect(screen.getByText("Choose how the bar looks. Tiled windows leave room for it.")).toBeInTheDocument();
  });

  it("says why a theme or position this desktop can't place is unavailable, and won't choose it", async () => {
    const user = userEvent.setup();
    const { bar } = backend({ ...topOnlySetup(), files: [{ id: "sidebar", name: "Sidebar", position: "left" }] });
    open({ kind: "bar", display: "HDMI-1" });
    const group = await themes(HISENSE.name);
    expect(await screen.findByText("This desktop shows the Workspace bar only at the top, so this display uses Monolith at the top.")).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Your displays" })).toHaveTextContent("Shown at the top");
    const sidebar = within(group).getByRole("radio", { name: "Sidebar" });
    expect(sidebar).toHaveAttribute("aria-disabled", "true");
    expect(sidebar).toHaveAccessibleDescription("This desktop shows the Workspace bar only at the top.");
    expect(within(sidebar).getByText("Unavailable")).toBeInTheDocument();
    await user.click(sidebar);
    expect(bar.requests.filter((request) => request.display)).toEqual([]);
    const left = within(screen.getByRole("radiogroup", { name: "Position" })).getByRole("radio", { name: "Left" });
    expect(left).toBeDisabled();
    expect(left).toHaveAccessibleDescription("This desktop shows the Workspace bar only at the top.");
    await user.click(within(group).getByRole("radio", { name: "Ember" }));
    await waitFor(() => expect(bar.requests).toContainEqual({ display: { id: "HDMI-1", preset: "ember" } }));
    expect(await screen.findByText(`${HISENSE.name} uses Ember, at the top.`)).toBeInTheDocument();
  });

  it("lists theme files with Open presets folder, and the files Nimble skipped", async () => {
    const user = userEvent.setup();
    const { bar } = backend({
      ...ownerSetup(), files: [{ id: "night", name: "Night", position: "top" }],
      problems: [{ file: "broken.toml", message: "line 12, edge must be top, bottom, left, right or outer." }],
    });
    open();
    const group = await themes(MACBOOK.name);
    const theme = part("Theme");
    expect(within(theme).getByRole("heading", { name: "Your themes" })).toBeInTheDocument();
    expect(within(group).getByRole("radio", { name: "Night" })).toHaveAccessibleDescription("presets/night.toml");
    expect(within(group).getByRole("radio", { name: "broken.toml, can’t be read" })).toHaveAttribute("aria-disabled", "true");
    expect(screen.getByText(/Nimble skipped/)).toHaveTextContent("Nimble skipped presets/broken.toml: line 12, edge must be top, bottom, left, right or outer.");
    expect(theme).toHaveTextContent("Put another theme file in the presets folder.");
    await user.click(within(group).getByRole("radio", { name: "Night" }));
    await waitFor(() => expect(bar.requests).toContainEqual({ display: { id: MACBOOK.id, preset: "night" } }));
    expect(await screen.findByText("Set in the file")).toBeInTheDocument();
    expect(screen.queryByRole("radiogroup", { name: "Position" })).toBeNull();
    expect(screen.queryByRole("region", { name: /colours$/ })).toBeNull();
    expect(within(group).queryByRole("button", { name: "Open presets folder" })).toBeNull();
    await user.click(within(theme).getByRole("button", { name: "Open presets folder" }));
    expect(bar.requests).toContainEqual({ revealPresetsFolder: true });
  });

  it("asks to put a theme file in the folder when there are none", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    open();
    await themes(MACBOOK.name);
    expect(within(part("Theme")).queryByRole("heading", { name: "Your themes" })).toBeNull();
    expect(screen.getByText(/Put a theme file in the/)).toHaveTextContent("Put a theme file in the presets folder and it shows here.");
    await user.click(screen.getByRole("button", { name: "Open presets folder" }));
    await waitFor(() => expect(bar.requests).toContainEqual({ revealPresetsFolder: true }));
  });

  it("switches a capsule off for one display, and brings back the theme's capsules with Undo", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    const view = open();
    const shows = await capsules(MACBOOK.name);
    expect(places(shows)).toEqual(["Left", "Right"]);
    expect(names(column(shows, "Left"))).toEqual(["Front app", "AI usage"]);
    expect(names(column(shows, "Right"))).toEqual(["CPU", "Workspaces", "Memory", "Battery", "Volume", "Clock"]);
    await user.click(within(shows).getByRole("switch", { name: `Show CPU on ${MACBOOK.name}` }));
    await waitFor(() => expect(saved(bar, MACBOOK.id)).toEqual([
      "frontApp:start", "ai:start", "cpu:end:off", "workspaces:end", "memory:end", "battery:end", "volume:end", "clock:end",
    ]));
    await reopen(view);
    expect(within(await capsules(MACBOOK.name)).getByRole("switch", { name: `Show CPU on ${MACBOOK.name}` })).not.toBeChecked();
    await user.click(within(part("What shows")).getByRole("button", { name: "Use Monolith’s capsules" }));
    await waitFor(() => expect(fake(bar, MACBOOK.id).shows?.monolith).toBeUndefined());
    const undo = await within(part("What shows")).findByRole("button", { name: "Undo" });
    expect(undo).toHaveFocus();
    expect(screen.getByText(`${MACBOOK.name} shows Monolith’s capsules again.`)).toBeInTheDocument();
    expect(names(column(await capsules(MACBOOK.name), "Right"))).toEqual(["Workspaces", "CPU", "Memory", "Battery", "Volume", "Clock"]);
    await user.click(undo);
    await waitFor(() => expect(fake(bar, MACBOOK.id).shows?.monolith?.find(({ id }) => id === "cpu")).toEqual({ id: "cpu", enabled: false, zone: "end" }));
  });

  it("moves Clock to the left from the keyboard, says where it went, and keeps it there on reopening", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    const view = open();
    const shows = await capsules(MACBOOK.name);
    const grip = within(shows).getByRole("button", { name: "Move Clock" });
    expect(grip).toHaveAccessibleDescription(HELP);
    grip.focus();
    await user.keyboard("{ArrowRight}");
    expect(await screen.findByText("Clock can’t move further right.")).toBeInTheDocument();
    await user.keyboard("{ArrowLeft}");
    await waitFor(() => expect(fake(bar, MACBOOK.id).shows?.monolith?.find(({ id }) => id === "clock")).toEqual({ id: "clock", enabled: true, zone: "start" }));
    expect(await screen.findByText("Clock moved to Left, third of 3.")).toBeInTheDocument();
    await waitFor(() => expect(within(shows).getByRole("button", { name: "Move Clock" })).toHaveFocus());
    expect(names(column(shows, "Left"))).toEqual(["Front app", "AI usage", "Clock"]);
    await user.keyboard("{ArrowUp}{ArrowUp}");
    expect(await screen.findByText("Clock is now first of 3 in Left.")).toBeInTheDocument();
    await waitFor(() => expect(saved(bar, MACBOOK.id).slice(0, 3)).toEqual(["clock:start", "frontApp:start", "ai:start"]));
    await user.keyboard("{ArrowUp}");
    expect(await screen.findByText("Clock is already first in Left.")).toBeInTheDocument();
    await reopen(view);
    const again = await capsules(MACBOOK.name);
    expect(names(column(again, "Left"))).toEqual(["Clock", "Front app", "AI usage"]);
    expect(names(column(again, "Right"))).toEqual(["CPU", "Workspaces", "Memory", "Battery", "Volume"]);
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
    await waitFor(() => expect(fake(bar, HISENSE.id).shows?.monolith?.find(({ id }) => id === "battery")).toEqual({ id: "battery", enabled: true, zone: "start" }));
    expect(await screen.findByText("Battery moved to Left, third of 3.")).toBeInTheDocument();
    expect(names(column(shows, "Left"))).toEqual(["Front app", "AI usage", "Battery"]);
  });

  it("moves a capsule from its menu without dragging or arrow keys", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    open({ kind: "bar", display: HISENSE.id });
    const shows = await capsules(HISENSE.name);
    await user.click(within(shows).getByRole("button", { name: "Move Clock" }));
    const menu = screen.getByRole("menu", { name: "Move Clock" });
    expect(within(menu).getAllByRole("menuitem").map((item) => item.textContent)).toEqual(["Move up↑", "Move down↓", "Move to Left", "Move to Centre←"]);
    expect(within(menu).getByRole("menuitem", { name: /^Move down/ })).toBeDisabled();
    await user.click(within(menu).getByRole("menuitem", { name: /^Move to Centre/ }));
    await waitFor(() => expect(fake(bar, HISENSE.id).shows?.monolith?.find(({ id }) => id === "clock")?.zone).toBe("centre"));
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
    const order = ["frontApp:start", "ai:start", "cpu:end", "workspaces:end", "memory:end", "battery:end", "clock:end", "volume:end"];
    await waitFor(() => expect(saved(bar, MACBOOK.id)).toEqual(order));
    await user.click(within(shows).getByRole("switch", { name: `Show Clock on ${MACBOOK.name}` }));
    await waitFor(() => expect(saved(bar, MACBOOK.id)).toContain("clock:end:off"));
    await user.click(within(shows).getByRole("switch", { name: `Show Clock on ${MACBOOK.name}` }));
    await waitFor(() => expect(saved(bar, MACBOOK.id)).toContain("clock:end"));
    expect(saved(bar, MACBOOK.id)).toEqual(order);
  });

  it("puts every capsule back where its theme puts it with the reset", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    open({ kind: "bar", display: HISENSE.id });
    const shows = await capsules(HISENSE.name);
    expect(within(part("What shows")).queryByRole("button", { name: "Use Monolith’s capsules" })).toBeNull();
    within(shows).getByRole("button", { name: "Move Clock" }).focus();
    await user.keyboard("{ArrowLeft}{ArrowLeft}");
    await waitFor(() => expect(names(column(shows, "Left"))).toContain("Clock"));
    await user.click(await within(part("What shows")).findByRole("button", { name: "Use Monolith’s capsules" }));
    await waitFor(() => expect(fake(bar, HISENSE.id).shows?.monolith).toBeUndefined());
    await waitFor(() => expect(names(column(shows, "Right"))).toContain("Clock"));
    expect(names(column(shows, "Left"))).toEqual(["Front app", "AI usage"]);
  });

  it("shows a rail's places from top to bottom, and a place with nothing in it as somewhere to drop", async () => {
    const user = userEvent.setup();
    backend(threeDisplaySetup());
    open({ kind: "bar", display: STUDIO.id });
    const shows = await capsules(STUDIO.name);
    expect(places(shows)).toEqual(["Top", "Middle", "Bottom"]);
    expect(names(column(shows, "Middle"))).toEqual(["Workspaces"]);
    within(shows).getByRole("button", { name: "Move Workspaces" }).focus();
    await user.keyboard("{ArrowRight}");
    expect(await screen.findByText("Workspaces moved to Bottom, first of 6.")).toBeInTheDocument();
    await waitFor(() => expect(within(column(shows, "Middle")).getByText("Drag a capsule here")).toBeInTheDocument());
  });

  it("shows a centre on an external display and only two sides round a notch", async () => {
    backend(ownerSetup());
    const view = open({ kind: "bar", display: HISENSE.id });
    const external = await capsules(HISENSE.name);
    expect(places(external)).toEqual(["Left", "Centre", "Right"]);
    expect(names(column(external, "Centre"))).toEqual(["Workspaces"]);
    view.unmount();
    backend({ ...ownerSetup(), displays: [{ ...MACBOOK, shows: undefined }, HISENSE] });
    open({ kind: "bar", display: MACBOOK.id });
    const notched = await capsules(MACBOOK.name);
    expect(places(notched)).toEqual(["Left", "Right"]);
    expect(names(column(notched, "Right"))[0]).toBe("Workspaces");
  });

  it("draws a notch on an external display at the top, and only there", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    open({ kind: "bar", display: HISENSE.id });
    await themes(HISENSE.name);
    const place = part("Theme and place");
    const notch = within(place).getByRole("switch", { name: "Draw a notch" });
    expect(notch).not.toBeChecked();
    expect(notch).toBeEnabled();
    expect(place).toHaveTextContent("Draws a notch at the top and splits the Workspaces around it, as on a MacBook.");
    await user.click(notch);
    await waitFor(() => expect(bar.requests).toContainEqual({ display: { id: HISENSE.id, drawnNotch: true } }));
    expect(fake(bar, HISENSE.id).drawnNotch).toBe(true);
    expect(within(place).getByRole("switch", { name: "Draw a notch" })).toBeChecked();
    const shows = await capsules(HISENSE.name);
    await waitFor(() => expect(places(shows)).toEqual(["Left", "Right"]));
    expect(names(column(shows, "Right"))[0]).toBe("Workspaces");
    await user.click(within(screen.getByRole("radiogroup", { name: "Position" })).getByRole("radio", { name: "Bottom" }));
    await waitFor(() => expect(fake(bar, HISENSE.id).own).toEqual({ preset: "monolith", position: "bottom" }));
    const off = within(place).getByRole("switch", { name: "Draw a notch" });
    expect(off).toBeDisabled();
    expect(off).not.toBeChecked();
    expect(place).toHaveTextContent("Only for a bar at the top.");
  });

  it("offers no notch choice on a display with a notch of its own", async () => {
    backend(ownerSetup());
    open({ kind: "bar", display: MACBOOK.id });
    await themes(MACBOOK.name);
    const place = part("Theme and place");
    expect(within(place).queryByRole("group", { name: "Notch" })).toBeNull();
    expect(within(place).queryByRole("switch", { name: "Draw a notch" })).toBeNull();
  });

  it("keeps each theme's own arrangement on a display when switching themes and back", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    open({ kind: "bar", display: HISENSE.id });
    const group = await themes(HISENSE.name);
    await user.click(within(group).getByRole("radio", { name: "Ember" }));
    await waitFor(() => expect(fake(bar, HISENSE.id).own).toEqual({ preset: "ember" }));
    const shows = await capsules(HISENSE.name);
    expect(places(shows)).toEqual(["Left", "Centre", "Right"]);
    within(shows).getByRole("button", { name: "Move Clock" }).focus();
    await user.keyboard("{ArrowLeft}{ArrowLeft}");
    await waitFor(() => expect(fake(bar, HISENSE.id).shows?.ember?.find(({ id }) => id === "clock")?.zone).toBe("start"));
    expect(fake(bar, HISENSE.id).shows?.monolith).toBeUndefined();
    expect(within(part("What shows")).getByRole("button", { name: "Use Ember’s capsules" })).toBeInTheDocument();
    await user.click(within(group).getByRole("radio", { name: "Monolith" }));
    await waitFor(async () => expect(names(column(await capsules(HISENSE.name), "Right"))).toContain("Clock"));
    expect(within(part("What shows")).queryByRole("button", { name: /capsules$/ })).toBeNull();
    await user.click(within(group).getByRole("radio", { name: "Ember" }));
    await waitFor(async () => expect(names(column(await capsules(HISENSE.name), "Left"))).toContain("Clock"));
  });

  it("brings back the previous theme with its own capsules when a choice is undone", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    open();
    const group = await themes(MACBOOK.name);
    await user.click(within(group).getByRole("radio", { name: "Ember" }));
    expect(await screen.findByText(`${MACBOOK.name} uses Ember.`)).toBeInTheDocument();
    await waitFor(async () => expect(names(column(await capsules(MACBOOK.name), "Right"))).toEqual(["Workspaces", "CPU", "Memory", "Battery", "Volume", "Clock"]));
    await user.click(within(part("Theme and place")).getByRole("button", { name: "Undo" }));
    await waitFor(() => expect(fake(bar, MACBOOK.id).own?.preset).toBe("monolith"));
    expect(fake(bar, MACBOOK.id).shows).toEqual(MACBOOK.shows);
    await waitFor(async () => expect(names(column(await capsules(MACBOOK.name), "Right"))).toEqual(["CPU", "Workspaces", "Memory", "Battery", "Volume", "Clock"]));
    expect(within(await themes(MACBOOK.name)).getByRole("radio", { name: "Monolith" })).toBeChecked();
  });

  it("steps back through the themes you browsed without stacking messages", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    open({ kind: "bar", display: HISENSE.id });
    const group = await themes(HISENSE.name);
    const card = part("Theme and place");
    const own = () => fake(bar, HISENSE.id).own?.preset;
    expect(within(card).queryByRole("button", { name: "Undo" })).toBeNull();
    for (const name of ["Ember", "Monolith", "Ember"]) await user.click(within(group).getByRole("radio", { name }));
    await waitFor(() => expect(own()).toBe("ember"));
    expect(screen.getAllByText(/^HISENSE uses /)).toHaveLength(1);
    expect(within(card).getByRole("status")).toHaveTextContent(`${HISENSE.name} uses Ember.`);
    expect(screen.queryByRole("button", { name: "Dismiss" })).toBeNull();
    await user.click(within(card).getByRole("button", { name: "Undo" }));
    await waitFor(() => expect(own()).toBe("monolith"));
    await user.click(within(card).getByRole("button", { name: "Undo" }));
    await waitFor(() => expect(own()).toBe("ember"));
    await user.click(within(card).getByRole("button", { name: "Undo" }));
    await waitFor(() => expect(own()).toBeUndefined());
    expect(within(card).queryByRole("button", { name: "Undo" })).toBeNull();
    expect(screen.getByRole("complementary", { name: HISENSE.name })).toHaveFocus();
  });

  it("offers Undo only on the display that changed", async () => {
    const user = userEvent.setup();
    backend(ownerSetup());
    open({ kind: "bar", display: HISENSE.id });
    await user.click(within(await themes(HISENSE.name)).getByRole("radio", { name: "Ember" }));
    expect(screen.getByRole("button", { name: "Undo" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: `${MACBOOK.name}, main display` }));
    await themes(MACBOOK.name);
    expect(screen.queryByRole("button", { name: "Undo" })).toBeNull();
    await user.click(screen.getByRole("button", { name: HISENSE.name }));
    await themes(HISENSE.name);
    expect(screen.getByRole("button", { name: "Undo" })).toBeInTheDocument();
  });

  it("still reports a theme that couldn't be saved, with nothing to undo", async () => {
    const user = userEvent.setup();
    const { handler } = mockBarSettings(ownerSetup());
    const snapshot = snapshotOf(ownerSetup());
    mockCommands({
      live_workspace_request: ({ request }) => request.kind === "status" ? snapshot.status : snapshot,
      bar_settings: (request) => {
        if (request.display) throw "settings.toml can’t be saved.";
        return handler(request);
      },
      runtime_request: () => ({ revision: "r1" }) as never,
      ai_usage: () => usage(),
    });
    open({ kind: "bar", display: HISENSE.id });
    await user.click(within(await themes(HISENSE.name)).getByRole("radio", { name: "Ember" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("settings.toml can’t be saved.");
    await waitFor(() => expect(screen.queryByRole("button", { name: "Undo" })).toBeNull());
    expect(screen.queryByText(`${HISENSE.name} uses Ember.`)).toBeNull();
    await waitFor(() => expect(within(screen.getByRole("radiogroup", { name: `Theme for ${HISENSE.name}` })).getByRole("radio", { name: "Monolith" })).toBeChecked());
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
    await themes(MACBOOK.name);
    expect(screen.queryByRole("button", { name: "Open System Settings" })).toBeNull();
  });

  it("sums up layout changes, and picks their style and how long they stay in a dialog", async () => {
    const user = userEvent.setup();
    const { bar } = backend(ownerSetup());
    open();
    await themes(MACBOOK.name);
    const card = part("Layout changes");
    expect(within(card).getByRole("switch", { name: "Show layout changes" })).toBeChecked();
    expect(card).toHaveTextContent("Drop · stays 1.5 s");
    expect(screen.queryByRole("radiogroup", { name: "Style" })).toBeNull();
    const change = within(card).getByRole("button", { name: "Change…" });
    await user.click(change);
    const dialog = screen.getByRole("dialog", { name: "Layout changes" });
    expect(within(dialog).getByRole("radio", { name: "Drop" })).toBeChecked();
    await user.click(within(dialog).getByRole("radio", { name: "All layouts" }));
    await waitFor(() => expect(bar.setup().layoutNotice).toEqual({ enabled: true, style: "all", stayMs: 1500 }));
    expect(within(dialog).getByText(/^Tiles, Accordion, Scrolling and Zones drop/)).toBeInTheDocument();
    const stays = within(dialog).getByRole("slider", { name: "Stays for" });
    for (const value of ["1700", "1900", "2500"]) fireEvent.change(stays, { target: { value } });
    await waitFor(() => expect(bar.setup().layoutNotice.stayMs).toBe(2500));
    expect(bar.requests.filter((request) => request.layoutNotice?.stayMs !== undefined && request.layoutNotice.stayMs !== 1500)).toHaveLength(1);
    await user.click(within(dialog).getByRole("button", { name: "Done" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(change).toHaveFocus();
    expect(card).toHaveTextContent("All layouts · stays 2.5 s");
    await user.click(within(card).getByRole("switch", { name: "Show layout changes" }));
    await waitFor(() => expect(bar.setup().layoutNotice.enabled).toBe(false));
    expect(card).toHaveTextContent("Off. Show the new layout at the notch when a Workspace changes layout.");
    expect(within(card).getByRole("button", { name: "Change…" })).toBeDisabled();
  });

  it("names the theme each display shows in the menu", async () => {
    backend({ ...ownerSetup(), displays: [MACBOOK, { ...HISENSE, own: { preset: "ember" } }] });
    const view = open();
    expect(await screen.findByText("On · 2 themes")).toBeInTheDocument();
    view.unmount();
    backend(threeDisplaySetup());
    open();
    expect(await screen.findByText("On · Monolith")).toBeInTheDocument();
  });
});

describe("the Displays page's Workspace bar card", () => {
  beforeEach(() => localStorage.clear());

  it("describes the display's bar and opens the bar page with that display selected", async () => {
    const user = userEvent.setup();
    backend({ ...threeDisplaySetup(), displays: [{ ...STUDIO, own: { preset: "ember", position: "outer" } }, MACBOOK, HISENSE] });
    open({ kind: "displays", display: STUDIO.id });
    const card = await screen.findByRole("region", { name: "Workspace bar" });
    await waitFor(() => expect(card).toHaveTextContent("Ember · Outer side"));
    expect(card).toHaveTextContent("Only this display. Other external displays use Monolith.");
    expect(card).toHaveTextContent("Shows Front app, AI usage, Workspaces, CPU, Memory, Battery, Volume and Clock.");
    await user.click(within(card).getByRole("button", { name: "Open Workspace bar" }));
    expect(await screen.findByRole("heading", { name: STUDIO.name, level: 2 })).toBeInTheDocument();
    expect(within(await themes(STUDIO.name)).getByRole("radio", { name: "Ember" })).toBeChecked();
  });

  it("says when the bar is off on every display", async () => {
    backend({ ...ownerSetup(), enabled: false });
    open({ kind: "displays", display: MACBOOK.id });
    expect(await screen.findByText("Off on every display.")).toBeInTheDocument();
  });
});
