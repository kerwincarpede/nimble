import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { choose } from "../../test/choose";
import { replaceText } from "../../test/replaceText";
import { describe, expect, it, vi } from "vitest";
import { HostContext } from "../../app/platform";
import { mockCommands } from "../../test/mockCommands";
import type { NamedWorkspace, WorkspaceSnapshot } from "../api";
import { prepareCommit, savedLayoutUsages, scopeKey } from "./commit";
import { changeDraft, resolveDraft } from "./draft";
import { HALVES } from "./presets";
import { DEFAULT_LEVEL, resolveZones } from "./settings";
import ZoneEditor from "./ZoneEditor";
import ZoneOverlayWindow from "./ZoneOverlayWindow";
import type { ZoneOverlayState } from "./api";

const home = { id: "built-in", name: "Built-in", primary: true, workArea: { x: 0, y: 0, width: 1600, height: 1000 }, availableArea: { x: 0, y: 32, width: 1600, height: 968 } };
const external = { id: "external", name: "Studio", primary: false, workArea: { x: -1600, y: 0, width: 1600, height: 900 } };
const docs: NamedWorkspace = { name: "Docs", displays: [external.id], color: null, enter: [], leave: [], keys: [], benches: [], commands: [] };
const saved = { id: "desk", name: "Desk", zones: HALVES.zones };
const base: WorkspaceSnapshot = {
  folder: "/nimble", revision: "r1", problem: null, notice: null, upgraded: false, upgradeError: null,
  benches: [], overlay: "", leaderKeys: [], workspaces: [docs],
  status: { ownership: "disabled", displays: [home, external], knownDisplays: [{ id: "away", name: "Away" }] },
  tiling: { layout: "tiles" },
};

describe("zone settings", () => {
  it("inherits the layout and the named zones from separate levels, including when a display disconnects", () => {
    const rows = [{ ...docs, layout: "zones" as const, zoneLayout: "thirds", displayLayouts: { [external.id]: { zoneLayout: saved.id } } }];
    const settings = { layout: "accordion" as const, zoneLayouts: [saved], displays: [{ id: external.id, layout: "tiles" as const, zoneLayout: "halves" }] };
    const context = { workspace: docs.name, display: external.id };
    const snapshot = { ...base, workspaces: rows, tiling: settings };
    expect(resolveZones(context, settings, rows, base.status.displays)).toMatchObject({ layout: "zones", layoutSource: { workspace: docs.name, display: null }, zones: saved, zoneSource: context });
    expect(resolveZones({ ...context, display: home.id }, settings, rows, [home]).zones.id).toBe("thirds");
    const draft = changeDraft([], context, { zoneLayout: null });
    expect(resolveDraft(draft, context, snapshot, base.status.displays).zones.id).toBe("thirds");
    expect(resolveDraft(changeDraft(draft, context, { layout: "tiles" }), context, snapshot, base.status.displays).layout).toBe("tiles");
  });

  it("inherits when matching by display name is ambiguous", () => {
    const other = { ...external, id: "same-name" };
    const settings = { zoneLayout: "thirds", displays: [{ name: external.name, zoneLayout: "halves" }] };
    expect(resolveZones({ workspace: null, display: external.id }, settings, [], [external, other]).zones.id).toBe("thirds");
    expect(resolveZones({ workspace: null, display: external.id }, settings, [], [external]).zones.id).toBe("halves");
  });
});

describe("zone editor", () => {
  it("uses the two pickers, stores the preset independently and applies once", async () => {
    const user = userEvent.setup();
    const onApply = vi.fn().mockResolvedValue(undefined);
    const onClose = vi.fn();
    render(<ZoneEditor snapshot={base} target={{ level: DEFAULT_LEVEL }} onApply={onApply} onClose={onClose} />);
    const dialog = screen.getByRole("dialog");
    expect(within(dialog).getByText("Workspace bar")).toBeVisible();
    await user.click(within(dialog).getByRole("button", { name: "Workspace, every Workspace" }));
    const workspaceMenu = within(dialog).getByRole("listbox", { name: "Workspace" });
    const every = within(workspaceMenu).getByRole("option", { name: "Every Workspace" });
    expect(every).toHaveFocus();
    await user.keyboard("{ArrowDown}");
    const docsOption = within(workspaceMenu).getByRole("option", { name: "Docs" });
    expect(docsOption).toHaveFocus();
    await user.click(docsOption);
    await user.click(within(dialog).getByRole("button", { name: "Display, every display" }));
    const displayMenu = within(dialog).getByRole("listbox", { name: "Display" });
    expect(within(displayMenu).getByRole("option", { name: /Away/ })).toHaveTextContent("Not connected");
    await user.keyboard("{Escape}");
    expect(onClose).not.toHaveBeenCalled();
    await user.click(within(dialog).getByRole("button", { name: "Display, every display" }));
    await user.click(within(within(dialog).getByRole("listbox", { name: "Display" })).getByRole("option", { name: "Studio" }));
    await user.click(within(dialog).getByRole("radio", { name: "Thirds" }));
    expect(within(dialog).getByRole("switch", { name: "Use zones" })).not.toBeChecked();
    expect(onApply).not.toHaveBeenCalled();
    await user.click(within(dialog).getByRole("button", { name: "Apply" }));
    await waitFor(() => expect(onClose).toHaveBeenCalledOnce());
    expect(onApply.mock.calls[0][1]).toEqual({
      layouts: [],
      levels: [{ workspace: docs.name, display: external.id, settings: { zoneLayout: "thirds" } }],
    });
  });

  it("starts a display without its own zones from one zone that fills it, and explains the space zones share", async () => {
    const user = userEvent.setup();
    const onApply = vi.fn().mockResolvedValue(undefined);
    const snapshot = { ...base, tiling: { zoneLayout: saved.id, zoneLayouts: [saved] } };
    render(<ZoneEditor snapshot={snapshot} target={{ level: { workspace: null, display: home.id } }} onApply={onApply} onClose={vi.fn()} />);
    const dialog = within(screen.getByRole("dialog"));
    expect(dialog.getByRole("radio", { name: "Whole display" })).toBeChecked();
    expect(dialog.getAllByRole("button", { name: /^Zone \d,/ })).toHaveLength(1);
    expect(dialog.getByRole("button", { name: "Zone 1, 1580 by 948 points" })).toBeVisible();
    expect(dialog.getByText("Zones share 1580 × 948 pt of Built-in’s 1600 × 1000 pt. The rest: 32 pt for the Workspace bar; 10 pt around the edge; 8 pt between zones.")).toBeVisible();
    await user.click(dialog.getByRole("button", { name: "Undo" }));
    expect(dialog.getAllByRole("button", { name: /^Zone \d,/ })).toHaveLength(2);
    await user.click(dialog.getByRole("button", { name: "Redo" }));
    await user.click(dialog.getByRole("button", { name: "Apply" }));
    await waitFor(() => expect(onApply).toHaveBeenCalledOnce());
    expect(onApply.mock.calls[0][1]).toEqual({ layouts: [], levels: [{ workspace: null, display: home.id, settings: { zoneLayout: "whole" } }] });
  });

  it("gives a layout its own spacing over the display’s gaps", async () => {
    const user = userEvent.setup();
    const onApply = vi.fn().mockResolvedValue(undefined);
    const snapshot = { ...base, tiling: { displays: [{ id: home.id, zoneLayout: "halves" }] } };
    render(<ZoneEditor snapshot={snapshot} target={{ level: { workspace: null, display: home.id } }} onApply={onApply} onClose={vi.fn()} />);
    const dialog = within(screen.getByRole("dialog"));
    expect(dialog.getByText("Halves uses Built-in’s gaps.")).toBeVisible();
    expect(dialog.getByRole("button", { name: "Zone 1, 786 by 948 points" })).toBeVisible();
    await user.click(dialog.getByRole("switch", { name: "Own spacing for this layout" }));
    const spacing = within(dialog.getByRole("group", { name: "Spacing for Halves" }));
    expect(spacing.getByRole("spinbutton", { name: "Halves Top" })).toHaveAttribute("placeholder", "10");
    await replaceText(user, spacing.getByRole("spinbutton", { name: "Halves Top" }), "100");
    await user.tab();
    await replaceText(user, spacing.getByRole("spinbutton", { name: "Halves Side by side" }), "20");
    await user.tab();
    expect(await dialog.findByRole("button", { name: "Zone 1, 780 by 858 points" })).toBeVisible();
    expect(dialog.getByText(/100 top, 10 bottom, 10 left and 10 right around the edge; 20 pt side by side and 8 pt stacked between zones\./)).toBeVisible();
    await user.click(dialog.getByRole("button", { name: "Apply" }));
    await waitFor(() => expect(onApply).toHaveBeenCalledOnce());
    const [, batch] = onApply.mock.calls[0];
    expect(batch.layouts[0].value).toMatchObject({ name: "Halves for Built-in", spacing: { inner: { horizontal: 20 }, outer: { top: 100 } } });
    expect(batch.levels[0].settings.zoneLayout).toBe(batch.layouts[0].id);
  });

  it("names a layout and saves a copy as a new layout", async () => {
    const user = userEvent.setup();
    const onApply = vi.fn().mockResolvedValue(undefined);
    const snapshot = { ...base, tiling: { zoneLayouts: [saved], displays: [{ id: home.id, zoneLayout: saved.id }] } };
    const { unmount } = render(<ZoneEditor snapshot={snapshot} target={{ level: { workspace: null, display: home.id } }} onApply={onApply} onClose={vi.fn()} />);
    let dialog = within(screen.getByRole("dialog"));
    const name = dialog.getByRole("textbox", { name: "Layout name" });
    await replaceText(user, name, "Coding");
    await user.keyboard("{Enter}");
    expect(dialog.getByText("Edited ·")).toBeVisible();
    await user.click(dialog.getByRole("button", { name: "Apply" }));
    await waitFor(() => expect(onApply).toHaveBeenCalledOnce());
    expect(onApply.mock.calls[0][1].layouts).toEqual([{ id: saved.id, value: { ...saved, name: "Coding" } }]);
    unmount();

    render(<ZoneEditor snapshot={snapshot} target={{ level: { workspace: null, display: home.id } }} onApply={onApply} onClose={vi.fn()} />);
    dialog = within(screen.getByRole("dialog"));
    await user.click(dialog.getByRole("button", { name: "Save as a new layout" }));
    expect(dialog.getByRole("textbox", { name: "Layout name" })).toHaveValue("Desk copy");
    await user.click(dialog.getByRole("button", { name: "Apply" }));
    await waitFor(() => expect(onApply).toHaveBeenCalledTimes(2));
    const [, batch] = onApply.mock.calls[1];
    expect(batch.layouts).toHaveLength(1);
    expect(batch.layouts[0].id).not.toBe(saved.id);
    expect(batch.layouts[0].value).toMatchObject({ name: "Desk copy", zones: saved.zones });
    expect(batch.levels).toEqual([{ workspace: null, display: home.id, displayRuleName: undefined, settings: { layout: undefined, zoneLayout: batch.layouts[0].id } }]);
  });

  it("keeps zones a display already has and closes on Apply when nothing changed", async () => {
    const user = userEvent.setup();
    const onApply = vi.fn();
    const onClose = vi.fn();
    const snapshot = { ...base, tiling: { displays: [{ id: home.id, zoneLayout: "thirds" }] } };
    render(<ZoneEditor snapshot={snapshot} target={{ level: { workspace: null, display: home.id } }} onApply={onApply} onClose={onClose} />);
    const dialog = within(screen.getByRole("dialog"));
    expect(dialog.getByRole("radio", { name: "Thirds" })).toBeChecked();
    await user.click(dialog.getByRole("button", { name: "Apply" }));
    expect(onClose).toHaveBeenCalledOnce();
    expect(onApply).not.toHaveBeenCalled();
  });

  it("slices a zone where it is clicked, turns the cut with Shift and merges zones dragged across", async () => {
    const user = userEvent.setup();
    const canvasRect = { left: 0, top: 0, right: 1600, bottom: 1000, width: 1600, height: 1000, x: 0, y: 0, toJSON: () => ({}) };
    const rect = vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
      return this.classList.contains("zone-canvas") ? canvasRect : { ...canvasRect, right: 0, bottom: 0, width: 0, height: 0 };
    });
    const snapshot = { ...base, tiling: { displays: [{ id: home.id, zoneLayout: "halves" }] } };
    render(<ZoneEditor snapshot={snapshot} target={{ level: { workspace: null, display: home.id } }} onApply={vi.fn()} onClose={vi.fn()} />);
    const dialog = within(screen.getByRole("dialog"));
    const zoneButtons = () => dialog.getAllByRole("button", { name: /^Zone \d,/ });
    const region = (name: RegExp) => dialog.getByRole("button", { name }).closest(".zone-region")!;
    const click = (target: Element, x: number, y: number) => {
      fireEvent.pointerDown(target, { button: 0, pointerId: 1, clientX: x, clientY: y });
      fireEvent.pointerUp(target, { button: 0, pointerId: 1, clientX: x, clientY: y });
    };
    fireEvent.pointerMove(region(/^Zone 1,/), { pointerId: 1, clientX: 400, clientY: 520 });
    expect(dialog.getByText(/^\d+ \/ \d+ pt$/)).toBeVisible();
    click(region(/^Zone 1,/), 400, 520);
    expect(zoneButtons()).toHaveLength(3);
    expect(dialog.getByRole("button", { name: "Zone 1, 786 by 470 points" })).toBeVisible();
    fireEvent.keyDown(window, { key: "Shift" });
    click(region(/^Zone 3,/), 1000, 500);
    fireEvent.keyUp(window, { key: "Shift" });
    expect(zoneButtons()).toHaveLength(4);
    expect(dialog.getByRole("button", { name: /^Zone 3, \d+ by 948 points$/ })).toBeVisible();
    const from = region(/^Zone 1,/);
    fireEvent.pointerDown(from, { button: 0, pointerId: 2, clientX: 300, clientY: 200 });
    fireEvent.pointerMove(from, { pointerId: 2, clientX: 300, clientY: 800 });
    fireEvent.pointerUp(from, { button: 0, pointerId: 2, clientX: 300, clientY: 800 });
    await user.click(dialog.getByRole("button", { name: "Merge 2 zones" }));
    expect(zoneButtons()).toHaveLength(3);
    rect.mockRestore();
  });

  it("edits point sizes, supports keyboard, undo and redo, and discards on Escape", async () => {
    const user = userEvent.setup();
    const close = vi.fn();
    const apply = vi.fn();
    render(<ZoneEditor snapshot={base} target={{ level: { workspace: null, display: home.id } }} onApply={apply} onClose={close} />);
    const dialog = screen.getByRole("dialog");
    const area = within(dialog);
    await user.click(area.getByRole("radio", { name: "Halves" }));
    await user.click(area.getByRole("button", { name: /^Zone 1,/ }));
    expect(area.getByRole("heading", { name: "Zone 1" })).toBeVisible();
    const width = area.getByRole("spinbutton", { name: "Width" });
    await replaceText(user, width, "900");
    await user.tab();
    expect(area.getByRole("button", { name: /^Zone 1, 900 by/ })).toBeVisible();
    area.getByRole("button", { name: /^Zone 1, 900 by/ }).focus();
    await user.keyboard("h");
    expect(area.getByRole("button", { name: /^Zone 3,/ })).toBeVisible();
    await user.click(area.getByRole("button", { name: "Undo" }));
    expect(area.queryByRole("button", { name: /^Zone 3,/ })).toBeNull();
    await user.keyboard("{Control>}{Shift>}Z{/Shift}{/Control}");
    expect(area.getByRole("button", { name: /^Zone 3,/ })).toBeVisible();
    area.getByRole("button", { name: /^Zone 1,/ }).focus();
    await user.keyboard("{Escape}");
    expect(close).toHaveBeenCalledOnce();
    expect(apply).not.toHaveBeenCalled();
  });

  it("takes back a typed size on Escape and keeps the other edits", async () => {
    const user = userEvent.setup();
    const close = vi.fn();
    render(<ZoneEditor snapshot={base} target={{ level: { workspace: null, display: home.id } }} onApply={vi.fn()} onClose={close} />);
    const area = within(screen.getByRole("dialog"));
    await user.click(area.getByRole("radio", { name: "Halves" }));
    await user.click(area.getByRole("button", { name: /^Zone 1,/ }));
    await user.click(area.getByRole("button", { name: "Top and bottom" }));
    const width = area.getByRole("spinbutton", { name: "Width" });
    const before = Number((width as HTMLInputElement).value);
    await replaceText(user, width, "900");
    await user.keyboard("{Escape}");
    expect(close).not.toHaveBeenCalled();
    expect(width).toHaveValue(before);
    await user.tab();
    expect(area.getByRole("button", { name: new RegExp(`^Zone 1, ${before} by`) })).toBeVisible();
    expect(area.getByRole("button", { name: /^Zone 3,/ })).toBeVisible();
    width.focus();
    await user.keyboard("{Escape}");
    expect(close).toHaveBeenCalledOnce();
  });

  it("moves the keyboard to a clicked zone where clicking a button does not focus it", async () => {
    const user = userEvent.setup();
    render(<ZoneEditor snapshot={base} target={{ level: { workspace: null, display: home.id } }} onApply={vi.fn()} onClose={vi.fn()} />);
    const dialog = screen.getByRole("dialog");
    const area = within(dialog);
    await user.click(area.getByRole("radio", { name: "Halves" }));
    dialog.addEventListener("mousedown", (event) => {
      event.preventDefault();
      dialog.focus();
    });
    await user.click(area.getByRole("button", { name: /^Zone 2,/ }));
    await user.keyboard("{ArrowLeft}");
    expect(area.getByRole("button", { name: /^Zone 1,/ })).toHaveAttribute("aria-pressed", "true");
    await user.click(area.getByRole("button", { name: /^Zone 2,/ }));
    await user.keyboard("h");
    expect(area.getByRole("button", { name: /^Zone 3,/ })).toBeVisible();
  });

  it("keeps the keyboard on the zone that takes over from a removed one", async () => {
    const user = userEvent.setup();
    render(<ZoneEditor snapshot={base} target={{ level: { workspace: null, display: home.id } }} onApply={vi.fn()} onClose={vi.fn()} />);
    const area = within(screen.getByRole("dialog"));
    await user.click(area.getByRole("radio", { name: "Halves" }));
    area.getByRole("button", { name: /^Zone 2,/ }).focus();
    await user.keyboard("{Backspace}");
    expect(area.queryByRole("button", { name: /^Zone 2,/ })).toBeNull();
    expect(area.getByRole("button", { name: /^Zone 1,/ })).toHaveFocus();
    await user.keyboard("{Control>}z{/Control}");
    expect(area.getByRole("button", { name: /^Zone 2,/ })).toBeVisible();
  });

  it("splits and undoes with the keys of another script", async () => {
    const user = userEvent.setup();
    render(<ZoneEditor snapshot={base} target={{ level: { workspace: null, display: home.id } }} onApply={vi.fn()} onClose={vi.fn()} />);
    const area = within(screen.getByRole("dialog"));
    await user.click(area.getByRole("radio", { name: "Halves" }));
    const zone = area.getByRole("button", { name: /^Zone 1,/ });
    zone.focus();
    fireEvent.keyDown(zone, { key: "м", code: "KeyV" });
    expect(area.getByRole("button", { name: /^Zone 3,/ })).toBeVisible();
    fireEvent.keyDown(area.getByRole("button", { name: /^Zone 1,/ }), { key: "я", code: "KeyZ", ctrlKey: true });
    expect(area.queryByRole("button", { name: /^Zone 3,/ })).toBeNull();
  });

  it("leaves undo in the Layout name field to the field", async () => {
    const user = userEvent.setup();
    render(<ZoneEditor snapshot={base} target={{ level: { workspace: null, display: home.id } }} onApply={vi.fn()} onClose={vi.fn()} />);
    const area = within(screen.getByRole("dialog"));
    await user.click(area.getByRole("radio", { name: "Halves" }));
    await user.click(area.getByRole("button", { name: /^Zone 1,/ }));
    await user.click(area.getByRole("button", { name: "Top and bottom" }));
    await user.click(area.getByRole("button", { name: /^Zone 1,/ }));
    const name = area.getByRole("textbox", { name: "Layout name" });
    await user.type(name, " wide");
    expect(fireEvent.keyDown(name, { key: "z", ctrlKey: true })).toBe(true);
    expect(area.getByRole("button", { name: /^Zone 3,/ })).toBeVisible();
    expect(name).toHaveValue("Halves wide");
  });

  it.each(["Only Built-in", "Change all 3"])("asks before changing a shared layout and honours %s", async (choice) => {
    const user = userEvent.setup();
    const onApply = vi.fn().mockResolvedValue(undefined);
    const snapshot = { ...base, workspaces: [{ ...docs, zoneLayout: saved.id }], tiling: { zoneLayout: saved.id, zoneLayouts: [saved] } };
    expect(savedLayoutUsages(saved.id, snapshot, snapshot.status.displays)).toEqual(["Default", "Docs"]);
    const unsaved = changeDraft([], { workspace: null, display: home.id }, { zoneLayout: saved.id });
    expect(savedLayoutUsages(saved.id, snapshot, snapshot.status.displays, unsaved)).toEqual(["Default", "Built-in", "Docs"]);
    render(<ZoneEditor snapshot={snapshot} target={{ level: { workspace: null, display: home.id } }} onApply={onApply} onClose={vi.fn()} />);
    const dialog = within(screen.getByRole("dialog"));
    await user.click(dialog.getByRole("button", { name: "Use the default instead" }));
    await user.click(dialog.getByRole("button", { name: /^Zone 1,/ }));
    await user.click(dialog.getByRole("button", { name: "Top and bottom" }));
    await user.click(dialog.getByRole("switch", { name: "Use zones" }));
    await user.click(dialog.getByRole("button", { name: "Apply" }));
    expect(dialog.getByText("Desk is also used by Default and Docs.")).toBeVisible();
    expect(onApply).not.toHaveBeenCalled();
    await user.click(dialog.getByRole("button", { name: choice }));
    await waitFor(() => expect(onApply).toHaveBeenCalledOnce());
    const [, batch, undo] = onApply.mock.calls[0];
    expect(batch.layouts[0].value.zones).toHaveLength(3);
    expect(batch.levels[0].settings.layout).toBe("zones");
    if (choice.startsWith("Only")) {
      expect(batch.layouts[0].id).not.toBe(saved.id);
      expect(batch.layouts[0].value.name).toBe("Desk for Built-in");
      expect(undo.layouts[0].value).toBeNull();
    } else {
      expect(batch.layouts[0].id).toBe(saved.id);
      expect(undo.layouts[0].value).toBe(saved);
    }
  });

  it("keeps the draft open after an Apply error and blocks the Wayland overlay", async () => {
    const user = userEvent.setup();
    const close = vi.fn();
    render(<HostContext.Provider value={{ platform: "linux", wayland: true }}>
      <ZoneEditor snapshot={base} target={{ level: DEFAULT_LEVEL }} onApply={vi.fn().mockRejectedValue("Changed on disk")} onClose={close} />
    </HostContext.Provider>);
    expect(screen.getByRole("button", { name: "Edit on Built-in" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Edit on Built-in" })).toHaveAccessibleDescription("Editing on the display isn’t available on Wayland.");
    expect(screen.getByText("Editing on the display isn’t available on Wayland.")).toBeVisible();
    await user.click(screen.getByRole("switch", { name: "Use zones" }));
    await user.click(screen.getByRole("button", { name: "Apply" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Changed on disk");
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(close).toHaveBeenCalledOnce();
  });

  it("says where to finish while zones are edited on the display, and keeps Cancel and Undo from doing anything", async () => {
    const user = userEvent.setup();
    const close = vi.fn();
    mockCommands({ zone_overlay_open: () => null });
    render(<ZoneEditor snapshot={base} target={{ level: DEFAULT_LEVEL }} onApply={vi.fn()} onClose={close} />);
    await user.click(screen.getByRole("switch", { name: "Use zones" }));
    expect(screen.getByRole("button", { name: "Undo" })).toBeEnabled();
    await user.click(screen.getByRole("button", { name: "Edit on Built-in" }));
    expect(await screen.findByText("Editing on Built-in. Finish there with Done, or press Esc to cancel.")).toBeVisible();
    expect(screen.getByRole("button", { name: "Cancel" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Apply" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Undo" })).toBeDisabled();
    expect(close).not.toHaveBeenCalled();
  });

  it("names the editing keys the way Windows and Linux label them", () => {
    render(<HostContext.Provider value={{ platform: "windows", wayland: false }}>
      <ZoneEditor snapshot={base} target={{ level: DEFAULT_LEVEL }} onApply={vi.fn()} onClose={vi.fn()} />
    </HostContext.Provider>);
    const how = screen.getByText(/to slice the other way/);
    expect(how).toHaveTextContent("Hold Shift to slice the other way.");
    expect(screen.getByText(/split ·/)).toHaveTextContent("V H split · Backspace remove · Ctrl Z undo");
  });

  it("resolves competing edits to the same saved layout across Default and Built-in", async () => {
    const user = userEvent.setup();
    const onApply = vi.fn().mockResolvedValue(undefined);
    const snapshot = { ...base, tiling: { layout: "tiles" as const, zoneLayouts: [saved] } };
    const { unmount } = render(<ZoneEditor snapshot={snapshot} target={{ level: DEFAULT_LEVEL }} onApply={onApply} onClose={vi.fn()} />);
    const dialog = within(screen.getByRole("dialog"));
    await choose(user, dialog.getByRole("combobox", { name: "Your layouts" }), saved.name);
    await user.click(dialog.getByRole("button", { name: /^Zone 1,/ }));
    await user.click(dialog.getByRole("button", { name: "Top and bottom" }));
    await user.click(dialog.getByRole("button", { name: "Display, every display" }));
    await user.click(within(dialog.getByRole("listbox", { name: "Display" })).getByRole("option", { name: /Built-in/ }));
    await user.click(dialog.getByRole("button", { name: /^Zone 2,/ }));
    await user.click(dialog.getByRole("button", { name: "Side by side" }));
    await user.click(dialog.getByRole("button", { name: "Apply" }));
    expect(dialog.getByText("Desk is also used by Built-in.")).toBeVisible();
    await user.click(dialog.getByRole("button", { name: "Change all 2" }));
    expect(dialog.getByText("Desk already has changes for other levels.")).toBeVisible();
    expect(dialog.queryByRole("button", { name: /Change all/ })).toBeNull();
    await user.click(dialog.getByRole("button", { name: "Only Built-in" }));
    await waitFor(() => expect(onApply).toHaveBeenCalledOnce());
    const [, batch] = onApply.mock.calls[0];
    expect(batch.layouts).toHaveLength(2);
    expect(batch.layouts[0].id).toBe(saved.id);
    expect(batch.layouts[1].id).not.toBe(saved.id);
    expect(batch.levels).toEqual([
      { workspace: null, display: null, displayRuleName: undefined, settings: { layout: "tiles", zoneLayout: saved.id } },
      { workspace: null, display: home.id, displayRuleName: undefined, settings: { layout: undefined, zoneLayout: batch.layouts[1].id } },
    ]);
    unmount();

    const defaultGeometry = { ...saved, zones: HALVES.zones.slice(0, 1) };
    const builtInGeometry = { ...saved, zones: HALVES.zones };
    const direct = prepareCommit([
      { level: DEFAULT_LEVEL, zoneLayout: saved.id, geometry: defaultGeometry },
      { level: { workspace: null, display: home.id }, geometry: builtInGeometry },
    ], { [scopeKey({ workspace: null, display: home.id })]: "all" }, snapshot, snapshot.status.displays);
    expect(direct.update.layouts[0].id).not.toBe(saved.id);
    expect(direct.update.layouts[1].id).toBe(saved.id);
  });

  it("changes the rule a display saved under its other ID", () => {
    const level = { workspace: null, display: home.id };
    const tiling = { displays: [{ id: "earlier", inner: 20, zoneLayout: "halves" }] };
    const { update, undo } = prepareCommit([{ level, zoneLayout: "thirds" }], {}, { ...base, tiling }, [{ ...home, otherIds: ["earlier"] }]);
    expect([update, undo].map(({ levels }) => levels.map(({ display, settings }) => [display, settings.zoneLayout])))
      .toEqual([[["earlier", "thirds"]], [["earlier", "halves"]]]);
  });

  it("clears a Workspace-on-display layout override independently while the Workspace uses Zones", async () => {
    const user = userEvent.setup();
    const onApply = vi.fn().mockResolvedValue(undefined);
    const snapshot: WorkspaceSnapshot = {
      ...base,
      workspaces: [{ ...docs, layout: "zones", displayLayouts: { [home.id]: { layout: "zones", zoneLayout: "thirds" } } }],
    };
    render(<ZoneEditor snapshot={snapshot} target={{ level: { workspace: docs.name, display: home.id } }} onApply={onApply} onClose={vi.fn()} />);
    const dialog = within(screen.getByRole("dialog"));
    expect(dialog.getByRole("switch", { name: "Use zones" })).toBeChecked();
    await user.click(dialog.getByRole("switch", { name: "Use zones" }));
    expect(dialog.getByRole("switch", { name: "Use zones" })).not.toBeChecked();
    await user.click(dialog.getByRole("switch", { name: "Use zones" }));
    expect(dialog.getByRole("switch", { name: "Use zones" })).toBeChecked();
    await user.click(dialog.getByRole("button", { name: "Use inherited layout (Zones)" }));
    expect(dialog.queryByRole("button", { name: /Use inherited layout/ })).toBeNull();
    expect(dialog.getByRole("switch", { name: "Use zones" })).toBeChecked();
    await user.click(dialog.getByRole("button", { name: "Apply" }));
    await waitFor(() => expect(onApply).toHaveBeenCalledOnce());
    expect(onApply.mock.calls[0][1]).toEqual({
      layouts: [],
      levels: [{ workspace: docs.name, display: home.id, displayRuleName: undefined, settings: { layout: undefined, zoneLayout: "thirds" } }],
    });
  });
});

describe("edit on a display", () => {
  const state: ZoneOverlayState = {
    input: { display: home.id, title: "Zones for Built-in", layout: HALVES, saved: [], edited: false,
      gaps: { top: 10, right: 10, bottom: 10, left: 10, vertical: 8, horizontal: 8 } },
    workArea: home.workArea, availableArea: home.availableArea,
    windows: [
      { app: "Mail", frame: { x: 10, y: 42, width: 1000, height: 930 } },
      { app: "Zed", frame: { x: 1020, y: 42, width: 560, height: 930 } },
    ],
  };

  it("uses live reference proportions, moves the toolbar and sends the draft with Done", async () => {
    const user = userEvent.setup();
    const finish = vi.fn(() => null);
    mockCommands({ zone_overlay_state: () => state, zone_overlay_finish: finish });
    render(<ZoneOverlayWindow />);
    await user.click(await screen.findByRole("button", { name: "From my windows" }));
    expect(screen.getByRole("toolbar", { name: "Zone editing" }).parentElement).toHaveStyle({ top: "32px", bottom: "0px" });
    fireEvent.change(screen.getByRole("slider", { name: "Tint" }), { target: { value: 55 } });
    await user.click(screen.getByRole("button", { name: "Move toolbar to bottom" }));
    expect(screen.getByRole("button", { name: "Move toolbar to top" })).toBeVisible();
    await user.click(screen.getByRole("button", { name: /^Zone 1,/ }));
    expect(screen.getByRole("spinbutton", { name: "Width" })).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Done" }));
    await waitFor(() => expect(finish).toHaveBeenCalledWith({ result: { kind: "done", layoutId: "halves", zones: expect.any(Array) } }));
  });

  it("draws each layout with its own spacing", async () => {
    const user = userEvent.setup();
    const spaced = { ...HALVES, id: "spaced", name: "Spaced", spacing: { outer: { top: 200 } } };
    mockCommands({ zone_overlay_state: () => ({ ...state, input: { ...state.input, layout: spaced, saved: [spaced] }, windows: null }), zone_overlay_finish: vi.fn(() => null) });
    render(<ZoneOverlayWindow />);
    const height = (button: HTMLElement) => Number(/by (\d+) points/.exec(button.getAttribute("aria-label") ?? "")?.[1]);
    const before = height(await screen.findByRole("button", { name: /^Zone 1,/ }));
    await choose(user, screen.getByRole("combobox", { name: "Start from" }), "Halves");
    expect(height(screen.getByRole("button", { name: /^Zone 1,/ })) - before).toBe(190);
  });

  it("has no reference-window button on other platforms and Escape cancels", async () => {
    const user = userEvent.setup();
    const finish = vi.fn(() => null);
    mockCommands({ zone_overlay_state: () => ({ ...state, windows: null }), zone_overlay_finish: finish });
    render(<ZoneOverlayWindow />);
    await screen.findByRole("button", { name: "Done" });
    expect(screen.queryByRole("button", { name: "From my windows" })).toBeNull();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(finish).toHaveBeenCalledWith({ result: { kind: "cancelled" } }));
  });
});

describe("focus in the zone editor", () => {
  it("stays in the dialog after deleting a saved layout", async () => {
    const user = userEvent.setup();
    const spare = { id: "unused", name: "Spare", zones: HALVES.zones };
    render(<ZoneEditor snapshot={{ ...base, tiling: { layout: "tiles", zoneLayouts: [spare] } }} target={{ level: DEFAULT_LEVEL }} onApply={vi.fn()} onClose={vi.fn()} />);
    await user.click(screen.getByRole("button", { name: "Delete Spare" }));
    await waitFor(() => expect(screen.getByRole("dialog")).toContainElement(document.activeElement as HTMLElement));
  });
});

describe("recovering in the zone editor", () => {
  it("goes back to the edits when Escape answers the shared layout question", async () => {
    const user = userEvent.setup();
    const close = vi.fn();
    const snapshot = { ...base, workspaces: [{ ...docs, zoneLayout: saved.id }], tiling: { zoneLayout: saved.id, zoneLayouts: [saved] } };
    render(<ZoneEditor snapshot={snapshot} target={{ level: { workspace: null, display: home.id } }} onApply={vi.fn()} onClose={close} />);
    const dialog = within(screen.getByRole("dialog"));
    await user.click(dialog.getByRole("button", { name: "Use the default instead" }));
    await user.click(dialog.getByRole("button", { name: /^Zone 1,/ }));
    await user.click(dialog.getByRole("button", { name: "Top and bottom" }));
    await user.click(dialog.getByRole("button", { name: "Apply" }));
    expect(dialog.getByText(/is also used by/)).toBeVisible();
    await waitFor(() => expect(screen.getByRole("dialog")).toContainElement(document.activeElement as HTMLElement));
    await user.keyboard("{Escape}");
    expect(dialog.queryByText(/is also used by/)).toBeNull();
    expect(dialog.getByRole("button", { name: "Apply" })).toBeEnabled();
    expect(close).not.toHaveBeenCalled();
  });

  it("takes a drag key changed outside Nimble when it reloads", async () => {
    const user = userEvent.setup();
    const onApply = vi.fn().mockRejectedValueOnce("The configuration changed outside Nimble. Reload it before saving.").mockResolvedValue(undefined);
    const saveKeys = vi.fn().mockResolvedValue(true);
    const close = vi.fn();
    const editor = (snapshot: WorkspaceSnapshot) => <ZoneEditor snapshot={snapshot} target={{ level: DEFAULT_LEVEL }} onApply={onApply} onReload={vi.fn()} onClose={close} onSaveDragKeys={saveKeys} />;
    const { rerender } = render(editor(base));
    await user.click(screen.getByRole("switch", { name: "Use zones" }));
    await user.click(screen.getByRole("button", { name: "Apply" }));
    await user.click(await screen.findByRole("button", { name: "Reload" }));
    rerender(editor({ ...base, revision: "r2", tiling: { ...base.tiling, zoneDragModifier: "shift", desktopZoneDragModifier: "shift" } }));
    expect(screen.getByRole("combobox", { name: "Hold while dragging" })).toHaveTextContent("Shift");
    await user.click(screen.getByRole("button", { name: "Apply" }));
    await waitFor(() => expect(close).toHaveBeenCalledOnce());
    expect(saveKeys).not.toHaveBeenCalled();
  });

  it("reloads after an outside change and applies the same edits", async () => {
    const user = userEvent.setup();
    const onApply = vi.fn().mockRejectedValueOnce("The configuration changed outside Nimble. Reload it before saving.").mockResolvedValue(undefined);
    const close = vi.fn();
    const editor = (snapshot: WorkspaceSnapshot, reload = vi.fn()) => <ZoneEditor snapshot={snapshot} target={{ level: DEFAULT_LEVEL }} onApply={onApply} onReload={reload} onClose={close} />;
    const reload = vi.fn();
    const { rerender } = render(editor(base, reload));
    await user.click(screen.getByRole("switch", { name: "Use zones" }));
    await user.click(screen.getByRole("button", { name: "Apply" }));
    await user.click(await screen.findByRole("button", { name: "Reload" }));
    expect(reload).toHaveBeenCalledOnce();
    const changed = { ...base, revision: "r2" };
    rerender(editor(changed, reload));
    expect(screen.getByRole("status")).toHaveTextContent("Your zone changes are still here");
    await user.click(screen.getByRole("button", { name: "Apply" }));
    await waitFor(() => expect(close).toHaveBeenCalledOnce());
    expect(onApply.mock.calls.map(([from]) => (from as WorkspaceSnapshot).revision)).toEqual([base.revision, "r2"]);
    expect(onApply.mock.calls[1][1]).toEqual(onApply.mock.calls[0][1]);
  });
});
