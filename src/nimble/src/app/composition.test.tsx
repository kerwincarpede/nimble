import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import ManualId from "../live-workspaces/ManualId";
import { leaveComposingKeysToInputMethod } from "./composition";

let stop = () => {};
beforeEach(() => { stop = leaveComposingKeysToInputMethod(window); });
afterEach(() => stop());

it.each([
  ["while composing", { isComposing: true }],
  ["as macOS sends it after composing", { keyCode: 229 }],
])("leaves Enter to the input method %s", async (_when, composing) => {
  const user = userEvent.setup();
  const onAdd = vi.fn();
  render(<ManualId platform="macos" label="ID or name" action="Choose" onAdd={onAdd} />);
  const field = screen.getByRole("textbox", { name: "ID or name" });
  await user.type(field, "計算機");
  fireEvent.keyDown(field, { key: "Enter", ...composing });
  expect(onAdd).not.toHaveBeenCalled();
  await user.keyboard("{Enter}");
  expect(onAdd).toHaveBeenCalledOnce();
});

it("lets keys through everywhere else", () => {
  const onKeyDown = vi.fn();
  render(<button type="button" onKeyDown={onKeyDown}>Record</button>);
  fireEvent.keyDown(screen.getByRole("button", { name: "Record" }), { key: "Enter", keyCode: 229 });
  expect(onKeyDown).toHaveBeenCalledOnce();
});
