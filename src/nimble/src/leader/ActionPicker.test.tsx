import { fireEvent, render, screen } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { WINDOW_COMMANDS } from "../live-workspaces/keyBindings";
import ActionPicker from "./ActionPicker";
import { KINDS } from "./keymap";
import { rowOptions, workspaceActions } from "./workspaceActions";
import { DESK_ACTIONS } from "./workspaceLayerModel";

const press = (key: string) => fireEvent.keyDown(document.activeElement ?? document.body, { key });

it("offers every action exactly once", () => {
  const values = workspaceActions({ named: true, actions: true, run: true }).flatMap(({ rows }) => rows.flatMap(rowOptions)).map(({ value }) => value);
  expect([...values].sort()).toEqual([
    ...DESK_ACTIONS.map(({ verb }) => `desk:${verb}`), ...WINDOW_COMMANDS.map((command) => `window:${command}`), ...KINDS.map(({ kind }) => `kind:${kind}`), "run",
  ].sort());
  expect(workspaceActions({ named: true, actions: false, run: true }).map(({ name }) => name)).not.toContain("Benches");
});

it("opens on the current action and moves between groups and actions with the arrow keys", () => {
  const onChange = vi.fn();
  render(<ActionPicker value="window:focus left" label="Focus left" groups={workspaceActions({ named: false, actions: true, run: false })} onChange={onChange} />);
  const trigger = screen.getByRole("button", { name: "Focus left" });
  fireEvent.click(trigger);
  expect(screen.getByRole("tab", { name: "Focus and move" })).toHaveAttribute("aria-selected", "true");
  expect(document.activeElement).toHaveAccessibleName("Focus left");
  press("ArrowRight");
  press("ArrowDown");
  expect(document.activeElement).toHaveAccessibleName("Move down");
  press("ArrowLeft");
  press("ArrowLeft");
  expect(screen.getByRole("tab", { name: "Focus and move" })).toHaveFocus();
  press("ArrowUp");
  expect(screen.getByRole("button", { name: "Send window" })).toBeDisabled();
  press("ArrowRight");
  expect(document.activeElement).toHaveAccessibleName("Previous Workspace");
  press("ArrowUp");
  expect(document.activeElement).toHaveAccessibleName("Previous Workspace");
  press("Escape");
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  expect(trigger).toHaveFocus();
  fireEvent.click(trigger);
  fireEvent.pointerDown(document.body);
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  fireEvent.click(trigger);
  fireEvent.click(screen.getByRole("button", { name: "Join up" }));
  expect(onChange).toHaveBeenCalledExactlyOnceWith("window:join up");
});
