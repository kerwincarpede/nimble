import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { replaceText } from "../test/replaceText";
import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
import { choose } from "../test/choose";
import { DisplayPreferences, PlacementDestination, WorkspacePicker } from "./Destinations";
import type { Placement, SavedLayout } from "./api";

const placement: Placement = { id: "p", itemId: "app", title: "Code", displayId: "gone", desk: "old", rect: { x: 0, y: 0, width: 50, height: 100 } };
const layout: SavedLayout = { platform: "macos", displays: ["live", "gone"], displayNames: { gone: "Office" }, placements: [placement] };

describe("workspace destinations", () => {
  it("edits and clears a workspace or landing target, retaining unknown names", async () => {
    const user = userEvent.setup();
    function Harness() {
      const [value, change] = useState<string | null>("old");
      return <WorkspacePicker label="Landing Workspace" empty="Stay where you are" names={["Code", "Mail"]} value={value} onChange={change} />;
    }
    render(<Harness />);
    const picker = screen.getByLabelText("Landing Workspace");
    expect(picker).toHaveTextContent("old");
    expect(screen.getByText("Workspace “old” is no longer configured.")).toBeInTheDocument();
    await choose(user, picker, "Code");
    expect(picker).toHaveTextContent("Code");
    expect(screen.queryByText(/no longer configured/)).not.toBeInTheDocument();
    await choose(user, picker, "Stay where you are");
    expect(picker).toHaveTextContent("Stay where you are");
  });

  it("keeps the legacy ID until preferences are edited and only patches the chosen destination", async () => {
    const user = userEvent.setup();
    const change = vi.fn();
    render(<PlacementDestination placement={placement} layout={layout} displays={{ platform: "macos", wayland: false, unavailable: null, displays: [{ id: "live", name: "Laptop", primary: true, workArea: { x: 0, y: 0, width: 1000, height: 800 } }] }} names={["Code"]} onChange={change} onRemove={() => {}} />);
    expect(within(screen.getByRole("group", { name: "Preferred displays" })).getByText("Office")).toBeInTheDocument();
    await choose(user, screen.getByLabelText("Workspace"), "Code");
    expect(change).toHaveBeenLastCalledWith({ desk: "Code" });
    await choose(user, screen.getByLabelText("Workspace"), "No Workspace");
    expect(change).toHaveBeenLastCalledWith({ desk: null });
    await choose(user, screen.getByLabelText("Add preferred display"), "Laptop");
    expect(change).toHaveBeenLastCalledWith({ preferredDisplays: [{ id: "gone" }, { name: "Laptop", id: "live" }] });
  });

  it("adds an offline name, moves it ahead of the legacy ID and removes each preference", async () => {
    const user = userEvent.setup();
    const change = vi.fn();
    function Harness() {
      const [saved, setSaved] = useState<Placement | undefined>(placement);
      return <DisplayPreferences layout={layout} displays={null} placement={saved} onChange={(preferredDisplays) => {
        change(preferredDisplays);
        setSaved(preferredDisplays.length ? { ...placement, preferredDisplays } : undefined);
      }} />;
    }
    render(<Harness />);
    const preferences = screen.getByRole("group", { name: "Preferred displays" });
    await choose(user, within(preferences).getByLabelText("Add preferred display"), "Enter a display name…");
    const name = within(preferences).getByRole("textbox", { name: "Display name" });
    expect(name).toHaveFocus();
    await replaceText(user, name, "  HISENSE  ");
    await user.keyboard("{Enter}");
    expect(change).toHaveBeenLastCalledWith([{ id: "gone" }, { name: "HISENSE" }]);
    await user.click(within(preferences).getByRole("button", { name: "Move HISENSE up" }));
    expect(change).toHaveBeenLastCalledWith([{ name: "HISENSE" }, { id: "gone" }]);
    await user.click(within(preferences).getByRole("button", { name: "Remove Office" }));
    await user.click(within(preferences).getByRole("button", { name: "Remove HISENSE" }));
    expect(change).toHaveBeenLastCalledWith([]);
    expect(within(preferences).getByText("Wherever the app opens it")).toBeInTheDocument();
  });

  it("says why a display name already in the list can't be added", async () => {
    const user = userEvent.setup();
    const listed: Placement = { ...placement, preferredDisplays: [{ name: "HISENSE" }] };
    render(<DisplayPreferences layout={layout} displays={null} placement={listed} onChange={() => {}} />);
    await choose(user, screen.getByLabelText("Add preferred display"), "Enter a display name…");
    const name = screen.getByRole("textbox", { name: "Display name" });
    await replaceText(user, name, "hisense");
    expect(screen.getByRole("button", { name: "Add" })).toBeDisabled();
    expect(name).toHaveAccessibleDescription("HISENSE is already a preferred display.");
    expect(name).toHaveAttribute("aria-invalid", "true");
  });

  it("returns focus to Add preferred display after adding or cancelling a display name", async () => {
    const user = userEvent.setup();
    function Harness() {
      const [saved, setSaved] = useState<Placement | undefined>(placement);
      return <DisplayPreferences layout={layout} displays={null} placement={saved} onChange={(preferredDisplays) => setSaved({ ...placement, preferredDisplays })} />;
    }
    render(<Harness />);
    const preferences = screen.getByRole("group", { name: "Preferred displays" });
    await choose(user, within(preferences).getByLabelText("Add preferred display"), "Enter a display name…");
    await user.keyboard("{Escape}");
    expect(within(preferences).getByLabelText("Add preferred display")).toHaveFocus();
    await choose(user, within(preferences).getByLabelText("Add preferred display"), "Enter a display name…");
    await user.keyboard("HISENSE{Enter}");
    expect(within(preferences).getByText("HISENSE")).toBeInTheDocument();
    expect(within(preferences).getByLabelText("Add preferred display")).toHaveFocus();
  });

  it("keeps focus in the preferred displays list after moving or removing one", async () => {
    const user = userEvent.setup();
    function Harness() {
      const [saved, setSaved] = useState<Placement | undefined>({ ...placement, preferredDisplays: [{ name: "Left" }, { name: "Middle" }, { name: "Right" }] });
      return <DisplayPreferences layout={layout} displays={null} placement={saved} onChange={(preferredDisplays) => setSaved({ ...placement, preferredDisplays })} />;
    }
    render(<Harness />);
    const preferences = screen.getByRole("group", { name: "Preferred displays" });
    await user.click(within(preferences).getByRole("button", { name: "Move Middle up" }));
    await waitFor(() => expect(within(preferences).getByRole("button", { name: "Move Middle down" })).toHaveFocus());
    await user.click(within(preferences).getByRole("button", { name: "Remove Left" }));
    await waitFor(() => expect(within(preferences).getByRole("button", { name: "Remove Right" })).toHaveFocus());
    await user.click(within(preferences).getByRole("button", { name: "Remove Right" }));
    await waitFor(() => expect(within(preferences).getByRole("button", { name: "Remove Middle" })).toHaveFocus());
  });

  it("keeps targets when names or displays are unavailable and does not diagnose another platform", () => {
    const { rerender } = render(<PlacementDestination placement={placement} layout={layout} displays={null} names={null} onChange={() => {}} onRemove={() => {}} />);
    expect(screen.getByText(/Workspace names are unavailable/)).toBeInTheDocument();
    expect(screen.queryByText(/disconnected/)).not.toBeInTheDocument();
    expect(screen.getByLabelText("Workspace")).toHaveTextContent("old");
    rerender(<PlacementDestination placement={{ ...placement, desk: null }} layout={layout} displays={{ platform: "windows", displays: [], wayland: false, unavailable: null }} names={[]} onChange={() => {}} onRemove={() => {}} />);
    expect(screen.queryByText(/disconnected/)).not.toBeInTheDocument();
    expect(screen.getByLabelText("Workspace")).toHaveTextContent("No Workspace");
  });
});
