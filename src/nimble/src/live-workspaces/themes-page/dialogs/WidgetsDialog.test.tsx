import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
import { ToastProvider } from "../../../app/toasts";
import type { BarDisplayStatus, BarPreview, BarSide, CapsuleId, CapsuleZone, WhatShows } from "../../../bar/api";
import { mockCommands } from "../../../test/mockCommands";
import type { Widgets } from "../../bar-page/arrangement";
import WidgetsDialog from "./WidgetsDialog";

const ALL: CapsuleId[] = ["frontApp", "workspaces", "cpu", "memory", "ai", "battery", "volume", "clock"];
const ZONES: CapsuleZone[] = ["start", "centre", "end"];
const row = (id: CapsuleId, zone: CapsuleZone, enabled = true, zones = ZONES): WhatShows => ({ id, zone, zones, enabled });
const HOME = [row("frontApp", "start"), row("ai", "start", false), row("workspaces", "centre"), row("cpu", "end"), row("battery", "end"), row("clock", "end")];
const BAR: BarPreview = {
  frame: [0, 0, 1920, 56],
  display: { id: "1", notchWidth: 0, notchHeight: 0, notchOffset: 0, layout: "capsules", narrow: false,
    shape: { side: "top", length: "floating", thickness: 30, margin: 4, radius: 9, align: "centre", finish: "plain",
      start: ["frontApp"], centre: ["workspaces"], end: ["cpu", "battery", "clock"] },
    widgets: HOME.map(({ id, enabled }) => ({ id, enabled })) },
};

function display(whatShows = HOME, change: Partial<BarDisplayStatus> = {}, side: BarSide = "top"): BarDisplayStatus {
  return {
    id: "1", name: "Studio", notched: false, main: true, builtIn: false, size: [1920, 1080], kind: "external", using: { position: side, side },
    whatShows, whatShowsDiffers: false, zones: ZONES, bars: [], previews: {}, notch: "automatic", atNotch: false, aroundNotch: [], ...change,
  };
}

function start(initial = display(), capsules = ALL, { answers = true } = {}) {
  mockCommands({});
  const sent: Widgets[] = [];
  const onReset = vi.fn();
  const onClose = vi.fn();
  function Page() {
    const [shown, setShown] = useState(initial);
    return <WidgetsDialog display={shown} themeName="Ember" capsules={capsules} onClose={onClose}
      onArrange={(widgets) => {
        sent.push(widgets);
        setShown((current) => ({
          ...current, whatShowsDiffers: answers || current.whatShowsDiffers,
          whatShows: widgets.map(({ id, enabled, zone }) => {
            const entry = current.whatShows.find((shows) => shows.id === id)!;
            return { ...entry, enabled, zone: zone ?? entry.zone, saved: zone };
          }),
        }));
      }}
      onReset={() => { onReset(); setShown((current) => ({ ...current, whatShows: HOME, whatShowsDiffers: false })); }} />;
  }
  render(<ToastProvider><Page /></ToastProvider>);
  return { sent, onReset, onClose, last: () => sent[sent.length - 1] };
}

const column = (name: string) => screen.getByRole("region", { name });
const shownIn = (name: string) => within(within(column(name)).getByRole("list")).getAllByRole("listitem").map((item) => item.textContent);
const grip = (name: string) => screen.getByRole("button", { name: `Move ${name}` });
const placed = (widgets: Widgets) => widgets.map(({ id, zone }) => zone ? `${id}:${zone}` : id);

function layOut(places: Record<string, [left: number, top: number]>) {
  for (const [name, [left, top]] of Object.entries(places)) {
    column(name).getBoundingClientRect = () => new DOMRect(left, top, 200, 300);
  }
}

describe("a display's widgets", () => {
  it("shows a column for each side, and the hidden widgets this system has in a tray", () => {
    start(display([...HOME, row("volume", "end", false)]), ALL.filter((id) => id !== "volume"));
    expect(screen.getByRole("dialog", { name: "Widgets on Studio" })).toBeInTheDocument();
    expect([shownIn("Left"), shownIn("Centre"), shownIn("Right")]).toEqual([["Front app"], ["Workspaces"], ["CPU", "Battery", "Clock"]]);
    expect(within(column("Not shown")).getAllByRole("button").map((button) => button.textContent)).toEqual(["AI usage", ""]);
    expect(screen.queryByRole("button", { name: "Use Ember’s widgets" })).toBeNull();
  });

  it("names a side bar's columns from the top", () => {
    start(display(HOME, {}, "left"));
    expect([shownIn("Top"), shownIn("Middle"), shownIn("Bottom")]).toEqual([["Front app"], ["Workspaces"], ["CPU", "Battery", "Clock"]]);
  });

  it("draws the display's real bar, and says when there is none", () => {
    start(display(HOME, { bars: [BAR] }));
    expect(document.querySelector(".workspace-bar")).toBeInTheDocument();
    expect(screen.queryByText(/isn’t showing/)).toBeNull();
  });

  it("says when no bar shows on the display", () => {
    start();
    expect(screen.getByText("The bar isn’t showing on Studio now.")).toBeInTheDocument();
  });

  it("hides a widget to the tray and puts it back in its usual place", async () => {
    const user = userEvent.setup();
    const { last } = start();
    await user.click(screen.getByRole("button", { name: "Hide Battery" }));
    expect(last()).toContainEqual({ id: "battery", enabled: false });
    expect(shownIn("Right")).toEqual(["CPU", "Clock"]);
    expect(screen.getByRole("button", { name: "Show Battery" })).toHaveFocus();
    expect(screen.getByText("Battery hidden.")).toBeInTheDocument();
    await user.keyboard("{Enter}");
    expect(shownIn("Right")).toEqual(["CPU", "Battery", "Clock"]);
    expect(grip("Battery")).toHaveFocus();
    expect(screen.getByText("Battery shown in Right, second of 3.")).toBeInTheDocument();
  });

  it("goes back to the theme's widgets, and undoes that", async () => {
    const user = userEvent.setup();
    const { onReset, last, onClose } = start(display([{ ...row("clock", "start"), saved: "start" }, ...HOME.slice(0, 5)], { whatShowsDiffers: true }));
    await user.click(screen.getByRole("button", { name: "Use Ember’s widgets" }));
    expect(onReset).toHaveBeenCalledOnce();
    expect(shownIn("Right")).toEqual(["CPU", "Battery", "Clock"]);
    expect(screen.getByText("Studio shows Ember’s widgets again.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Undo using Ember’s widgets" }));
    expect(placed(last())).toEqual(["clock:start", "frontApp", "ai", "workspaces", "cpu", "battery"]);
    expect(shownIn("Left")).toEqual(["Clock", "Front app"]);
    await user.click(screen.getByRole("button", { name: "Done" }));
    expect(onClose).toHaveBeenCalledOnce();
  });

  it("keeps the keyboard in the dialog when Undo goes before the backend answers", async () => {
    const user = userEvent.setup();
    const { onClose } = start(display([{ ...row("clock", "start"), saved: "start" }, ...HOME.slice(0, 5)], { whatShowsDiffers: true }), ALL, { answers: false });
    await user.click(screen.getByRole("button", { name: "Use Ember’s widgets" }));
    await user.keyboard("{Enter}");
    expect(screen.queryByRole("button", { name: /Ember’s widgets/ })).toBeNull();
    expect(screen.getByRole("button", { name: "Done" })).toHaveFocus();
    await user.keyboard("{Escape}");
    expect(onClose).toHaveBeenCalledOnce();
  });

  it("reaches AI usage's settings while its widget is hidden", async () => {
    const user = userEvent.setup();
    start();
    await user.click(within(column("Not shown")).getByRole("button", { name: "Configure AI usage" }));
    expect(screen.getByRole("dialog", { name: "AI usage" })).toBeInTheDocument();
  });

  it("opens AI usage's settings over the dialog and comes back", async () => {
    const user = userEvent.setup();
    const { onClose } = start(display(HOME.map((entry) => ({ ...entry, enabled: true }))));
    expect(column("Left")).toHaveTextContent("Uses the network");
    await user.click(screen.getByRole("button", { name: "Configure AI usage" }));
    expect(screen.getByRole("dialog", { name: "AI usage" })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog", { name: "AI usage" })).toBeNull();
    expect(screen.getByRole("button", { name: "Configure AI usage" })).toHaveFocus();
    expect(onClose).not.toHaveBeenCalled();
  });
});

describe("moving widgets", () => {
  it("moves one with the arrow keys and says where it went", async () => {
    const user = userEvent.setup();
    const { last, sent } = start();
    grip("Clock").focus();
    await user.keyboard("{ArrowUp}");
    expect(shownIn("Right")).toEqual(["CPU", "Clock", "Battery"]);
    expect(screen.getByText("Clock is now second of 3 in Right.")).toBeInTheDocument();
    await user.keyboard("{ArrowLeft}");
    expect(placed(last())).toEqual(["frontApp", "ai", "workspaces", "clock:centre", "cpu", "battery"]);
    expect(grip("Clock")).toHaveFocus();
    expect(screen.getByText("Clock moved to Centre, second of 2.")).toBeInTheDocument();
    const moves = sent.length;
    await user.keyboard("{ArrowDown}");
    expect(screen.getByText("Clock is already last in Centre.")).toBeInTheDocument();
    grip("Front app").focus();
    await user.keyboard("{ArrowLeft}");
    expect(screen.getByText("Front app can’t move further left.")).toBeInTheDocument();
    expect(sent).toHaveLength(moves);
  });

  it("moves one from its menu, which closes alone on Escape", async () => {
    const user = userEvent.setup();
    const { onClose } = start();
    await user.click(grip("Clock"));
    const menu = () => screen.getByRole("menu", { name: "Move Clock" });
    expect(within(menu()).getAllByRole("menuitem").map((item) => item.textContent)).toEqual(["Move up↑", "Move down↓", "Move to Left", "Move to Centre←"]);
    expect(within(menu()).getByRole("menuitem", { name: "Move down" })).toBeDisabled();
    await user.keyboard("{ArrowDown}{Escape}");
    expect(screen.queryByRole("menu")).toBeNull();
    expect(grip("Clock")).toHaveFocus();
    await user.click(grip("Clock"));
    await user.click(column("Left"));
    expect(screen.queryByRole("menu")).toBeNull();
    await user.click(grip("Clock"));
    await user.keyboard("{End}{Enter}");
    expect(shownIn("Centre")).toEqual(["Workspaces", "Clock"]);
    expect(onClose).not.toHaveBeenCalled();
  });

  it("drags one by its row to another side, and to the tray to hide it", async () => {
    const user = userEvent.setup();
    const { last } = start();
    layOut({ Left: [0, 0], Centre: [210, 0], Right: [420, 0], "Not shown": [0, 320] });
    const battery = screen.getByText("Battery");
    await user.pointer([{ keys: "[MouseLeft>]", target: battery, coords: { clientX: 500, clientY: 50 } }, { target: battery, coords: { clientX: 50, clientY: 290 } }]);
    expect(column("Left")).toHaveAttribute("data-over");
    await user.pointer({ keys: "[/MouseLeft]", target: battery });
    expect(shownIn("Left")).toEqual(["Front app", "Battery"]);
    expect(grip("Battery")).toHaveFocus();
    await user.pointer([
      { keys: "[MouseLeft>]", target: grip("Battery"), coords: { clientX: 20, clientY: 50 } },
      { target: grip("Battery"), coords: { clientX: 50, clientY: 600 } },
      { keys: "[/MouseLeft]", target: grip("Battery") },
    ]);
    expect(last()).toContainEqual({ id: "battery", enabled: false, zone: "start" });
    expect(screen.getByRole("button", { name: "Show Battery" })).toHaveFocus();
  });

  it("opens the menu on the first key press after a drag, and says so each time a widget can't go further", async () => {
    const user = userEvent.setup();
    start();
    layOut({ Left: [0, 0], Centre: [210, 0], Right: [420, 0], "Not shown": [0, 320] });
    const battery = screen.getByText("Battery");
    await user.pointer([
      { keys: "[MouseLeft>]", target: battery, coords: { clientX: 500, clientY: 50 } },
      { target: battery, coords: { clientX: 50, clientY: 290 } },
      { keys: "[/MouseLeft]", target: battery },
    ]);
    expect(grip("Battery")).toHaveFocus();
    await user.keyboard("{Enter}");
    expect(screen.getByRole("menu", { name: "Move Battery" })).toBeInTheDocument();
    await user.keyboard("{Escape}{ArrowDown}");
    const first = screen.getByText("Battery is already last in Left.");
    await user.keyboard("{ArrowDown}");
    expect(first).not.toBeInTheDocument();
    expect(screen.getByText("Battery is already last in Left.")).toBeInTheDocument();
  });

  it("leaves everything alone when a drag is cancelled with Escape or goes where the widget can't", async () => {
    const user = userEvent.setup();
    const { sent, onClose } = start(display([...HOME.slice(0, 5), row("clock", "end", true, ["start", "end"])]));
    layOut({ Left: [0, 0], Centre: [210, 0], Right: [420, 0], "Not shown": [0, 320] });
    const drag = { keys: "[MouseLeft>]", target: grip("Clock"), coords: { clientX: 430, clientY: 50 } };
    await user.pointer([drag, { target: grip("Clock"), coords: { clientX: 50, clientY: 50 } }]);
    await user.keyboard("{Escape}");
    await user.pointer({ keys: "[/MouseLeft]", target: grip("Clock") });
    await user.pointer([drag, { target: grip("Clock"), coords: { clientX: 300, clientY: 50 } }]);
    expect(column("Centre")).toHaveAttribute("data-refuse");
    await user.pointer({ keys: "[/MouseLeft]", target: grip("Clock") });
    expect(sent).toEqual([]);
    expect(onClose).not.toHaveBeenCalled();
  });
});

describe("a bar with fewer places", () => {
  const notched = () => display(
    [row("frontApp", "start"), row("workspaces", "centre", true, ["centre"]), row("cpu", "end"), row("clock", "end")],
    { atNotch: true, aroundNotch: ["workspaces"] },
  );

  it("puts widgets either side of the notch, where the Workspaces stay", async () => {
    const user = userEvent.setup();
    const { last, sent } = start(notched());
    expect(screen.getAllByRole("heading", { level: 3 }).map((heading) => heading.textContent)).toEqual(["Left", "Centre", "Right", "Not shown"]);
    expect(column("Centre")).toHaveTextContent("These sit either side of the notch. Workspaces always stay here.");
    grip("Clock").focus();
    await user.keyboard("{ArrowLeft}");
    expect(shownIn("Centre")).toEqual(["Workspaces", "Clock"]);
    expect(last()).toContainEqual({ id: "clock", enabled: true, zone: "centre" });
    await user.keyboard("{ArrowUp}");
    expect(shownIn("Centre")).toEqual(["Clock", "Workspaces"]);

    const moves = sent.length;
    grip("Workspaces").focus();
    await user.keyboard("{ArrowLeft}");
    expect(screen.getByText("Workspaces can’t move further left.")).toBeInTheDocument();
    await user.click(grip("Workspaces"));
    expect(screen.getAllByRole("menuitem").map((item) => item.textContent)).toEqual(["Move up↑", "Move down↓"]);
    await user.keyboard("{Escape}");
    expect(grip("Workspaces")).toHaveFocus();
    expect(sent).toHaveLength(moves);

    await user.click(screen.getByRole("button", { name: "Hide Workspaces" }));
    expect(last()).toContainEqual({ id: "workspaces", enabled: false });
    await user.click(screen.getByRole("button", { name: "Show Workspaces" }));
    expect(shownIn("Centre")).toContain("Workspaces");
  });

  it("closes a menu with nowhere to move to", async () => {
    const user = userEvent.setup();
    const { onClose } = start(notched());
    await user.click(grip("Workspaces"));
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("menu")).toBeNull();
    expect(grip("Workspaces")).toHaveFocus();
    expect(onClose).not.toHaveBeenCalled();
  });

  it("changes only the order when the theme has one place", async () => {
    const user = userEvent.setup();
    const { last } = start(display([row("frontApp", "centre", true, ["centre"]), row("clock", "centre", true, ["centre"])], { zones: ["centre"] }));
    expect(screen.getByText(/Ember keeps everything in one place/)).toBeInTheDocument();
    await user.click(grip("Clock"));
    expect(screen.getAllByRole("menuitem")).toHaveLength(2);
    await user.keyboard("{Enter}");
    expect(last()).toEqual([{ id: "clock", enabled: true }, { id: "frontApp", enabled: true }]);
    expect(shownIn("Centre")).toEqual(["Clock", "Front app"]);
  });
});

describe("the display a widget shows on", () => {
  const DISPLAYS = [{ id: "1", name: "Built-in Retina Display" }, { id: "2", name: "Studio" }];
  const KEPT = HOME.map((shows) => shows.id === "cpu" ? { ...shows, onlyOn: { value: "HISENSE", name: "HISENSE" } } : shows);

  function open(onShowOn = vi.fn()) {
    mockCommands({});
    render(<ToastProvider><WidgetsDialog display={display(KEPT, { name: "Built-in Retina Display" })} themeName="Ember" capsules={ALL}
      displays={DISPLAYS} onArrange={vi.fn()} onShowOn={onShowOn} onReset={vi.fn()} onClose={vi.fn()} /></ToastProvider>);
    return onShowOn;
  }
  const choices = (name: string) => within(screen.getByRole("menu", { name: `Move ${name}` })).getAllByRole("menuitemradio");

  it("says a widget came from a display that isn't connected, and shows it on every display again", async () => {
    const user = userEvent.setup();
    const onShowOn = open();
    expect(within(column("Right")).getByText(/From HISENSE, not connected/)).toBeVisible();
    await user.click(grip("CPU"));
    expect(choices("CPU").map((item) => [item.textContent, item.getAttribute("aria-checked")])).toEqual([
      ["Show on every display", "false"],
      ["Show only on Built-in Retina Display", "false"],
      ["Show only on Studio", "false"],
      ["Show only on HISENSE (not connected)✓", "true"],
    ]);
    await user.click(screen.getByRole("menuitemradio", { name: "Show on every display" }));
    expect(onShowOn).toHaveBeenCalledWith("cpu", null);
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("keeps a widget to one display from its menu, by keyboard", async () => {
    const user = userEvent.setup();
    const onShowOn = open();
    await user.click(grip("Battery"));
    expect(choices("Battery")[0]).toHaveAttribute("aria-checked", "true");
    await user.keyboard("{End}{Enter}");
    expect(onShowOn).toHaveBeenCalledWith("battery", "2");
  });
});
