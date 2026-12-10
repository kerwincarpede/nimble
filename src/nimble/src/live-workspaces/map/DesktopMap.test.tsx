import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { ManagementStatus, NamedWorkspace } from "../api";
import DesktopMap from "./DesktopMap";
import MapPane from "./Panes";
import { mockCommands } from "../../test/mockCommands";

const status: ManagementStatus = {
  ownership: "manager",
  displays: [
    { id: "1", name: "Built-in", primary: true, builtIn: true, workArea: { x: 0, y: 0, width: 1512, height: 945 } },
    { id: "2", name: "DELL", primary: false, workArea: { x: 1512, y: 0, width: 1080, height: 1920 } },
  ],
};
const row = (name: string, display: string): NamedWorkspace =>
  ({ name, color: null, display, enter: [], leave: [], keys: [], benches: [], commands: [] });
const rows = [row("Mail", ""), row("Design", "DELL")];

describe("DesktopMap", () => {
  it("names every part and selects it", async () => {
    const user = userEvent.setup();
    const onSelect = vi.fn();
    render(<DesktopMap status={status} rows={rows} tiling={{ displays: [{ id: "2", layout: "accordion" }] }} platform="macos"
      selection={{ kind: "desktop" }} barOn paused={false} onSelect={onSelect} />);
    await user.click(screen.getByRole("button", { name: "DELL" }));
    expect(onSelect).toHaveBeenLastCalledWith({ kind: "display", display: "2" });
    await user.click(screen.getByRole("button", { name: "Workspace bar on DELL" }));
    expect(onSelect).toHaveBeenLastCalledWith({ kind: "bar", display: "2" });
    await user.click(screen.getByRole("button", { name: "Clock on DELL" }));
    expect(onSelect).toHaveBeenLastCalledWith({ kind: "barPart", part: "clock", display: "2" });
    await user.click(screen.getAllByRole("button", { name: "Focus highlight" })[0]);
    expect(onSelect).toHaveBeenLastCalledWith({ kind: "focus" });
    await user.click(screen.getByRole("button", { name: "Layout on DELL" }));
    expect(onSelect).toHaveBeenLastCalledWith({ kind: "layout", display: "2" });
    await user.click(screen.getByRole("button", { name: "Design, Workspace 2" }));
    expect(onSelect).toHaveBeenLastCalledWith({ kind: "workspace", workspace: "Design", index: 1 });
    expect(screen.getByRole("list", { name: "Workspaces on Built-in" })).toHaveTextContent("Mail");
  });

  it("shows a Workspace's number only once when it matches its name", async () => {
    const user = userEvent.setup();
    const onSelect = vi.fn();
    render(<DesktopMap status={status} rows={[rows[0], row("2", ""), row("7", "")]} tiling={null}
      platform="macos" selection={{ kind: "desktop" }} barOn paused={false} onSelect={onSelect} />);
    const shelf = within(screen.getByRole("list", { name: "Workspaces on Built-in" }));
    const numbered = shelf.getByRole("button", { name: "Workspace 2" });
    expect(numbered).toHaveTextContent(/^2$/);
    expect(shelf.getByRole("button", { name: "7, Workspace 3" })).toHaveTextContent("7");
    await user.click(numbered);
    expect(onSelect).toHaveBeenLastCalledWith({ kind: "workspace", workspace: "2", index: 1 });
  });

  it("keeps Workspaces on the correct shelf when monitors share a label", () => {
    const displays = [status.displays[0], status.displays[1], {
      ...status.displays[1], id: "3", workArea: { ...status.displays[1].workArea, x: 2592 },
    }];
    render(<DesktopMap status={{ ...status, displays }} rows={[row("Design", "3"), row("Mail", "DELL")]}
      tiling={null} platform="macos" selection={{ kind: "desktop" }} barOn paused={false} onSelect={vi.fn()} />);
    const shelves = screen.getAllByRole("list", { name: "Workspaces on DELL" });
    expect(shelves[0]).not.toHaveTextContent("Design");
    expect(shelves[1]).toHaveTextContent("Design");
    expect(screen.getByRole("list", { name: "Workspaces on Built-in" })).toHaveTextContent("Mail");
  });

  it("removes and restores the numbers on the display a Workspace moves from", () => {
    const map = (workspaces: NamedWorkspace[]) => <DesktopMap status={status} rows={workspaces} tiling={null}
      platform="macos" selection={{ kind: "desktop" }} barOn paused={false} onSelect={vi.fn()} />;
    const { rerender } = render(map(rows));
    expect(screen.getByRole("button", { name: "Workspace numbers on DELL" })).toHaveTextContent("2");
    rerender(map([rows[0], row("Design", "Built-in")]));
    expect(screen.queryByRole("button", { name: "Workspace numbers on DELL" })).toBeNull();
    expect(screen.getByRole("button", { name: "Clock on DELL" })).toBeVisible();
    rerender(map(rows));
    expect(screen.getByRole("button", { name: "Workspace numbers on DELL" })).toHaveTextContent("2");
  });

  it("draws a dashed strip while the bar is off and hides the bar off macOS", async () => {
    const user = userEvent.setup();
    const onSelect = vi.fn();
    const { rerender } = render(<DesktopMap status={status} rows={rows} tiling={null} platform="macos"
      selection={{ kind: "focus" }} barOn={false} paused onSelect={onSelect} />);
    await user.click(screen.getByRole("button", { name: /Workspace bar is off on DELL/ }));
    expect(onSelect).toHaveBeenLastCalledWith({ kind: "bar", display: "2" });
    expect(screen.getAllByRole("button", { name: "Focus highlight" })[0]).toHaveClass("paused");
    rerender(<DesktopMap status={status} rows={rows} tiling={null} platform="windows"
      selection={{ kind: "desktop" }} barOn paused={false} onSelect={onSelect} />);
    expect(screen.queryByRole("button", { name: /Workspace bar/ })).toBeNull();
  });
});

describe("DesktopMap with live windows", () => {
  it("draws empty zones in place beside the focused stack", () => {
    const live: ManagementStatus = { ...status, enabled: true, workspaces: [
      { name: "Mail", displayId: "1", fallback: false, active: true, focused: true, members: 2, parked: 0,
        apps: ["Safari", "Notes"], zoneWindows: [{ zone: "halves-2", app: "Safari" }, { zone: "halves-2", app: "Notes" }] },
    ] };
    render(<DesktopMap status={live} rows={[{ ...rows[0], layout: "zones" }, rows[1]]} tiling={null} platform="macos"
      selection={{ kind: "workspace", workspace: "Mail", index: 0 }} barOn paused={false} onSelect={vi.fn()} />);
    expect(screen.getByRole("img", { name: "Zone 1, empty" })).toHaveClass("empty");
    expect(screen.getByRole("img", { name: "Zone 2" })).not.toHaveClass("empty");
    expect(screen.getAllByRole("button", { name: "Focus highlight" }).find((button) => button.textContent?.includes("Safari")))
      .toHaveTextContent("Safari +1");
    expect(screen.getByText("Mail’s layout")).toBeVisible();
  });

  it("draws the showing Workspace's windows with their apps, and says when a display has none", () => {
    const live: ManagementStatus = { ...status, enabled: true, workspaces: [
      { name: "Mail", displayId: "1", fallback: false, active: true, focused: true, members: 2, parked: 0, apps: ["Safari", ""] },
      { name: "Design", displayId: "2", fallback: false, active: true, focused: false, members: 0, parked: 0, apps: [] },
    ] };
    render(<DesktopMap status={live} rows={[{ ...rows[0], layout: "tiles" }, rows[1]]} tiling={null} platform="macos" selection={{ kind: "desktop" }} barOn paused={false} onSelect={vi.fn()} />);
    expect(screen.getAllByRole("button", { name: "Focus highlight" })[0]).toHaveTextContent("Safari");
    expect(screen.getByRole("button", { name: "Window window on Built-in" })).toBeInTheDocument();
    expect(screen.getByText("No windows on Design")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Sample window/ })).toBeNull();
  });

  it("identifies an inactive Workspace preview on the focused display without giving it live focus", () => {
    const live: ManagementStatus = { ...status, enabled: true, workspaces: [
      { name: "Mail", displayId: "1", fallback: false, active: true, focused: true, members: 1, parked: 0, apps: ["Safari"] },
      { name: "Docs", displayId: "1", fallback: false, active: false, focused: false, members: 1, parked: 0, apps: ["Preview"] },
    ] };
    render(<DesktopMap status={live} rows={[{ ...rows[0], layout: "tiles" }, { ...row("Docs", "Built-in"), layout: "tiles" }]}
      tiling={null} platform="macos" selection={{ kind: "workspace", workspace: "Docs", index: 1 }} barOn paused={false} onSelect={vi.fn()} />);
    expect(screen.getByText("Docs’s layout")).toBeVisible();
    expect(screen.getByRole("button", { name: "Preview window on Built-in" })).toBeVisible();
    const map = screen.getByRole("region", { name: "Your desktop" });
    expect(within(map).getAllByRole("button", { name: "Focus highlight" })).toHaveLength(1);
    expect(within(screen.getByRole("navigation", { name: "Next actions" })).getByRole("button", { name: "Focus highlight" })).toBeVisible();
  });

  it("ignores a name-only zone rule when another remembered display shares that name", () => {
    const remembered: ManagementStatus = {
      ...status,
      displays: [status.displays[1]],
      knownDisplays: [{ id: "2", name: "DELL" }, { id: "3", name: "DELL" }],
    };
    render(<DesktopMap status={remembered} rows={[rows[1]]}
      tiling={{ displays: [{ name: "DELL", layout: "zones", zoneLayout: "thirds" }] }}
      platform="macos" selection={{ kind: "desktop" }} barOn paused={false} onSelect={vi.fn()} />);
    expect(screen.queryByRole("img", { name: /^Zone / })).toBeNull();
  });
});

describe("DesktopMap around the displays", () => {
  it("dims hidden readings, sums up the displays and clears the selection", async () => {
    const user = userEvent.setup();
    const onSelect = vi.fn();
    render(<DesktopMap status={status} rows={rows} tiling={null} platform="macos" selection={{ kind: "focus" }} barOn paused={false}
      onSelect={onSelect} hiddenReadings={{ "2": ["memory"] }} />);
    expect(screen.getByRole("button", { name: "Memory on DELL, hidden" })).toHaveClass("off");
    expect(screen.getByRole("button", { name: "Memory on Built-in" })).not.toHaveClass("off");
    expect(screen.getByText("2 displays · Built-in is main")).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Clear selection" }));
    expect(onSelect).toHaveBeenLastCalledWith({ kind: "desktop" });
  });

  it("goes to the parts the map doesn't draw, and keeps the selection when a key or shortcut is pressed", async () => {
    const user = userEvent.setup();
    const onSelect = vi.fn();
    const onCreate = vi.fn();
    render(<DesktopMap status={status} rows={rows} tiling={null} platform="macos" selection={{ kind: "desktop" }} barOn={false} paused={false}
      onSelect={onSelect} onCreate={onCreate} />);
    expect(screen.queryByRole("button", { name: "Clear selection" })).toBeNull();
    const nav = within(screen.getByRole("navigation", { name: "Next actions" }));
    await user.click(nav.getByRole("button", { name: "Workspace bar · Off" }));
    expect(onSelect).toHaveBeenLastCalledWith({ kind: "bar", display: null });
    await user.click(nav.getByRole("button", { name: "Focus highlight" }));
    expect(onSelect).toHaveBeenLastCalledWith({ kind: "focus" });
    for (const [name, page] of [["Layout and spacing", "layout"], ["Keys", "keys"], ["App rules", "rules"], ["Events", "events"]] as const) {
      await user.click(nav.getByRole("button", { name }));
      expect(onSelect).toHaveBeenLastCalledWith({ kind: "setup", page });
    }
    await user.click(nav.getByRole("button", { name: "New Workspace" }));
    expect(onCreate).toHaveBeenLastCalledWith({});
    await user.click(screen.getByRole("button", { name: "Workspace keys" }));
    await user.click(screen.getByRole("button", { name: "⌥3: free" }));
    expect(onCreate).toHaveBeenLastCalledWith({ digit: "3" });
    expect(onSelect).toHaveBeenLastCalledWith({ kind: "setup", page: "events" });
  });

  it("leaves out the bar and Workspace keys shortcuts off macOS", () => {
    render(<DesktopMap status={status} rows={rows} tiling={null} platform="linux" selection={{ kind: "desktop" }} barOn paused={false} onSelect={vi.fn()} />);
    expect(screen.queryByRole("button", { name: "Workspace keys" })).toBeNull();
    expect(within(screen.getByRole("navigation", { name: "Next actions" })).queryByRole("button", { name: /Workspace bar/ })).toBeNull();
  });
});

describe("MapPane", () => {
  const base = { status, rows, tiling: null, macos: true, saveStatus: null, onCreate: vi.fn() };
  it("opens a guide-first pane for each part", async () => {
    const user = userEvent.setup();
    mockCommands({ bar_settings: () => ({ enabled: true, menuBarAutoHide: true, preset: "Default", presets: [], displays: [
      { id: "2", name: "DELL", notched: false, layout: "auto", widgets: [] },
    ] }) });
    const onSelect = vi.fn();
    const { rerender } = render(<MapPane {...base} selection={{ kind: "display", display: "2" }} onSelect={onSelect} />);
    expect(screen.getByRole("heading", { name: "DELL" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /Design/ }));
    expect(onSelect).toHaveBeenLastCalledWith({ kind: "workspace", workspace: "Design", index: 1 });
    await user.click(screen.getByRole("button", { name: "+ New Workspace" }));
    expect(base.onCreate).toHaveBeenLastCalledWith({ display: "2" });
    expect(screen.getByRole("radio", { name: "Global default · Tiles" })).toBeChecked();
    expect(screen.getByRole("radio", { name: "Tiles" })).toBeDisabled();
    rerender(<MapPane {...base} selection={{ kind: "bar", display: "2" }} onSelect={onSelect} />);
    expect(screen.getByRole("heading", { name: "Workspace bar" })).toBeVisible();
    expect(await screen.findByRole("button", { name: "Edit look…" })).toBeVisible();
    expect(screen.getByRole("button", { name: "Readings on DELL…" })).toBeVisible();
    expect(screen.getByRole("combobox", { name: "Bar layout" })).toHaveTextContent("Default");
    rerender(<MapPane {...base} selection={{ kind: "barPart", part: "numbers", display: "2" }} onSelect={onSelect} />);
    expect(await screen.findByRole("radiogroup", { name: "Current Workspace" })).toBeVisible();
    expect(screen.queryByRole("button", { name: /Readings/ })).toBeNull();
    rerender(<MapPane {...base} selection={{ kind: "barPart", part: "clock", display: "2" }} onSelect={onSelect} />);
    expect(screen.queryByRole("button", { name: "Edit look…" })).toBeNull();
    rerender(<MapPane {...base} selection={{ kind: "focus" }} onSelect={onSelect} />);
    expect(screen.getByRole("switch", { name: "Highlight the focused window" })).toBeInTheDocument();
    expect(screen.getByRole("radiogroup", { name: "Presets" })).toBeVisible();
    expect(screen.getByRole("button", { name: /^When it shows/ })).toBeVisible();
    rerender(<MapPane {...base} selection={{ kind: "display", display: "2" }} barOn={false} onSelect={onSelect} />);
    expect(screen.getByRole("switch", { name: "Workspace bar" })).not.toBeChecked();
    const saveTiling = vi.fn();
    rerender(<MapPane {...base} selection={{ kind: "layout", display: "1" }} onSelect={onSelect} saveTiling={saveTiling} />);
    expect(screen.getByText(/^Shared gaps:/)).toBeVisible();
    await user.click(screen.getByRole("switch", { name: "Own gaps for Built-in" }));
    expect(saveTiling.mock.calls[0][0]({})).toEqual({ displays: [{ name: "Built-in", inner: { horizontal: 8 } }] });
    rerender(<MapPane {...base} tiling={{ displays: [{ name: "Built-in", outer: { top: 30 } }] }} selection={{ kind: "layout", display: "1" }}
      onSelect={onSelect} saveTiling={saveTiling} />);
    expect(screen.getByRole("spinbutton", { name: "Built-in Top" })).toHaveValue(30);
    await user.click(screen.getByRole("switch", { name: "Own gaps for Built-in" }));
    expect(saveTiling.mock.calls[1][0]({ displays: [{ name: "Built-in", outer: { top: 30 } }] })).toEqual({});
    rerender(<MapPane {...base} selection={{ kind: "desktop" }} onSelect={onSelect} />);
    await user.click(screen.getByRole("button", { name: "New Workspace" }));
    expect(base.onCreate).toHaveBeenCalled();
  });
});

describe("Workspace keys", () => {
  it("opens from the map header and shows each key and both modes", async () => {
    const user = userEvent.setup();
    const onSelect = vi.fn();
    const onCreate = vi.fn();
    render(<DesktopMap status={status} rows={rows} platform="macos" selection={{ kind: "desktop" }} barOn paused={false} onSelect={onSelect} onCreate={onCreate}
      tiling={{ shortcuts: { direct: { "alt+2": "workspace-switch Design", "alt+shift+1": "workspace-send-and-follow Mail", "alt+0": "balance" } } }} />);
    const trigger = screen.getByRole("button", { name: "Workspace keys" });
    const open = async () => {
      await user.click(trigger);
      return within(screen.getByRole("dialog", { name: "Workspace keys" }));
    };
    expect(trigger.closest("header")).toHaveTextContent("Your desktop");
    expect(trigger).toHaveAttribute("aria-expanded", "false");
    expect(screen.queryByRole("dialog", { name: "Workspace keys" })).toBeNull();
    let keys = await open();
    expect(trigger).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByRole("dialog", { name: "Workspace keys" })).toHaveFocus();
    expect(keys.getByRole("button", { name: "⌥2: switch to Design" })).toHaveTextContent("Design");
    await user.click(keys.getByRole("button", { name: "⌥2: switch to Design" }));
    expect(onSelect).toHaveBeenLastCalledWith({ kind: "workspace", workspace: "Design", index: 1 });
    expect(trigger).toHaveAttribute("aria-expanded", "false");
    await user.click((await open()).getByRole("button", { name: "⌥0 evens out window sizes" }));
    expect(onSelect).toHaveBeenLastCalledWith({ kind: "setup", page: "keys" });
    await user.click((await open()).getByRole("button", { name: "⌥1: free" }));
    expect(onCreate).toHaveBeenLastCalledWith({ digit: "1" });
    keys = await open();
    await user.click(keys.getByRole("radio", { name: "Send and follow" }));
    expect(keys.getByRole("button", { name: "⌥⇧1: send the window to Mail" })).toHaveTextContent("Mail");
    expect(keys.getByText("Option Shift")).toBeInTheDocument();
    await user.click(keys.getByRole("button", { name: "Edit shortcuts" }));
    expect(onSelect).toHaveBeenLastCalledWith({ kind: "setup", page: "keys" });
  });

  it("dismisses with Escape or an outside click and returns focus after Escape", async () => {
    const user = userEvent.setup();
    render(<DesktopMap status={status} rows={rows} tiling={null} platform="macos" selection={{ kind: "desktop" }} barOn paused={false} onSelect={vi.fn()} />);
    const trigger = screen.getByRole("button", { name: "Workspace keys" });
    await user.click(trigger);
    await user.keyboard("{Escape}");
    expect(trigger).toHaveFocus();
    expect(trigger).toHaveAttribute("aria-expanded", "false");
    await user.click(trigger);
    await user.click(screen.getByRole("heading", { name: "Your desktop" }));
    expect(trigger).toHaveAttribute("aria-expanded", "false");
  });

  it("opens Keys for a free key when New Workspace isn't available", async () => {
    const user = userEvent.setup();
    const onSelect = vi.fn();
    render(<DesktopMap status={status} rows={rows} tiling={null} platform="macos" selection={{ kind: "desktop" }} barOn paused={false} onSelect={onSelect} />);
    await user.click(screen.getByRole("button", { name: "Workspace keys" }));
    await user.click(screen.getByRole("button", { name: "⌥0: free" }));
    expect(onSelect).toHaveBeenLastCalledWith({ kind: "setup", page: "keys" });
  });
});

describe("the display layout pane", () => {
  it.each(["layout", "display"] as const)("sets and clears an override from the %s pane", async (kind) => {
    const user = userEvent.setup();
    const saveTiling = vi.fn();
    const onSelect = vi.fn();
    const { rerender } = render(<MapPane status={status} rows={rows} tiling={{ layout: "tiles" }} macos={false} saveStatus={null} onCreate={vi.fn()}
      selection={{ kind, display: "2" }} onSelect={onSelect} saveTiling={saveTiling} />);
    expect(screen.getByRole("radio", { name: "Global default · Tiles" })).toBeChecked();
    expect(screen.getByRole("radio", { name: "Zones" })).toBeDisabled();
    await user.click(screen.getByRole("radio", { name: /Accordion/ }));
    const update = saveTiling.mock.calls[0][0] as (settings: object) => object;
    expect(update({ layout: "tiles" })).toEqual({ layout: "tiles", displays: [{ name: "DELL", layout: "accordion" }] });
    rerender(<MapPane status={status} rows={rows} tiling={{ layout: "tiles", displays: [{ name: "DELL", layout: "accordion" }] }} macos={false} saveStatus={null}
      onCreate={vi.fn()} selection={{ kind, display: "2" }} onSelect={onSelect} saveTiling={saveTiling} />);
    expect(screen.getByRole("radio", { name: /Accordion/ })).toBeChecked();
    await user.click(screen.getByRole("radio", { name: "Global default · Tiles" }));
    const reset = saveTiling.mock.calls[1][0] as (settings: object) => object;
    expect(reset({ layout: "tiles", displays: [{ name: "DELL", layout: "accordion" }] })).toEqual({ layout: "tiles" });
  });
});
