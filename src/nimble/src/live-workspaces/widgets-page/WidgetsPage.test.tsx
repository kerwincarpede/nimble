import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import { resetSettings } from "../../runtime/settingStore";
import { barBackend, NO_BAR, openWorkspaces, type FakeBar } from "../../test/barPages";
import { HISENSE, MACBOOK, ownerSetup, STUDIO, threeDisplaySetup } from "../../test/mockBarSettings";

const board = (name: string) => screen.findByRole("region", { name: `Widgets on ${name}` });
const row = (name: string) => screen.getByRole("group", { name });
const map = () => screen.getByRole("region", { name: "Your displays" });
const menu = () => screen.findByRole("navigation", { name: "Workspaces page" });
const fake = (bar: FakeBar, id: string) => bar.setup().displays.find((display) => display.id === id)!;
const hidden = (bar: FakeBar, id: string) => fake(bar, id).widgets?.filter(({ enabled }) => !enabled).map(({ id: widget }) => widget) ?? [];
const sent = (bar: FakeBar) => bar.requests.filter((request) => Object.values(request).some((value) => value !== undefined));

beforeEach(() => {
  localStorage.clear();
  resetSettings({ aiUsage: { accounts: [] }, github: { repositories: [] }, highlight: { enabled: true } });
});

describe("the Widgets entry", () => {
  it("sits after Themes and says how many widgets show and what is set up", async () => {
    resetSettings({ aiUsage: { accounts: [] }, github: { repositories: ["octo/nimble"] }, highlight: { enabled: true } });
    barBackend(ownerSetup());
    openWorkspaces({ kind: "displays", display: null });
    const nav = await menu();
    await waitFor(() => expect(within(nav).getByRole("button", { name: /^Widgets/ })).toHaveTextContent(/\d+ shown · GitHub set up/));
    const entries = within(nav).getAllByRole("button").map((button) => button.textContent ?? "");
    expect(entries[entries.findIndex((text) => text.startsWith("Themes")) + 1]).toMatch(/^Widgets/);
  });

  it("is missing where the desktop shows no Workspace bar", async () => {
    barBackend({ ...ownerSetup(), cannotShow: true });
    openWorkspaces({ kind: "displays", display: null }, NO_BAR);
    const nav = await menu();
    await waitFor(() => expect(within(nav).getByRole("button", { name: /^Themes/ })).toHaveTextContent("Monolith"));
    expect(within(nav).queryByRole("button", { name: /^Widgets/ })).toBeNull();
  });
});

describe("arranging a display's widgets", () => {
  it("hides widgets on one display, undoes one change at a time, and goes back to the theme's widgets", async () => {
    const user = userEvent.setup();
    const bar = barBackend(ownerSetup());
    openWorkspaces({ kind: "widgets", display: HISENSE.id });
    const panel = await board(HISENSE.name);
    expect(panel).not.toHaveTextContent("Changed");
    await user.click(within(panel).getByRole("button", { name: "Hide CPU" }));
    await waitFor(() => expect(hidden(bar, HISENSE.id)).toContain("cpu"));
    await user.click(within(panel).getByRole("button", { name: "Hide Clock" }));
    await waitFor(() => expect(hidden(bar, HISENSE.id)).toEqual(expect.arrayContaining(["cpu", "clock"])));
    expect(panel).toHaveTextContent("Changed");
    expect(fake(bar, MACBOOK.id).widgets?.every(({ enabled }) => enabled) ?? true).toBe(true);

    await user.click(within(panel).getByRole("button", { name: `Undo change on ${HISENSE.name}` }));
    await waitFor(() => expect(hidden(bar, HISENSE.id)).not.toContain("clock"));
    expect(hidden(bar, HISENSE.id)).toContain("cpu");

    await user.click(within(panel).getByRole("button", { name: "Use Monolith’s widgets" }));
    await waitFor(() => expect(fake(bar, HISENSE.id).widgets).toBeUndefined());
    expect(await screen.findByText(`${HISENSE.name} shows Monolith’s widgets again.`)).toBeInTheDocument();
    expect(panel).toHaveFocus();
    await user.click(within(panel).getByRole("button", { name: `Undo change on ${HISENSE.name}` }));
    await waitFor(() => expect(hidden(bar, HISENSE.id)).toContain("cpu"));
  });

  it("picks the display on the map, and keeps each display's own Undo", async () => {
    const user = userEvent.setup();
    const bar = barBackend(ownerSetup());
    openWorkspaces({ kind: "widgets", display: HISENSE.id });
    await user.click(within(await board(HISENSE.name)).getByRole("button", { name: "Hide CPU" }));
    await waitFor(() => expect(hidden(bar, HISENSE.id)).toContain("cpu"));
    expect(map()).toHaveTextContent("Changed");
    await user.click(within(map()).getByRole("button", { name: `${MACBOOK.name}, main display` }));
    const other = await board(MACBOOK.name);
    expect(within(other).queryByRole("button", { name: /^Undo/ })).toBeNull();
    await user.click(within(map()).getByRole("button", { name: HISENSE.name }));
    expect(within(await board(HISENSE.name)).getByRole("button", { name: `Undo change on ${HISENSE.name}` })).toBeInTheDocument();
  });

  it("moves a widget with the keyboard and keeps one to a single display", async () => {
    const user = userEvent.setup();
    const bar = barBackend({ ...ownerSetup(), displays: [MACBOOK, {
      ...HISENSE, notch: "notch", widgets: [{ id: "frontApp", enabled: true }, { id: "battery", enabled: true, zone: "start" }, { id: "clock", enabled: true, zone: "centre" }],
    }] });
    openWorkspaces({ kind: "widgets", display: HISENSE.id });
    const panel = await board(HISENSE.name);
    const sides = () => Object.fromEntries((fake(bar, HISENSE.id).widgets ?? []).flatMap(({ id, zone }) => zone ? [[id, zone]] : []));
    within(panel).getByRole("button", { name: "Move Battery" }).focus();
    await user.keyboard("{ArrowRight}");
    await waitFor(() => expect(sides()).toEqual({ battery: "centre", clock: "centre" }));

    await user.click(within(panel).getByRole("button", { name: "Move CPU" }));
    await user.click(within(panel).getByRole("menuitemradio", { name: `Show only on ${MACBOOK.name}` }));
    await waitFor(() => expect(bar.setup().widgetDisplays).toEqual({ cpu: MACBOOK.name }));
    await user.click(within(panel).getByRole("button", { name: `Undo change on ${HISENSE.name}` }));
    await waitFor(() => expect(bar.setup().widgetDisplays).toEqual({}));
  });

  it("puts a widget back on only the displays that showed it when where it shows is undone", async () => {
    const user = userEvent.setup();
    const bar = barBackend(ownerSetup());
    openWorkspaces({ kind: "widgets", display: HISENSE.id });
    const panel = await board(HISENSE.name);
    const shown = () => bar.status().displays.map(({ whatShows }) => whatShows.find(({ id }) => id === "network")?.enabled);
    const choose = async (option: string) => {
      await user.click(within(panel).getByRole("button", { name: "Move Network" }));
      await user.click(within(panel).getByRole("menuitemradio", { name: option }));
    };
    const undo = () => user.click(within(panel).getByRole("button", { name: `Undo change on ${HISENSE.name}` }));
    await user.click(within(panel).getByRole("button", { name: "Show Network" }));
    await waitFor(() => expect(shown()).toEqual([false, true]));
    const lists = bar.status().widgetLists;
    await choose(`Show only on ${MACBOOK.name}`);
    await waitFor(() => expect(shown()).toEqual([true, false]));
    await undo();
    await waitFor(() => expect(shown()).toEqual([false, true]));
    await choose(`Show only on ${HISENSE.name}`);
    await waitFor(() => expect(bar.setup().widgetDisplays).toEqual({ network: HISENSE.name }));
    await choose("Show on every display");
    await waitFor(() => expect(shown()).toEqual([true, true]));
    await undo();
    await waitFor(() => expect(bar.setup().widgetDisplays).toEqual({ network: HISENSE.name }));
    await undo();
    await waitFor(() => expect(bar.setup().widgetDisplays).toEqual({}));
    expect(shown()).toEqual([false, true]);
    expect(bar.status().widgetLists).toEqual(lists);
  });

  it("keeps a widget to its one display again when hiding it there is undone", async () => {
    const user = userEvent.setup();
    const bar = barBackend({ ...ownerSetup(), widgetDisplays: { cpu: HISENSE.name } });
    openWorkspaces({ kind: "widgets", display: HISENSE.id });
    const panel = await board(HISENSE.name);
    await user.click(within(panel).getByRole("button", { name: "Hide CPU" }));
    await waitFor(() => expect(bar.setup().widgetDisplays).toEqual({}));
    await user.click(within(panel).getByRole("button", { name: `Undo change on ${HISENSE.name}` }));
    await waitFor(() => expect(bar.setup().widgetDisplays).toEqual({ cpu: HISENSE.name }));
    expect(hidden(bar, HISENSE.id)).not.toContain("cpu");
  });
});

describe("setting up widgets", () => {
  it("sets a widget up only from the board, even while it's hidden, and comes back to it", async () => {
    const user = userEvent.setup();
    barBackend(ownerSetup());
    openWorkspaces({ kind: "widgets" });
    const panel = await board(MACBOOK.name);
    expect(screen.queryByRole("group", { name: "GitHub" })).toBeNull();
    expect(screen.queryByRole("group", { name: "AI usage" })).toBeNull();
    expect(screen.queryByRole("button", { name: /^Set up/ })).toBeNull();
    const notShown = within(panel).getByRole("region", { name: "Not shown" });
    const configure = within(notShown).getByRole("button", { name: "Configure GitHub" });
    await user.click(configure);
    const dialog = screen.getByRole("dialog", { name: "GitHub" });
    await user.click(within(dialog).getByRole("button", { name: "Done" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(configure).toHaveFocus();

    await user.click(within(panel).getByRole("button", { name: "Configure AI usage" }));
    expect(screen.getByRole("dialog", { name: "AI usage" })).toBeInTheDocument();
  });

  it("offers no AI usage set-up where the system has no AI usage widget", async () => {
    resetSettings({ aiUsage: { accounts: [{ id: "claude", provider: "claude" }] }, github: { repositories: [] }, highlight: { enabled: true } });
    barBackend({ ...ownerSetup(), capsules: ["frontApp", "workspaces", "cpu", "memory", "battery", "volume", "clock", "github"] });
    openWorkspaces({ kind: "widgets", open: "aiUsage" });
    const panel = await board(MACBOOK.name);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(within(panel).queryByRole("button", { name: "Configure AI usage" })).toBeNull();
    expect(within(panel).getByRole("button", { name: "Configure GitHub" })).toBeInTheDocument();
    expect(within(await menu()).getByRole("button", { name: /^Widgets/ })).not.toHaveTextContent("set up");
  });

  it("drops a bar request for a widget this system lacks, so a later dialog hands focus back to its own button", async () => {
    const user = userEvent.setup();
    barBackend({ ...ownerSetup(), capsules: ["frontApp", "workspaces", "cpu", "memory", "battery", "volume", "clock", "github"] });
    openWorkspaces({ kind: "widgets", open: "aiUsage" });
    const panel = await board(MACBOOK.name);
    const configure = within(panel).getByRole("button", { name: "Configure GitHub" });
    await user.click(configure);
    await user.click(within(screen.getByRole("dialog", { name: "GitHub" })).getByRole("button", { name: "Done" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(configure).toHaveFocus();
  });

  it("opens AI usage's settings when the bar asks, over the page, and then focuses the widget", async () => {
    const user = userEvent.setup();
    barBackend(ownerSetup());
    openWorkspaces({ kind: "widgets", open: "aiUsage" });
    expect(await screen.findByRole("dialog", { name: "AI usage" })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(within(await board(MACBOOK.name)).getByRole("button", { name: "Configure AI usage" })).toHaveFocus();
  });

  it("hides one widget's percentage from its dialog on every display, keeps that on reopening, and undoes a visit in one step", async () => {
    const user = userEvent.setup();
    const bar = barBackend(ownerSetup());
    const view = openWorkspaces({ kind: "widgets" });
    const panel = await board(MACBOOK.name);
    const toggle = () => within(row("Percentages")).getByRole("switch", { name: "Show percentages" });
    await user.click(within(panel).getByRole("button", { name: "Configure CPU" }));
    const dialog = screen.getByRole("dialog", { name: "CPU" });
    expect(toggle()).toBeChecked();
    await user.click(toggle());
    expect(await screen.findByText("CPU no longer shows its percentage.")).toBeInTheDocument();
    expect(sent(bar)).toEqual([{ widgetPercentages: { widget: "cpu", shown: false } }]);
    for (const each of map().querySelectorAll("main.workspace-bar")) {
      const reading = (name: RegExp) => within(each as HTMLElement).queryByRole("button", { name, hidden: true });
      expect(reading(/^CPU: /)?.textContent ?? "").not.toContain("%");
      if (reading(/^Battery: /)) expect(reading(/^Battery: /)!.textContent).toContain("%");
    }
    await user.click(within(dialog).getByRole("button", { name: "Done" }));
    expect(within(panel).getByRole("button", { name: "Configure CPU" })).toHaveFocus();

    view.unmount();
    openWorkspaces({ kind: "widgets" });
    const again = await board(MACBOOK.name);
    await user.click(within(again).getByRole("button", { name: "Configure Battery" }));
    expect(toggle()).toBeChecked();
    await user.click(within(screen.getByRole("dialog", { name: "Battery" })).getByRole("button", { name: "Done" }));
    await user.click(within(again).getByRole("button", { name: "Configure CPU" }));
    expect(toggle()).not.toBeChecked();
    await user.click(toggle());
    await user.click(toggle());
    await user.click(toggle());
    await waitFor(() => expect(bar.setup().widgetPercentages).toEqual({ cpu: true }));
    await user.click(within(row("Percentages")).getByRole("button", { name: "Undo percentages change" }));
    await waitFor(() => expect(bar.setup().widgetPercentages).toEqual({ cpu: false }));
    expect(toggle()).not.toBeChecked();
    expect(within(row("Percentages")).queryByRole("button", { name: /^Undo/ })).toBeNull();
  });

  it("starts every widget from the old single Percentages setting and keeps it for the widgets left alone", async () => {
    const user = userEvent.setup();
    const bar = barBackend({ ...ownerSetup(), showPercentages: false });
    openWorkspaces({ kind: "widgets" });
    const panel = await board(MACBOOK.name);
    const toggle = () => within(row("Percentages")).getByRole("switch", { name: "Show percentages" });
    for (const widget of ["CPU", "Memory", "Battery", "Volume"]) {
      await user.click(within(panel).getByRole("button", { name: `Configure ${widget}` }));
      expect(toggle()).not.toBeChecked();
      await user.click(within(screen.getByRole("dialog", { name: widget })).getByRole("button", { name: "Done" }));
    }
    await user.click(within(panel).getByRole("button", { name: "Configure Battery" }));
    await user.click(toggle());
    await waitFor(() => expect(bar.setup().widgetPercentages).toEqual({ battery: true }));
    expect(bar.setup().showPercentages).toBe(false);
  });

  it("gives only the widgets with settings a dialog, and AI usage's has its accounts and its percentages", async () => {
    const user = userEvent.setup();
    barBackend(ownerSetup());
    openWorkspaces({ kind: "widgets" });
    const panel = await board(MACBOOK.name);
    for (const widget of ["Clock", "Front app", "Workspaces"]) expect(within(panel).queryByRole("button", { name: `Configure ${widget}` })).toBeNull();
    const notShown = within(panel).getByRole("region", { name: "Not shown" });
    expect(within(notShown).queryByRole("button", { name: "Configure Network" })).toBeNull();
    await user.click(within(panel).getByRole("button", { name: "Configure AI usage" }));
    const dialog = screen.getByRole("dialog", { name: "AI usage" });
    expect(within(dialog).getByRole("switch", { name: "Show percentages" })).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Done" }));
    await user.click(within(notShown).getByRole("button", { name: "Configure GitHub" }));
    expect(within(screen.getByRole("dialog", { name: "GitHub" })).queryByRole("switch", { name: "Show percentages" })).toBeNull();
  });

  it("says what a widget's percentage measures, and where the number stays once it is hidden", async () => {
    const user = userEvent.setup();
    barBackend(ownerSetup());
    openWorkspaces({ kind: "widgets" });
    await user.click(within(await board(MACBOOK.name)).getByRole("button", { name: "Configure AI usage" }));
    const toggle = within(row("Percentages")).getByRole("switch", { name: "Show percentages" });
    expect(toggle).toHaveAccessibleDescription("What’s left on your accounts shows as a percentage in the bar on every display.");
    await user.click(toggle);
    await waitFor(() => expect(toggle).toHaveAccessibleDescription("AI usage shows no number in the bar on any display. Its panel still does."));
  });

  it("greys out a widget's percentages under a theme that shows none", async () => {
    const user = userEvent.setup();
    const bar = barBackend({ ...ownerSetup(), theme: "halo" });
    openWorkspaces({ kind: "widgets" });
    await user.click(within(await board(MACBOOK.name)).getByRole("button", { name: "Configure Volume" }));
    const toggle = within(row("Percentages")).getByRole("switch", { name: "Show percentages" });
    expect(toggle).toBeDisabled();
    expect(toggle).toHaveAccessibleDescription("Halo shows no numbers in the bar.");
    await user.click(toggle);
    expect(bar.requests.filter((request) => request.widgetPercentages !== undefined)).toEqual([]);
  });
});

describe("reaching Widgets from elsewhere", () => {
  it("opens Widgets with the display picked from its bar card on the Displays page", async () => {
    const user = userEvent.setup();
    barBackend({ ...threeDisplaySetup(), theme: "ember" });
    openWorkspaces({ kind: "displays", display: STUDIO.id });
    const card = await screen.findByRole("region", { name: "Workspace bar" });
    await user.click(within(card).getByRole("button", { name: "Open Widgets" }));
    expect(await board(STUDIO.name)).toBeInTheDocument();
    expect(within(map()).getByRole("button", { name: STUDIO.name })).toHaveAttribute("aria-pressed", "true");
  });

  it("leaves Themes without widget controls", async () => {
    barBackend(ownerSetup());
    openWorkspaces({ kind: "themes", display: HISENSE.id });
    await screen.findByRole("radiogroup", { name: "Theme" });
    expect(screen.queryByRole("group", { name: "Widgets" })).toBeNull();
    expect(screen.queryByRole("switch", { name: "Show percentages" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Arrange widgets" })).toBeNull();
  });
});
