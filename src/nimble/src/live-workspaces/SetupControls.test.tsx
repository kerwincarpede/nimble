import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import Dialog from "../app/Dialog";
import { NumberField } from "./SetupControls";

function field(onClose = vi.fn()) {
  render(
    <Dialog title="Gaps" onClose={onClose}>
      <NumberField label="Outer gap" value={8} onCommit={vi.fn()} />
    </Dialog>,
  );
  return onClose;
}

it("undoes an edit with Esc without closing the dialog around it", async () => {
  const user = userEvent.setup();
  const onClose = field();
  const input = screen.getByRole("spinbutton", { name: "Outer gap" });
  await user.clear(input);
  await user.type(input, "20");
  await user.keyboard("{Escape}");
  expect(input).toHaveValue(8);
  expect(onClose).not.toHaveBeenCalled();
});

it("lets Esc close the dialog when there is nothing to undo", async () => {
  const user = userEvent.setup();
  const onClose = field();
  await user.click(screen.getByRole("spinbutton", { name: "Outer gap" }));
  await user.keyboard("{Escape}");
  expect(onClose).toHaveBeenCalledOnce();
});
