import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent, { type UserEvent } from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import { HostContext } from "../app/platform";
import type { Platform } from "../runtime/types";
import { mockCommands } from "../test/mockCommands";
import type { ManagementStatus, WorkspaceSnapshot } from "./api";
import type { TilingSettings } from "./tiling";
import WorkspacesPage from "./WorkspacesPage";

const main = { id: "B", name: "Built-in", primary: true, builtIn: true, workArea: { x: 0, y: 0, width: 1000, height: 600 } };
const studio = { id: "S", name: "Studio", primary: false, workArea: { x: 1000, y: 0, width: 2000, height: 1200 } };
const tall = { ...main, name: "Tall", builtIn: false, workArea: { x: 0, y: 0, width: 600, height: 1000 } };

function backend(tiling: TilingSettings, displays: ManagementStatus["displays"] = [main, studio]) {
  let snapshot: WorkspaceSnapshot = {
    folder: "/n", revision: "r1", upgraded: false, upgradeError: null, problem: null, notice: null, benches: [], overlay: "", workspaces: [], tiling, leaderKeys: [],
    status: { ownership: "manager", enabled: true, permission: true, displays },
  };
  let revision = 1;
  const saves: TilingSettings[] = [];
  mockCommands({
    live_workspace_request: ({ request }) => request.kind === "status" ? snapshot.status : snapshot,
    runtime_request: ({ request }) => {
      if (request.kind !== "saveNamespace") throw new Error(`Unexpected ${request.kind}`);
      expect(request.basedOn).toBe(snapshot.revision);
      saves.push(request.value as TilingSettings);
      snapshot = { ...snapshot, tiling: request.value as TilingSettings, revision: `r${++revision}` };
      return { revision: snapshot.revision };
    },
  });
  const last = () => saves[saves.length - 1];
  return { saves, last };
}

async function open(user: UserEvent, platform: Platform = "macos") {
  render(<HostContext.Provider value={{ platform, wayland: false }}><WorkspacesPage /></HostContext.Provider>);
  await user.click(await screen.findByRole("button", { name: /^Layout and spacing/ }));
  await user.click(screen.getByRole("button", { name: "Edit scrolling…" }));
  return within(screen.getByRole("dialog", { name: "Edit scrolling" }));
}

const preview = (app: string) => screen.getByText(app).closest<HTMLElement>(".dd-win")!;

describe("Edit scrolling", () => {
  beforeEach(() => localStorage.clear());

  it("saves each choice as it is made and keeps it after the dialog closes", async () => {
    const user = userEvent.setup();
    const { last } = backend({});
    const dialog = await open(user);
    fireEvent.change(dialog.getByRole("slider", { name: "Show on each side" }), { target: { value: "20" } });
    await waitFor(() => expect(last().scrolling).toEqual({ peek: 20 }));
    await user.click(dialog.getByRole("radio", { name: "Fit the space" }));
    await waitFor(() => expect(last().scrolling).toEqual({ peek: 20, sides: "fit" }));
    expect(dialog.getByText("Resized so you see all of them.")).toBeVisible();
    expect(dialog.queryByRole("radiogroup", { name: "With a display on the right" })).toBeNull();
    await user.click(dialog.getByRole("radio", { name: "Run off the edge" }));
    await user.click(dialog.getByRole("radio", { name: "Tuck it behind" }));
    await user.click(dialog.getByRole("radio", { name: "Main and two" }));
    await user.click(dialog.getByRole("radio", { name: "Fill the display" }));
    await user.click(dialog.getByRole("radio", { name: "Wrap around" }));
    await user.click(dialog.getByRole("button", { name: "Done" }));
    await waitFor(() => expect(last().scrolling).toEqual({ peek: 20, sides: "edge", shared: "tuck", zones: "main-and-two", single: "fill", ends: "wrap" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(within(screen.getByRole("region", { name: "Scrolling" })).getByText("20% on each side")).toBeVisible();
    expect(screen.getByText("Run off the edge · Main and two")).toBeVisible();
    expect(screen.getByRole("button", { name: "Edit scrolling…" })).toHaveFocus();
  });

  it("sets the sides separately and joins them again", async () => {
    const user = userEvent.setup();
    const { last } = backend({ scrolling: { peek: 15 } });
    const dialog = await open(user);
    await user.click(dialog.getByRole("switch", { name: "Same on both sides" }));
    await waitFor(() => expect(last().scrolling).toEqual({ peek: { left: 15, right: 15 } }));
    expect(dialog.queryByText("The main window sits off centre.")).toBeNull();
    fireEvent.change(dialog.getByRole("slider", { name: "Show on the right" }), { target: { value: "25" } });
    expect(dialog.getByText("The main window sits off centre.")).toBeVisible();
    await waitFor(() => expect(last().scrolling).toEqual({ peek: { left: 15, right: 25 } }));
    await user.click(dialog.getByRole("switch", { name: "Same on both sides" }));
    await waitFor(() => expect(last().scrolling).toEqual({ peek: 15 }));
    expect(dialog.getByRole("slider", { name: "Show on each side" })).toHaveValue("15");
  });

  it("scrolls the same sample windows and stops at the ends", async () => {
    const user = userEvent.setup();
    const { saves } = backend({ inner: 0, outer: 0, scrolling: { peek: 10, duration: 300 }, animation: { easing: "linear" } });
    const dialog = await open(user);
    const browser = preview("Browser");
    expect(browser).toHaveStyle({ left: "10%", width: "80%" });
    expect(preview("Editor")).toHaveStyle({ left: "0%" });
    expect(preview("Terminal")).toHaveStyle({ left: "90%" });
    const desk = screen.getByRole("img", { name: "Scrolling on Built-in" });
    expect(desk.style.getPropertyValue("--sc-ms")).toBe("300ms");
    expect(desk.style.getPropertyValue("--sc-ease")).toBe("linear");
    const next = dialog.getByRole("button", { name: "Next window" });
    await user.click(next);
    expect(dialog.getByText("Terminal in the centre")).toBeInTheDocument();
    expect(preview("Browser")).toBe(browser);
    expect(browser).toHaveStyle({ left: "0%" });
    await user.click(next);
    await user.click(next);
    expect(dialog.getByText("Notes in the centre")).toBeInTheDocument();
    expect(next).toBeDisabled();
    const previous = dialog.getByRole("button", { name: "Previous" });
    expect(previous).toHaveFocus();
    for (let step = 0; step < 4; step += 1) await user.click(previous);
    expect(dialog.getByText("Editor in the centre")).toBeInTheDocument();
    expect(previous).toBeDisabled();
    expect(next).toHaveFocus();
    expect(saves).toHaveLength(0);
  });

  it("wraps past the ends, and previews a display beside it or a single window", async () => {
    const user = userEvent.setup();
    backend({ inner: 0, outer: 0, scrolling: { peek: 10, ends: "wrap" } });
    const dialog = await open(user);
    const previous = dialog.getByRole("button", { name: "Previous" });
    await user.click(previous);
    await user.click(previous);
    expect(dialog.getByText("Notes in the centre")).toBeInTheDocument();
    expect(preview("Editor")).toHaveStyle({ left: "90%", width: "80%" });
    await user.click(dialog.getByRole("radio", { name: "Another on the right" }));
    expect(dialog.getByText("Another display")).toBeInTheDocument();
    expect(preview("Editor")).toHaveStyle({ left: "90%", width: "10%" });
    await user.click(dialog.getByRole("radio", { name: "Only one window" }));
    expect(preview("Editor")).toHaveStyle({ left: "10%", width: "80%" });
    expect(dialog.queryByText("Browser")).toBeNull();
    expect(dialog.getByRole("button", { name: "Next window" })).toBeDisabled();
    await user.click(dialog.getByRole("radio", { name: "Fill the display" }));
    expect(preview("Editor")).toHaveStyle({ left: "0%", width: "100%" });
  });

  it.each<{ name: string; platform: Platform; animate: boolean }>([
    { name: "Animate scrolling is off", platform: "macos", animate: false },
    { name: "the system can't animate", platform: "windows", animate: true },
  ])("jumps in the preview when $name", async ({ platform, animate }) => {
    const user = userEvent.setup();
    backend({ scrolling: { animate } });
    await open(user, platform);
    expect(screen.getByRole("img", { name: "Scrolling on Built-in" }).style.getPropertyValue("--sc-ms")).toBe("0ms");
  });

  it("names the sides Above and Below on a portrait display", async () => {
    const user = userEvent.setup();
    const { last } = backend({ inner: 0, outer: 0, scrolling: { peek: { left: 10, right: 20 } } }, [tall]);
    const dialog = await open(user);
    expect(screen.getByText("10% above, 20% below")).toBeInTheDocument();
    expect(preview("Browser")).toHaveStyle({ top: "10%", height: "70%", width: "100%" });
    await user.click(dialog.getByRole("radio", { name: "Another below" }));
    expect(preview("Terminal")).toHaveStyle({ top: "80%", height: "20%" });
    expect(dialog.getByRole("radiogroup", { name: "With a display below" })).toBeInTheDocument();
    fireEvent.change(dialog.getByRole("slider", { name: "Show above" }), { target: { value: "30" } });
    await waitFor(() => expect(last().scrolling).toEqual({ peek: { left: 30, right: 20 } }));
    expect(dialog.getByRole("slider", { name: "Show below" })).toHaveValue("20");
  });

  it("gives one display its own amounts and previews that display", async () => {
    const user = userEvent.setup();
    const { last } = backend({ inner: 0, outer: 0, scrolling: { peek: 10, sides: "fit" } });
    const dialog = await open(user);
    await user.click(dialog.getByRole("combobox", { name: "Display" }));
    await user.click(screen.getByRole("option", { name: "Studio" }));
    expect(screen.getByRole("img", { name: "Scrolling on Studio" })).toBeInTheDocument();
    expect(dialog.getByText("Uses the default, 10% on each side.")).toBeVisible();
    expect(dialog.queryByRole("slider", { name: "Show on each side" })).toBeNull();
    await user.click(dialog.getByRole("switch", { name: "Own side windows on Studio" }));
    await waitFor(() => expect(last().displays).toEqual([{ name: "Studio", scrolling: { peek: 10 } }]));
    fireEvent.change(dialog.getByRole("slider", { name: "Show on each side" }), { target: { value: "25" } });
    await waitFor(() => expect(last().displays).toEqual([{ name: "Studio", scrolling: { peek: 25 } }]));
    expect(preview("Browser")).toHaveStyle({ left: "25%", width: "50%" });
    await user.click(dialog.getByRole("switch", { name: "Same on both sides" }));
    fireEvent.change(dialog.getByRole("slider", { name: "Show on the right" }), { target: { value: "5" } });
    await waitFor(() => expect(last().displays).toEqual([{ name: "Studio", scrolling: { peek: { left: 25, right: 5 } } }]));
    expect(last().scrolling).toEqual({ peek: 10, sides: "fit" });
  });

  it("returns a display with its own amounts to the default", async () => {
    const user = userEvent.setup();
    const { last } = backend({ scrolling: { peek: 10 }, displays: [{ name: "Studio", scrolling: { peek: { left: 25, right: 5 } } }] });
    const dialog = await open(user);
    expect(screen.getByRole("img", { name: "Scrolling on Built-in" })).toBeInTheDocument();
    expect(dialog.getByRole("slider", { name: "Show on each side" })).toHaveValue("10");
    expect(dialog.getByText(/shows 25% on the left, 5% on the right/)).toBeVisible();
    await user.click(dialog.getByRole("combobox", { name: "Display" }));
    await user.click(screen.getByRole("option", { name: "Studio" }));
    expect(dialog.getByRole("slider", { name: "Show on the right" })).toHaveValue("5");
    await user.click(dialog.getByRole("switch", { name: "Own side windows on Studio" }));
    await waitFor(() => expect(last().displays).toBeUndefined());
    expect(last().scrolling).toEqual({ peek: 10 });
    await user.click(dialog.getByRole("button", { name: "Done" }));
    expect(screen.getByText("Every display and Workspace uses these defaults.")).toBeVisible();
  });

  it("links to each display with its own amount", async () => {
    const user = userEvent.setup();
    backend({ displays: [{ name: "Studio", scrolling: { peek: { right: 25 } } }] });
    const dialog = await open(user);
    expect(dialog.getByText(/shows 12% on the left, 25% on the right/)).toBeVisible();
    await user.click(dialog.getByRole("button", { name: "Studio" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(await screen.findByRole("heading", { name: "Studio", level: 2 })).toBeVisible();
    expect(screen.getByRole("spinbutton", { name: "Shown right on Studio, percent" })).toHaveValue(25);
  });
});
