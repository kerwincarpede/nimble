import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Host } from "../../app/platform";
import type { BarPosition } from "../../bar/api";
import { THEMES } from "../../bar/themes/themes";
import { resetSettings, setting } from "../../runtime/settingStore";
import {
  HISENSE, MACBOOK, ownerSetup, STUDIO, threeDisplaySetup, topOnlySetup,
} from "../../test/mockBarSettings";
import { setLocale } from "../../test/locale";
import { barBackend, NO_BAR, openWorkspaces, type FakeBar } from "../../test/barPages";
import type { Page } from "../page";

const SHIPPED = Object.keys(THEMES).length;
const TWELVE = Array.from({ length: 12 - SHIPPED }, (_, index) => ({ id: `theme-${index + SHIPPED + 1}`, name: `Theme ${index + SHIPPED + 1}` }));

const backend = barBackend;
const open = (start: Page = { kind: "themes" }, host?: Host) => openWorkspaces(start, host);

type Bar = FakeBar;

const themes = () => screen.findByRole("radiogroup", { name: "Theme" });
const theme = async (name: string) => within(await themes()).getByRole("radio", { name });
const part = (name: string) => screen.getByRole("region", { name });
const row = (name: string) => screen.getByRole("group", { name });
const map = () => screen.getByRole("region", { name: "Your displays" });
const marks = () => within(map()).queryAllByTestId("map-focus");
const fake = (bar: Bar, id: string) => bar.setup().displays.find((display) => display.id === id)!;
const sent = (bar: Bar) => bar.requests.filter((request) => Object.values(request).some((value) => value !== undefined));
const undoDisplay = (name: string) => within(part("What each display shows")).getByRole("button", { name: `Undo change on ${name}` });
const names = (list: HTMLElement) => within(list).getAllByRole("radio").map((card) => card.getAttribute("aria-label"));

beforeEach(() => {
  localStorage.clear();
  resetSettings({ aiUsage: { accounts: [] }, highlight: { enabled: true } });
});

describe("choosing a theme", () => {
  it("chooses one theme for every display, keeps it on reopening, and undoes it", async () => {
    const user = userEvent.setup();
    const bar = backend(ownerSetup());
    const view = open();
    expect(names(await themes())).toEqual(["Monolith", "Ember", "Halo", "Dynamic Capsule", "Overdrive", "Orchid", "Folio", "Transit", "Tide"]);
    expect(await theme("Monolith")).toBeChecked();
    expect(await theme("Ember")).toHaveAccessibleDescription("Warm slanted segments");
    await user.click(await theme("Ember"));
    expect(await screen.findByText("Every display uses Ember.")).toBeInTheDocument();
    expect(sent(bar)).toEqual([{ theme: "ember" }]);
    expect(part("Ember colours")).toBeInTheDocument();
    expect(map().querySelectorAll('main.workspace-bar:not([data-skin="ember"])')).toHaveLength(0);

    view.unmount();
    open();
    expect(await theme("Ember")).toBeChecked();

    await user.click(await theme("Monolith"));
    await user.click(await within(part("Theme")).findByRole("button", { name: "Undo theme change" }));
    expect(await theme("Ember")).toBeChecked();
    await waitFor(() => expect(bar.setup().theme).toBe("ember"));
    expect(part("Theme")).toHaveFocus();
    expect(within(part("Theme")).queryByRole("button", { name: /^Undo/ })).toBeNull();
  });

  it("says each Undo again, even when the words are the same", async () => {
    const user = userEvent.setup();
    backend(ownerSetup());
    open();
    const undo = () => user.click(within(part("Theme")).getByRole("button", { name: "Undo theme change" }));
    await user.click(await theme("Ember"));
    await user.click(await theme("Monolith"));
    await undo();
    const first = await screen.findByText("Change undone.");
    await undo();
    await waitFor(() => expect(first).not.toBeInTheDocument());
    expect(screen.getByText("Change undone.")).toBeInTheDocument();
  });

  it("does nothing when the theme in use is chosen again", async () => {
    const user = userEvent.setup();
    const bar = backend(ownerSetup());
    open();
    await user.click(await theme("Monolith"));
    expect(sent(bar)).toEqual([]);
  });

  it("shows a theme on the map while its card is pointed at or focused, and goes back after", async () => {
    const user = userEvent.setup();
    const bar = backend(ownerSetup());
    open();
    const ember = await theme("Ember");
    const before = marks()[0].getAttribute("style");
    await user.hover(ember);
    expect(map()).toHaveTextContent("Trying Ember");
    expect(map().querySelector('main.workspace-bar[data-skin="ember"]')).not.toBeNull();
    expect(marks()[0].getAttribute("style")).not.toBe(before);
    await user.unhover(await themes());
    expect(map()).not.toHaveTextContent("Trying");
    expect(map().querySelector('main.workspace-bar[data-skin="ember"]')).toBeNull();
    expect(marks()[0]).toHaveAttribute("style", before);
    expect(sent(bar)).toEqual([]);
  });

  it("moves through the themes with the keyboard", async () => {
    const user = userEvent.setup();
    const bar = backend({ ...ownerSetup(), more: TWELVE });
    open();
    const monolith = await theme("Monolith");
    expect(within(await themes()).getAllByRole("radio").filter((card) => card.tabIndex === 0)).toEqual([monolith]);
    monolith.focus();
    await user.keyboard("{ArrowRight}");
    await waitFor(() => expect(bar.setup().theme).toBe("ember"));
    expect(await theme("Ember")).toHaveFocus();
    await user.keyboard("{End}");
    await waitFor(() => expect(bar.setup().theme).toBe("theme-12"));
    expect(await theme("Theme 12")).toHaveFocus();
    await user.keyboard("{Home}");
    await waitFor(() => expect(bar.setup().theme).toBe("monolith"));
  });

  it("puts back the old theme and offers no Undo when a choice can't be saved", async () => {
    const user = userEvent.setup();
    backend(ownerSetup(), { refuse: "settings.toml can’t be saved." });
    open();
    await user.click(await theme("Ember"));
    expect(await screen.findByRole("alert")).toHaveTextContent("settings.toml can’t be saved.");
    await waitFor(async () => expect(await theme("Monolith")).toBeChecked());
    expect(screen.queryByRole("button", { name: /^Undo/ })).toBeNull();
    expect(screen.queryByText("Every display uses Ember.")).toBeNull();
  });

  it("lists theme files after the shipped themes, with the files Nimble skipped", async () => {
    const user = userEvent.setup();
    const bar = backend({
      ...ownerSetup(), files: [{ id: "night", name: "Night", position: "top" }],
      problems: [{ file: "broken.toml", message: "line 12, edge must be top, bottom, left, right or outer." }],
    });
    open();
    expect(names(await themes())).toEqual(["Monolith", "Ember", "Halo", "Dynamic Capsule", "Overdrive", "Orchid", "Folio", "Transit", "Tide", "Night", "broken.toml, can’t be read"]);
    expect(await theme("Night")).toHaveAccessibleDescription("presets/night.toml Yours");
    expect(await theme("broken.toml, can’t be read")).toHaveAttribute("aria-disabled", "true");
    expect(screen.getByText(/Nimble skipped/)).toHaveTextContent("Nimble skipped presets/broken.toml: line 12, edge must be top, bottom, left, right or outer.");
    await user.click(await theme("broken.toml, can’t be read"));
    expect(sent(bar)).toEqual([]);
    await user.click(await theme("Night"));
    await waitFor(() => expect(bar.setup().theme).toBe("night"));
    expect(screen.queryByRole("region", { name: /colours$/ })).toBeNull();
    expect(part("Customise Night")).toBeInTheDocument();
    expect(row("Position")).toHaveTextContent("Set in the file");
    expect(screen.queryByRole("radiogroup", { name: "Position" })).toBeNull();
    await user.click(within(part("Theme")).getByRole("button", { name: "Open presets folder" }));
    expect(bar.requests).toContainEqual({ revealPresetsFolder: true });
  });

  it("says why a theme or position this desktop can't place is unavailable", async () => {
    const user = userEvent.setup();
    const bar = backend({ ...topOnlySetup(), files: [{ id: "sidebar", name: "Sidebar", position: "left" }] });
    open({ kind: "themes", display: "HDMI-1" });
    const sidebar = await theme("Sidebar");
    expect(sidebar).toHaveAttribute("aria-disabled", "true");
    expect(sidebar).toHaveTextContent("Unavailable");
    expect(sidebar).toHaveTextContent("This desktop shows the Workspace bar only at the top.");
    await user.click(sidebar);
    expect(sent(bar)).toEqual([]);
    expect(screen.getByText("This desktop shows the Workspace bar only at the top, so this display uses Monolith at the top.")).toBeInTheDocument();
    expect(map()).toHaveTextContent("Shown at the top");
    expect(row("Position")).toHaveTextContent("This desktop shows the Workspace bar only at the top.");
    expect(within(row("Position")).getByRole("radio", { name: "Left" })).toBeDisabled();
  });
});

describe("a shelf with more themes than fit", () => {
  const CARD = 230;
  let room = 4;
  const measures = (["clientWidth", "offsetWidth"] as const).map((name) => {
    const owner = name === "clientWidth" ? Element.prototype : HTMLElement.prototype;
    return { name, owner, before: Object.getOwnPropertyDescriptor(owner, name)! };
  });

  beforeEach(() => {
    room = 4;
    for (const { name, owner } of measures) {
      Object.defineProperty(owner, name, {
        configurable: true,
        get(this: HTMLElement) { return this.matches('[role="radiogroup"]') ? room * (CARD + 10) - 10 : this.matches('[role="radiogroup"] > [role="radio"]') ? CARD : 0; },
      });
    }
    vi.stubGlobal("ResizeObserver", class {
      constructor(private run: ResizeObserverCallback) {}
      observe(target: Element) { this.run([{ target, contentRect: { width: 1280, height: 900 } } as ResizeObserverEntry], this as unknown as ResizeObserver); }
      unobserve() {}
      disconnect() {}
    });
  });
  afterEach(() => {
    for (const { name, owner, before } of measures) Object.defineProperty(owner, name, before);
    vi.unstubAllGlobals();
  });

  const settle = async () => fireEvent.scroll(await themes());

  it("pages through twelve themes and keeps every one reachable", async () => {
    const user = userEvent.setup();
    const bar = backend({ ...ownerSetup(), more: TWELVE });
    open();
    expect(names(await themes())).toHaveLength(12);
    expect(await screen.findByText("1–4 of 12")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Previous themes" })).toHaveAttribute("aria-disabled", "true");
    for (const shown of ["5–8 of 12", "9–12 of 12"]) {
      await user.click(screen.getByRole("button", { name: "Next themes" }));
      await settle();
      expect(screen.getByText(shown)).toBeInTheDocument();
    }
    expect(screen.getByRole("button", { name: "Next themes" })).toHaveAttribute("aria-disabled", "true");
    await user.click(await theme("Theme 11"));
    await waitFor(() => expect(bar.setup().theme).toBe("theme-11"));
    await user.click(screen.getByRole("button", { name: "Previous themes" }));
    await settle();
    expect(screen.getByText("5–8 of 12")).toBeInTheDocument();
  });

  it("moves a page for each press while the shelf is still scrolling, and starts again from where it was dragged", async () => {
    const user = userEvent.setup();
    backend({ ...ownerSetup(), more: TWELVE });
    open();
    await screen.findByText("1–4 of 12");
    const shelf = await themes();
    const asked: number[] = [];
    let at = 0;
    Object.defineProperty(shelf, "scrollLeft", { configurable: true, get: () => at, set: (left: number) => { asked.push(left); } });
    const next = screen.getByRole("button", { name: "Next themes" });
    await user.click(next);
    await user.click(next);
    expect(asked).toEqual([4 * (CARD + 10), 8 * (CARD + 10)]);
    fireEvent.wheel(shelf);
    at = CARD + 10;
    fireEvent.scroll(shelf);
    await user.click(next);
    expect(asked[2]).toBe(5 * (CARD + 10));
  });

  it("opens with the chosen theme in view", async () => {
    backend({ ...ownerSetup(), more: TWELVE, theme: "theme-10" });
    open();
    expect(await theme("Theme 10")).toBeChecked();
    await settle();
    expect(screen.getByText("7–10 of 12")).toBeInTheDocument();
  });

  it("hides the buttons and count when every card fits", async () => {
    room = SHIPPED;
    backend(ownerSetup());
    open();
    await themes();
    expect(screen.queryByRole("button", { name: "Next themes" })).toBeNull();
    expect(within(part("Theme")).queryByText(new RegExp(` of ${SHIPPED}`))).toBeNull();
  });
});

describe("a theme's colours", () => {
  it("keeps a palette for each theme, shows it on the map and in the menu, and undoes it", async () => {
    const user = userEvent.setup();
    const bar = backend({ ...ownerSetup(), theme: "ember" });
    open();
    const colours = await screen.findByRole("radiogroup", { name: "Ember colours" });
    expect(within(colours).getByRole("radio", { name: "Original" })).toBeChecked();
    const before = marks()[0].getAttribute("style");
    await user.click(within(colours).getByRole("radio", { name: "Garnet" }));
    expect(await screen.findByText("Ember uses Garnet.")).toBeInTheDocument();
    expect(bar.setup().palettes).toEqual({ ember: "Garnet" });
    expect(screen.getByRole("button", { name: /^Themes/ })).toHaveTextContent("Ember · Garnet");
    expect(marks()[0].getAttribute("style")).not.toBe(before);

    await user.click(await theme("Monolith"));
    expect(within(await screen.findByRole("radiogroup", { name: "Monolith colours" })).getByRole("radio", { name: "Original" })).toBeChecked();
    await user.click(await theme("Ember"));
    expect(within(await screen.findByRole("radiogroup", { name: "Ember colours" })).getByRole("radio", { name: "Garnet" })).toBeChecked();
    await user.click(within(part("Ember colours")).getByRole("button", { name: "Undo colour change" }));
    await waitFor(() => expect(bar.setup().palettes).toEqual({}));
    expect(within(part("Ember colours")).getByRole("radio", { name: "Original" })).toBeChecked();
  });

  it("shows every colour at once beside the selected display's settings, with no bar drawn there", async () => {
    backend(ownerSetup());
    open();
    expect(names(await screen.findByRole("radiogroup", { name: "Monolith colours" }))).toEqual(["Original", "Lagoon", "Iris", "Glacier", "Orchid", "Lichen"]);
    expect(screen.queryByRole("button", { name: "Next colours" })).toBeNull();
    const display = part("What each display shows");
    expect(display.querySelector(".workspace-bar")).toBeNull();
    expect(display.compareDocumentPosition(part("Monolith colours"))).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
  });

  it("draws each palette in dark and light", async () => {
    backend(ownerSetup());
    open();
    const card = within(await screen.findByRole("radiogroup", { name: "Monolith colours" })).getAllByRole("radio")[1];
    expect([...card.querySelectorAll("svg")].map((picture) => picture.getAttribute("data-appearance"))).toEqual(["dark", "light"]);
  });
});

describe("window focus", () => {
  it("marks a window on every display, and stops when it is switched off", async () => {
    const user = userEvent.setup();
    backend(ownerSetup());
    open();
    await themes();
    expect(marks()).toHaveLength(2);
    expect(row("Window focus")).toHaveTextContent("From Monolith");
    expect(row("Window focus")).toHaveTextContent("90%");
    await user.click(within(row("Window focus")).getByRole("switch", { name: "Window focus" }));
    await waitFor(() => expect(marks()).toHaveLength(0));
    expect(row("Window focus")).toHaveTextContent("Off");
    expect(setting("highlight")).toMatchObject({ enabled: false });
  });

  it("keeps the changes made in the dialog for this theme, and takes them back in one Undo", async () => {
    const user = userEvent.setup();
    const bar = backend(ownerSetup());
    open();
    await themes();
    const change = within(row("Window focus")).getByRole("button", { name: "Change window focus" });
    await user.click(change);
    const dialog = screen.getByRole("dialog", { name: "Monolith window focus" });
    await user.click(within(dialog).getByRole("radio", { name: "Inside" }));
    await waitFor(() => expect(bar.setup().focus.monolith).toEqual({ placement: "inside" }));
    await user.click(within(dialog).getByRole("radio", { name: "Glide" }));
    await waitFor(() => expect(bar.setup().focus.monolith).toEqual({ placement: "inside", motion: "glide" }));
    await user.click(within(dialog).getByRole("button", { name: "Done" }));
    expect(change).toHaveFocus();
    expect(row("Window focus")).toHaveTextContent("2 changed");

    await user.click(await theme("Ember"));
    expect(await screen.findByText("From Ember")).toBeInTheDocument();
    await user.click(await theme("Monolith"));
    expect(await screen.findByText("2 changed")).toBeInTheDocument();
    await user.click(within(row("Window focus")).getByRole("button", { name: "Undo window focus change" }));
    await waitFor(() => expect(bar.setup().focus.monolith).toEqual({}));
    expect(row("Window focus")).toHaveTextContent("From Monolith");
  });

  it("takes back the switches and skipped apps with the look in one Undo, and keeps a look saved meanwhile", async () => {
    const user = userEvent.setup();
    const bar = backend(ownerSetup());
    resetSettings({ highlight: { enabled: true, ignore: ["com.example.kept"] } });
    open();
    await themes();
    await user.click(within(row("Window focus")).getByRole("button", { name: "Change window focus" }));
    const dialog = within(screen.getByRole("dialog"));
    await user.click(dialog.getByRole("switch", { name: "Hide while moving" }));
    await user.click(dialog.getByRole("radio", { name: "Inside" }));
    await user.click(dialog.getByRole("switch", { name: "Show signals" }));
    await user.click(dialog.getByRole("button", { name: "Save look…" }));
    await user.type(dialog.getByRole("textbox", { name: "Look name" }), "Slim{Enter}");
    await user.type(dialog.getByRole("textbox", { name: "Skip these apps" }), "{Enter}com.example.added");
    await user.click(dialog.getByRole("button", { name: "Done" }));
    await waitFor(() => expect(setting("highlight")).toMatchObject({ hideWhileMoving: true, signals: false, ignore: ["com.example.kept", "com.example.added"] }));
    await waitFor(() => expect(bar.setup().focus.monolith).toEqual({ placement: "inside" }));

    await user.click(within(row("Window focus")).getByRole("button", { name: "Undo window focus change" }));
    await waitFor(() => expect(bar.setup().focus.monolith).toEqual({}));
    await waitFor(() => expect(setting("highlight")).toMatchObject({
      enabled: true, hideWhileMoving: false, signals: true, ignore: ["com.example.kept"], presets: [{ name: "Slim" }],
    }));
    expect(within(row("Window focus")).queryByRole("button", { name: /^Undo/ })).toBeNull();
  });

  it("offers Undo after a visit that changed only a switch", async () => {
    const user = userEvent.setup();
    const bar = backend(ownerSetup());
    open();
    await themes();
    await user.click(within(row("Window focus")).getByRole("button", { name: "Change window focus" }));
    await user.click(within(screen.getByRole("dialog")).getByRole("switch", { name: "Hide while moving" }));
    await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Done" }));
    await user.click(within(row("Window focus")).getByRole("button", { name: "Undo window focus change" }));
    await waitFor(() => expect(setting("highlight")).toMatchObject({ hideWhileMoving: false }));
    expect(sent(bar)).toEqual([]);
  });

  it("keeps the looks it can't list in the settings when a switch changes", async () => {
    const user = userEvent.setup();
    const look = (name: string) => ({ name, mark: "aura", width: 9 });
    const long = "Presenting to the whole company on Mondays";
    resetSettings({ highlight: { enabled: true, presets: [look("Frame"), look(long), look("Slim"), look("slim")] } });
    backend(ownerSetup());
    open();
    await themes();
    const toggle = within(row("Window focus")).getByRole("switch", { name: "Window focus" });
    const names = () => (setting("highlight") as { presets: { name: string }[] }).presets.map(({ name }) => name).sort();
    await user.click(toggle);
    await user.click(toggle);
    expect(setting("highlight")).toMatchObject({ enabled: true });
    expect(names()).toEqual(["Frame", long, "Slim", "slim"].sort());
  });

  it("undoes only the last of two dialog visits, even after the theme changed in between", async () => {
    const user = userEvent.setup();
    const bar = backend(ownerSetup());
    open();
    const visit = async (option: string) => {
      await user.click(within(row("Window focus")).getByRole("button", { name: "Change window focus" }));
      await user.click(within(screen.getByRole("dialog")).getByRole("radio", { name: option }));
      await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Done" }));
    };
    await themes();
    await visit("Inside");
    await user.click(await theme("Ember"));
    await user.click(await theme("Monolith"));
    await visit("Glide");
    await waitFor(() => expect(bar.setup().focus.monolith).toEqual({ placement: "inside", motion: "glide" }));
    await user.click(within(row("Window focus")).getByRole("button", { name: "Undo window focus change" }));
    await waitFor(() => expect(bar.setup().focus.monolith).toEqual({ placement: "inside" }));
  });

  it("resets a theme's changes, and can bring them back", async () => {
    const user = userEvent.setup();
    const bar = backend({ ...ownerSetup(), focus: { monolith: { width: 6, opacity: 70 } } });
    open();
    await themes();
    expect(row("Window focus")).toHaveTextContent("2 changed");
    await user.click(within(row("Window focus")).getByRole("button", { name: "Reset window focus" }));
    await waitFor(() => expect(bar.setup().focus.monolith).toEqual({}));
    expect(within(row("Window focus")).queryByRole("button", { name: "Reset window focus" })).toBeNull();
    await user.click(within(row("Window focus")).getByRole("button", { name: "Undo window focus change" }));
    await waitFor(() => expect(bar.setup().focus.monolith).toEqual({ width: 6, opacity: 70 }));
  });
});

describe("the bar on every display", () => {
  it("turns the bar off, says so, and still lets each display be set up", async () => {
    const user = userEvent.setup();
    const bar = backend(ownerSetup());
    const view = open();
    await user.click(await screen.findByRole("switch", { name: "Show the Workspace bar" }));
    await waitFor(() => expect(bar.setup().enabled).toBe(false));
    view.unmount();
    open();
    expect(await screen.findByText("The Workspace bar is off.")).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Show the Workspace bar" })).not.toBeChecked();
    expect(map()).toHaveTextContent("No bar");
    expect(marks()).toHaveLength(2);
    await user.click(screen.getByRole("button", { name: "Turn on" }));
    await waitFor(() => expect(bar.setup().enabled).toBe(true));
    expect(screen.getByRole("heading", { name: "Themes", level: 1 })).toHaveFocus();
    expect(screen.getByRole("switch", { name: "Show the Workspace bar" })).toBeChecked();
  });

  it("says how long layout changes stay with the system's decimal mark", async () => {
    setLocale("de-DE");
    backend(ownerSetup());
    open();
    await themes();
    expect(row("Layout changes")).toHaveTextContent("Drop · stays 1,5 s");
  });

  it("sums up layout changes, and picks their style and how long they stay in a dialog", async () => {
    const user = userEvent.setup();
    const bar = backend(ownerSetup());
    open();
    await themes();
    const card = row("Layout changes");
    expect(card).toHaveTextContent("Drop · stays 1.5 s");
    const change = within(card).getByRole("button", { name: "Change layout changes" });
    await user.click(change);
    const dialog = screen.getByRole("dialog", { name: "Layout changes" });
    await user.click(within(dialog).getByRole("radio", { name: "All layouts" }));
    await waitFor(() => expect(bar.setup().layoutNotice).toEqual({ enabled: true, style: "all", stayMs: 1500 }));
    const stays = within(dialog).getByRole("slider", { name: "Stays for" });
    for (const value of ["1700", "1900", "2500"]) fireEvent.change(stays, { target: { value } });
    await waitFor(() => expect(bar.setup().layoutNotice.stayMs).toBe(2500));
    expect(bar.requests.filter((request) => request.layoutNotice && request.layoutNotice.stayMs !== 1500)).toHaveLength(1);
    await user.click(within(dialog).getByRole("button", { name: "Done" }));
    expect(change).toHaveFocus();
    expect(card).toHaveTextContent("All layouts · stays 2.5 s");
    await user.click(within(card).getByRole("switch", { name: "Show layout changes" }));
    await waitFor(() => expect(bar.setup().layoutNotice.enabled).toBe(false));
    expect(card).toHaveTextContent("Off");
  });

  it("hides the macOS menu bar, on macOS only, and shows it again once the bar is off", async () => {
    const user = userEvent.setup();
    const bar = backend({ ...ownerSetup(), menuBarAutoHide: false });
    const view = open();
    await user.click(await screen.findByRole("button", { name: "Hide the menu bar" }));
    await waitFor(() => expect(screen.queryByRole("button", { name: "Hide the menu bar" })).toBeNull());
    expect(bar.setup().menuBarAutoHide).toBe(true);
    await user.click(screen.getByRole("switch", { name: "Show the Workspace bar" }));
    await user.click(await screen.findByRole("button", { name: "Show the menu bar" }));
    await waitFor(() => expect(bar.setup().menuBarAutoHide).toBe(false));
    expect(screen.queryByRole("button", { name: /the menu bar$/ })).toBeNull();
    await user.click(screen.getByRole("switch", { name: "Show the Workspace bar" }));
    view.unmount();
    open({ kind: "themes" }, { platform: "linux", wayland: true, bar: { showsBar: true, menuBar: false, reservesSpace: true } });
    await themes();
    expect(screen.queryByRole("button", { name: "Hide the menu bar" })).toBeNull();
  });

  it("offers to hide the menu bar only while it covers a bar on some display", async () => {
    const setup = ownerSetup();
    const at = (...positions: BarPosition[]) => ({
      ...setup, menuBarAutoHide: false, displays: setup.displays.map((display, index) => ({ ...display, position: positions[index % positions.length] })),
    });
    const covered = async (state: ReturnType<typeof at>) => {
      backend(state);
      const view = open();
      await themes();
      const shown = screen.queryByText("The menu bar covers the Workspace bar.") !== null;
      view.unmount();
      return shown;
    };
    expect(await covered(at("bottom"))).toBe(false);
    expect(await covered(at("bottom", "top"))).toBe(true);
    expect(await covered(at("left"))).toBe(true);
  });

  it("points to System Settings when macOS won't hide the menu bar", async () => {
    const user = userEvent.setup();
    barBackend({ ...ownerSetup(), menuBarAutoHide: false }, { refuse: "macOS didn't change the menu bar." });
    open();
    await user.click(await screen.findByRole("button", { name: "Hide the menu bar" }));
    expect(await screen.findByRole("button", { name: "Open System Settings" })).toBeVisible();
  });
});

describe("what each display shows", () => {
  const pick = async (name: string) => within(await screen.findByRole("radiogroup", { name: "Display" })).getByRole("radio", { name });

  it("follows the display picked on the map, and the map follows the picker", async () => {
    const user = userEvent.setup();
    backend(ownerSetup());
    open();
    expect(await pick(MACBOOK.name)).toBeChecked();
    const panel = within(part("What each display shows"));
    expect(panel.getByRole("heading", { name: MACBOOK.name })).toBeVisible();
    expect(panel.getByText("Built-in")).toBeVisible();
    expect(row("Notch")).toHaveTextContent(`Found a notch on ${MACBOOK.name}.`);
    await user.click(within(map()).getByRole("button", { name: HISENSE.name }));
    expect(await pick(HISENSE.name)).toBeChecked();
    expect(panel.getByRole("heading", { name: HISENSE.name })).toBeVisible();
    expect(panel.getByText("External")).toBeVisible();
    expect(panel.queryByText("Built-in")).toBeNull();
    expect(row("Notch")).toHaveTextContent(`No notch found on ${HISENSE.name}.`);
    await user.click(await pick(MACBOOK.name));
    expect(within(map()).getByRole("button", { name: `${MACBOOK.name}, main display` })).toHaveAttribute("aria-pressed", "true");
  });

  it("has no picker for one display, and a menu for many", async () => {
    const user = userEvent.setup();
    const { displays, ...rest } = ownerSetup();
    backend({ ...rest, displays: [displays[0]] });
    const view = open();
    expect(await screen.findByRole("region", { name: "What each display shows" })).toHaveTextContent(MACBOOK.name);
    expect(screen.queryByRole("radiogroup", { name: "Display" })).toBeNull();
    expect(within(row("Position")).queryByRole("radio", { name: "Outer side" })).toBeNull();
    view.unmount();

    const { displays: three } = threeDisplaySetup();
    backend({ ...threeDisplaySetup(), displays: [...three, { ...STUDIO, id: "4", name: "Projector", origin: [9000, 0] }] });
    open();
    await user.click(await screen.findByRole("combobox", { name: "Display" }));
    await user.click(screen.getByRole("option", { name: "Projector" }));
    expect(within(map()).getByRole("button", { name: "Projector" })).toHaveAttribute("aria-pressed", "true");
    expect(within(part("What each display shows")).getByRole("combobox", { name: "Display" })).toHaveTextContent("Projector");
  });

  it("moves one display's bar, names the new place on the map, and undoes it there only", async () => {
    const user = userEvent.setup();
    const bar = backend(ownerSetup());
    open({ kind: "themes", display: HISENSE.id });
    await user.click(await within(await screen.findByRole("radiogroup", { name: "Position" })).findByRole("radio", { name: "Right" }));
    await waitFor(() => expect(fake(bar, HISENSE.id).position).toBe("right"));
    expect(fake(bar, MACBOOK.id).position).toBeUndefined();
    expect(map()).toHaveTextContent(`${HISENSE.name}Right`);
    await user.click(await pick(MACBOOK.name));
    expect(within(part("What each display shows")).queryByRole("button", { name: /^Undo/ })).toBeNull();
    await user.click(await pick(HISENSE.name));
    await user.click(undoDisplay(HISENSE.name));
    await waitFor(() => expect(fake(bar, HISENSE.id).position).toBe("top"));
  });

  it("draws a notch on a display without one, only while its bar is at the top", async () => {
    const user = userEvent.setup();
    const bar = backend(ownerSetup());
    open({ kind: "themes", display: HISENSE.id });
    await themes();
    await user.click(within(row("Notch")).getByRole("radio", { name: "Notch" }));
    await waitFor(() => expect(fake(bar, HISENSE.id).notch).toBe("notch"));
    expect(row("Notch")).toHaveTextContent("Draws a notch and keeps the middle clear.");
    expect(map()).toHaveTextContent(`${HISENSE.name}Top · notch`);
    await user.click(within(row("Position")).getByRole("radio", { name: "Bottom" }));
    await waitFor(() => expect(row("Notch")).toHaveTextContent("Only for a bar at the top."));
    for (const choice of within(row("Notch")).getAllByRole("radio")) expect(choice).toBeDisabled();
  });

  it("can ignore a real notch, and warns what that means", async () => {
    const user = userEvent.setup();
    const bar = backend(ownerSetup());
    open();
    await themes();
    await user.click(within(row("Notch")).getByRole("radio", { name: "No notch" }));
    await waitFor(() => expect(fake(bar, MACBOOK.id).notch).toBe("none"));
    expect(row("Notch")).toHaveTextContent("The middle of the bar may sit behind the camera.");
    await user.click(within(row("Notch")).getByRole("radio", { name: "Automatic" }));
    await waitFor(() => expect(fake(bar, MACBOOK.id).notch).toBeUndefined());
  });

  it("offers no Undo for the notch choice already in use", async () => {
    const user = userEvent.setup();
    const bar = backend(ownerSetup());
    open();
    await themes();
    await user.click(within(row("Notch")).getByRole("radio", { name: "Automatic" }));
    expect(sent(bar)).toEqual([]);
    expect(within(part("What each display shows")).queryByRole("button", { name: /^Undo/ })).toBeNull();
  });

  it("keeps a display's position when the theme changes", async () => {
    const user = userEvent.setup();
    backend({ ...ownerSetup(), displays: [MACBOOK, { ...HISENSE, position: "bottom", widgets: [{ id: "clock", enabled: true, zone: "start" }, { id: "cpu", enabled: false }] }] });
    open({ kind: "themes", display: HISENSE.id });
    await user.click(await theme("Ember"));
    await screen.findByText("Every display uses Ember.");
    expect(within(row("Position")).getByRole("radio", { name: "Bottom" })).toBeChecked();
  });
});

describe("a desktop that can't show the Workspace bar", () => {
  it("offers themes, colours and window focus only", async () => {
    const user = userEvent.setup();
    const bar = backend({ ...ownerSetup(), cannotShow: true });
    open({ kind: "themes" }, NO_BAR);
    await themes();
    expect(map()).not.toHaveTextContent("Tiles");
    await user.hover(await theme("Ember"));
    expect(map()).toHaveTextContent("Trying Ember");
    await user.click(await theme("Ember"));
    await waitFor(() => expect(bar.setup().theme).toBe("ember"));
    expect(part("Ember colours")).toBeInTheDocument();
    expect(row("Window focus")).toBeInTheDocument();
    expect(marks()).toHaveLength(2);
    expect(map().querySelector("main.workspace-bar")).toBeNull();
    expect(screen.queryByRole("switch", { name: "Show the Workspace bar" })).toBeNull();
    expect(screen.queryByRole("group", { name: "Layout changes" })).toBeNull();
    expect(screen.queryByRole("region", { name: "What each display shows" })).toBeNull();
  });
});

describe("the theme elsewhere in Workspaces", () => {
  it("has one menu entry in place of the bar and focus pages", async () => {
    backend(ownerSetup());
    open({ kind: "displays", display: null });
    const menu = await screen.findByRole("navigation", { name: "Workspaces page" });
    await waitFor(() => expect(within(menu).getByRole("button", { name: /^Themes/ })).toHaveTextContent("Monolith"));
    expect(within(menu).queryByRole("button", { name: /^(Focus highlight|Workspace bar)/ })).toBeNull();
  });

  it("describes a display's bar on the Displays page and opens Themes with that display picked", async () => {
    const user = userEvent.setup();
    backend({ ...threeDisplaySetup(), theme: "ember" });
    open({ kind: "displays", display: STUDIO.id });
    const card = await screen.findByRole("region", { name: "Workspace bar" });
    await waitFor(() => expect(card).toHaveTextContent("Ember"));
    expect(card).toHaveTextContent("Outer side");
    await user.click(within(card).getByRole("button", { name: "Open Themes" }));
    expect(within(await screen.findByRole("radiogroup", { name: "Display" })).getByRole("radio", { name: STUDIO.name })).toBeChecked();
  });

  it("says on the Displays page when the bar is off", async () => {
    backend({ ...ownerSetup(), enabled: false });
    open({ kind: "displays", display: MACBOOK.id });
    expect(await screen.findByText("Off on every display.")).toBeInTheDocument();
  });
});
