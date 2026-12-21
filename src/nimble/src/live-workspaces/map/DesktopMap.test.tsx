import { fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { ManagementStatus, NamedWorkspace } from "../api";
import DesktopMap, { type DesktopMapProps } from "./DesktopMap";
import { applyBarRequest, barStatus, HISENSE, MACBOOK, ownerSetup, type FakeBarSettings } from "../../test/mockBarSettings";

const status: ManagementStatus = {
  ownership: "manager",
  displays: [
    { id: "1", name: "Built-in", primary: true, builtIn: true, workArea: { x: 0, y: 0, width: 1512, height: 945 } },
    { id: "2", name: "DELL", primary: false, workArea: { x: 1512, y: 0, width: 1080, height: 1920 } },
  ],
};
const setup: FakeBarSettings = {
  ...ownerSetup(),
  displays: [
    { ...MACBOOK, id: "1", name: "Built-in", size: [1512, 945] },
    { ...HISENSE, id: "2", name: "DELL", size: [1080, 1920], origin: [1512, 0] },
  ],
};
const bar = barStatus(setup);
const row = (name: string, display: string): NamedWorkspace =>
  ({ name, color: null, displays: display ? [display] : [], enter: [], leave: [], keys: [], benches: [], commands: [] });
const rows = [row("Mail", ""), row("Design", "DELL")];
const live = (workspaces: ManagementStatus["workspaces"]): ManagementStatus => ({ ...status, enabled: true, workspaces });

function map(props: Partial<DesktopMapProps> = {}) {
  return <DesktopMap status={status} rows={rows} tiling={null} selected="1" bar={bar} onOpen={vi.fn()} {...props} />;
}

describe("DesktopMap", () => {
  it("opens a display, its bar settings or a Workspace", async () => {
    const user = userEvent.setup();
    const onOpen = vi.fn();
    render(map({ onOpen }));
    expect(screen.getByRole("button", { name: "Built-in, main display" })).toHaveAttribute("aria-pressed", "true");
    await user.click(screen.getByRole("button", { name: "DELL" }));
    expect(onOpen).toHaveBeenLastCalledWith({ kind: "displays", display: "2" });
    await user.click(screen.getByRole("button", { name: "Workspace bar on DELL" }));
    expect(onOpen).toHaveBeenLastCalledWith({ kind: "displays", display: "2", part: "bar" });
    await user.click(screen.getByRole("button", { name: "Design, Workspace 2" }));
    expect(onOpen).toHaveBeenLastCalledWith({ kind: "workspace", workspace: "Design", index: 1 });
    expect(screen.getByRole("list", { name: "Workspaces on Built-in" })).toHaveTextContent("Mail");
  });

  it("marks the only display as chosen when its settings are open", () => {
    render(map({ status: { ...status, displays: status.displays.slice(0, 1) } }));
    expect(screen.getByRole("button", { name: "Built-in, main display" })).toHaveAttribute("aria-pressed", "true");
  });

  it("shows a Workspace's number only once when it matches its name", () => {
    render(map({ rows: [rows[0], row("2", ""), row("7", "")] }));
    const shelf = within(screen.getByRole("list", { name: "Workspaces on Built-in" }));
    expect(shelf.getByRole("button", { name: "Workspace 2" })).toHaveTextContent(/^2$/);
    expect(shelf.getByRole("button", { name: "7, Workspace 3" })).toHaveTextContent("7");
  });

  it("keeps Workspaces on the correct shelf when monitors share a label", () => {
    const displays = [...status.displays, { ...status.displays[1], id: "3", workArea: { ...status.displays[1].workArea, x: 2592 } }];
    render(map({ status: { ...status, displays }, rows: [row("Design", "3"), row("Mail", "DELL")] }));
    const shelves = screen.getAllByRole("list", { name: "Workspaces on DELL" });
    expect(shelves[0]).toHaveTextContent("No Workspaces");
    expect(shelves[1]).toHaveTextContent("Design");
    expect(screen.getByRole("list", { name: "Workspaces on Built-in" })).toHaveTextContent("Mail");
  });

  it("says when the bar is off and leaves it out where there is none", () => {
    const { rerender } = render(map({ bar: { ...bar, enabled: false } }));
    expect(screen.getByRole("button", { name: "Workspace bar is off on DELL" })).toBeInTheDocument();
    rerender(map({ bar: null }));
    expect(screen.queryByRole("button", { name: /Workspace bar/ })).toBeNull();
  });

  it("draws each display's own bar where it sits", () => {
    const { container } = render(map({ bar: barStatus(applyBarRequest(setup, { display: { id: "2", position: "bottom" } })) }));
    const [builtIn, dell] = container.querySelectorAll(".dd");
    expect(builtIn.querySelector("main.workspace-bar")).toHaveClass("bar-capsules");
    expect(builtIn.querySelector(".bar-mini-notch")).toBeInTheDocument();
    expect(dell.querySelector("main.workspace-bar")).toHaveAttribute("data-side", "bottom");
    const area = dell.querySelector<HTMLElement>(".dd-area")!.style;
    const strip = screen.getByRole("button", { name: "Workspace bar on DELL" }).style;
    expect(parseFloat(area.top)).toBe(0);
    expect(parseFloat(area.height)).toBeCloseTo(parseFloat(strip.top));
    expect(parseFloat(strip.top) + parseFloat(strip.height)).toBeCloseTo(100);
    expect(parseFloat(strip.height)).toBeGreaterThanOrEqual(28 * 100 / 1920);
  });

  it("offers nothing to drag on a single display, and moves a Workspace between two", () => {
    const onMove = vi.fn();
    const { rerender } = render(map({ onMove, status: { ...status, displays: [status.displays[0]] } }));
    expect(screen.getByRole("button", { name: "Mail, Workspace 1" }).closest("li")).toHaveAttribute("draggable", "false");
    rerender(map({ onMove }));
    const dataTransfer = { setData: vi.fn(), effectAllowed: "" };
    const chip = screen.getByRole("button", { name: "Mail, Workspace 1" }).closest("li")!;
    fireEvent.dragStart(chip, { dataTransfer });
    fireEvent.drop(screen.getByRole("list", { name: "Workspaces on Built-in" }), { dataTransfer });
    expect(onMove).not.toHaveBeenCalled();
    fireEvent.dragStart(chip, { dataTransfer });
    fireEvent.drop(screen.getByRole("button", { name: "DELL" }), { dataTransfer });
    expect(onMove).toHaveBeenCalledWith("Mail", "2");
  });

  it("draws a disconnected display with the Workspaces waiting for it", async () => {
    const user = userEvent.setup();
    const onOpen = vi.fn();
    const away = [{ id: "H", name: "HISENSE", workspaces: ["Plan"], layout: false, gaps: false, bar: true }];
    const onShowAway = vi.fn();
    const { rerender } = render(map({ rows: [...rows, row("Plan", "HISENSE")], away, onOpen, onShowAway }));
    expect(screen.queryByRole("button", { name: "HISENSE, not connected" })).toBeNull();
    await user.click(screen.getByRole("switch", { name: "Show disconnected displays" }));
    expect(onShowAway).toHaveBeenCalledWith(true);
    rerender(map({ rows: [...rows, row("Plan", "HISENSE")], away, onOpen, onShowAway, showAway: true }));
    expect(screen.getByRole("switch", { name: "Show disconnected displays" })).toBeChecked();
    expect(within(screen.getByRole("list", { name: "Waiting for HISENSE" })).getByRole("button", { name: "Plan, Workspace 3, waiting" })).toBeVisible();
    await user.click(screen.getByRole("button", { name: "HISENSE, not connected" }));
    expect(onOpen).toHaveBeenLastCalledWith({ kind: "displays", display: "H" });
  });
});

describe("DesktopMap with live windows", () => {
  it("draws empty zones in place beside the focused stack", () => {
    render(map({ workspace: "Mail", rows: [{ ...rows[0], layout: "zones" }, rows[1]], status: live([
      { name: "Mail", displayId: "1", fallback: false, active: true, focused: true, members: 2, parked: 0,
        apps: ["Safari", "Notes"], zoneWindows: [{ zone: "halves-2", app: "Safari" }, { zone: "halves-2", app: "Notes" }] },
    ]) }));
    expect(screen.getByRole("img", { name: "Zone 1, empty" })).toBeInTheDocument();
    expect(screen.getByText("Safari +1").closest(".dd-win")).toHaveClass("focus");
  });

  it("draws the showing Workspace's windows with their apps, and says when a display has none", () => {
    render(map({ status: live([
      { name: "Mail", displayId: "1", fallback: false, active: true, focused: true, members: 2, parked: 0, apps: ["Safari", ""] },
      { name: "Design", displayId: "2", fallback: false, active: true, focused: false, members: 0, parked: 0, apps: [] },
    ]) }));
    expect(screen.getByText("Safari")).toBeInTheDocument();
    expect(screen.getByText("Window")).toBeInTheDocument();
    expect(screen.getByText("No windows on Design")).toBeInTheDocument();
  });

  it("draws Scrolling with the focused window between its neighbours, and still selects the display", async () => {
    const user = userEvent.setup();
    const onOpen = vi.fn();
    const scrolling = (centredApp?: number) => map({ onOpen, tiling: { inner: 0, outer: 0, scrolling: { peek: 10 }, displays: [{ id: "1", scrolling: { peek: 25 } }] }, status: live([
      { name: "Mail", displayId: "1", fallback: false, active: true, focused: true, members: 4, parked: 0, apps: ["Safari", "Notes", "Code", "Music"], activeLayout: "scrolling", centredApp },
    ]) });
    const { rerender } = render(scrolling(2));
    const window = (app: string) => screen.getByText(app).closest(".dd-win");
    expect(window("Code")).toHaveClass("focus");
    expect(window("Code")).toHaveStyle({ left: "25%", width: "50%" });
    expect(window("Notes")).toHaveStyle({ left: "0%" });
    expect(window("Music")).toHaveStyle({ left: "75%", width: "25%" });
    expect(screen.queryByText("Safari")).toBeNull();
    rerender(scrolling());
    expect(window("Notes")).toHaveClass("focus");
    await user.click(screen.getByRole("button", { name: "Built-in, main display" }));
    expect(onOpen).toHaveBeenLastCalledWith({ kind: "displays", display: "1" });
  });

  it("draws a Workspace that isn't showing without giving it live focus", () => {
    const { container } = render(map({ workspace: "Docs", rows: [rows[0], row("Docs", "Built-in")], status: live([
      { name: "Mail", displayId: "1", fallback: false, active: true, focused: true, members: 1, parked: 0, apps: ["Safari"] },
      { name: "Docs", displayId: "1", fallback: false, active: false, focused: false, members: 1, parked: 0, apps: ["Preview"] },
    ]) }));
    expect(screen.getByText("Preview")).toBeInTheDocument();
    expect(screen.queryByText("Safari")).toBeNull();
    expect(container.querySelector(".dd-win.focus")).toBeNull();
  });

  it("ignores a name-only zone rule when another remembered display shares that name", () => {
    render(map({ rows: [rows[1]], selected: "2", tiling: { displays: [{ name: "DELL", layout: "zones", zoneLayout: "thirds" }] },
      status: { ...status, displays: [status.displays[1]], knownDisplays: [{ id: "2", name: "DELL" }, { id: "3", name: "DELL" }] } }));
    expect(screen.getByText("Tiles")).toBeVisible();
    expect(screen.queryByRole("img", { name: /^Zone / })).toBeNull();
  });
});
