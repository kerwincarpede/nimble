import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { ManagementStatus, NamedWorkspace } from "./api";
import ManagementStrip from "./ManagementStrip";
import { WorkspaceHead } from "./WorkspaceDetail";

const row: NamedWorkspace = {
  name: "Code", color: null, displays: [],
  enter: [], leave: [], keys: [], benches: [], commands: [],
};
const status: ManagementStatus = { ownership: "manager", permission: true, displays: [] };
const focused = [{ name: "Code", displayId: "main", active: true, focused: true, members: 1, parked: 0, fallback: false }];
const saving = "Wait for the current change to finish.";
const invalid = "Fix tiling.toml before switching.";

function head(overrides: Partial<ManagementStatus> = {}, editBlockedReason?: string) {
  return <WorkspaceHead row={row} plate="1" index={0} total={2} status={{ ...status, ...overrides }}
    saveStatus={null} blocked={editBlockedReason} edit={vi.fn()} rename={vi.fn()} remove={vi.fn()} switchTo={vi.fn()} />;
}

describe("Disabled action reasons", () => {
  it.each<{
    name: string; overrides: Partial<ManagementStatus>; blocked?: string; reason: string;
  }>([
    { name: "focused before paused, recovery and invalid settings", overrides: { workspaces: focused, paused: true, workspaceMode: "recoveryPending" }, blocked: invalid, reason: "Code is already focused." },
    { name: "paused before recovery and saving", overrides: { paused: true, workspaceMode: "recoveryPending" }, blocked: saving, reason: "Resume window management to switch." },
    { name: "recovery before invalid settings", overrides: { workspaceMode: "recoveryPending" }, blocked: invalid, reason: "Bring your windows back before switching." },
    { name: "invalid settings", overrides: {}, blocked: invalid, reason: invalid },
    { name: "saving", overrides: {}, blocked: saving, reason: saving },
  ])("explains Switch to: $name", ({ overrides, blocked, reason }) => {
    render(head(overrides, blocked));
    expect(screen.getByRole("button", { name: "Switch to" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Switch to" })).toHaveAccessibleDescription(reason);
    expect(screen.getByText(reason)).toBeVisible();
  });

  it("leaves enabled Switch to without a disabled reason", () => {
    render(head());
    const button = screen.getByRole("button", { name: "Switch to" });
    expect(button).toBeEnabled();
    expect(button).not.toHaveAttribute("aria-describedby");
    expect(button).toHaveAccessibleDescription("");
  });

  it("describes busy Turn on and removes the description when ready", () => {
    const props = { status: { ...status, ownership: "disabled" as const }, empty: false,
      manage: vi.fn(), openCode: vi.fn(), openKeys: vi.fn(), showGuide: vi.fn() };
    const view = render(<ManagementStrip {...props} busy />);
    expect(screen.getByRole("button", { name: "Turn on" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Turn on" })).toHaveAccessibleDescription(saving);
    expect(screen.getByText(saving)).toBeVisible();
    view.rerender(<ManagementStrip {...props} busy={false} />);
    expect(screen.getByRole("button", { name: "Turn on" })).toBeEnabled();
    expect(screen.getByRole("button", { name: "Turn on" })).not.toHaveAttribute("aria-describedby");
    expect(screen.queryByText(saving)).not.toBeInTheDocument();
  });

  it("says in the head what the Workspace is doing and where", () => {
    render(head({ workspaces: focused, displays: [{ id: "main", name: "Built-in", primary: true, workArea: { x: 0, y: 0, width: 100, height: 80 } }] }));
    expect(screen.getByText("Focused · Built-in · 1 window · Workspace 1 of 2")).toBeVisible();
    expect(screen.getByText("Only Code")).toBeVisible();
  });
});
