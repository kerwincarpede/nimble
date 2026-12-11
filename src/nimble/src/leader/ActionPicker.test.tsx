import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { WINDOW_COMMANDS } from "../live-workspaces/keyBindings";
import ActionPicker from "./ActionPicker";
import { KINDS } from "./keymap";
import { rowOptions, workspaceActions } from "./workspaceActions";
import { DESK_ACTIONS } from "./workspaceLayerModel";

it("offers every action exactly once", () => {
  const values = workspaceActions({ named: true, actions: true, run: true, platform: "macos" }).flatMap(({ rows }) => rows.flatMap(rowOptions)).map(({ value }) => value);
  expect([...values].sort()).toEqual([
    ...DESK_ACTIONS.map(({ verb }) => `desk:${verb}`), ...WINDOW_COMMANDS.map((command) => `window:${command}`), ...KINDS.map(({ kind }) => `kind:${kind}`), "run",
  ].sort());
  expect(workspaceActions({ named: true, actions: false, run: true, platform: "macos" }).map(({ name }) => name)).not.toContain("Benches");
});

it("describes Grow and Focus the Workspace bar in the system's own terms", () => {
  const hints = (platform: "macos" | "windows") => Object.fromEntries(workspaceActions({ named: true, actions: false, run: false, platform })
    .flatMap(({ rows }) => rows.flatMap(rowOptions)).map(({ value, hint }) => [value, hint]));
  expect(hints("windows")["window:resize grow"]).toBe("By 50 pixels");
  expect(hints("windows")["window:bar-focus"]).toBe("Arrows move, Enter switches, Esc leaves");
  expect(hints("macos")["window:bar-focus"]).toBe("Arrows move, Return switches, Esc leaves");
});

it("opens on the current action and moves between groups and actions with the arrow keys", async () => {
  const user = userEvent.setup();
  const onChange = vi.fn();
  render(<ActionPicker value="window:focus left" label="Focus left" groups={workspaceActions({ named: false, actions: true, run: false, platform: "macos" })} onChange={onChange} />);
  const trigger = screen.getByRole("button", { name: "Focus left" });
  await user.click(trigger);
  expect(screen.getByRole("tab", { name: "Focus and move" })).toHaveAttribute("aria-selected", "true");
  expect(document.activeElement).toHaveAccessibleName("Focus left");
  await user.keyboard("{ArrowRight}");
  await user.keyboard("{ArrowDown}");
  expect(document.activeElement).toHaveAccessibleName("Move down");
  await user.keyboard("{ArrowLeft}");
  await user.keyboard("{ArrowLeft}");
  expect(screen.getByRole("tab", { name: "Focus and move" })).toHaveFocus();
  await user.keyboard("{ArrowUp}");
  expect(screen.getByRole("button", { name: "Send window" })).toBeDisabled();
  await user.keyboard("{ArrowRight}");
  expect(document.activeElement).toHaveAccessibleName("Previous Workspace");
  await user.keyboard("{ArrowUp}");
  expect(document.activeElement).toHaveAccessibleName("Previous Workspace");
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  expect(trigger).toHaveFocus();
  await user.click(trigger);
  await user.click(document.body);
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  await user.click(trigger);
  await user.click(screen.getByRole("button", { name: "Join up" }));
  expect(onChange).toHaveBeenCalledExactlyOnceWith("window:join up");
});
