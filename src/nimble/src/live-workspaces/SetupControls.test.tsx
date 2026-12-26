import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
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

function Saved({ save }: { save: (value: number | null) => boolean }) {
  const [value, setValue] = useState<number | undefined>(undefined);
  return <>
    <NumberField label="Top" optional value={value} onCommit={(next) => { if (save(next)) setValue(next ?? undefined); }} />
    <button type="button" onClick={() => setValue(undefined)}>Own gaps off</button>
  </>;
}

it("saves a number again after it was cleared elsewhere", async () => {
  const user = userEvent.setup();
  const save = vi.fn(() => true);
  render(<Saved save={save} />);
  const top = screen.getByRole("spinbutton", { name: "Top" });
  await user.type(top, "50{Enter}");
  await user.click(screen.getByRole("button", { name: "Own gaps off" }));
  expect(top).toHaveValue(null);
  await user.type(top, "50{Enter}");
  await user.tab();
  expect(save.mock.calls).toEqual([[50], [50]]);
});

it("tries a number again on Enter after its save failed", async () => {
  const user = userEvent.setup();
  const save = vi.fn().mockReturnValueOnce(false).mockReturnValue(true);
  render(<Saved save={save} />);
  await user.type(screen.getByRole("spinbutton", { name: "Top" }), "50{Enter}");
  await user.keyboard("{Enter}");
  await user.tab();
  expect(save.mock.calls).toEqual([[50], [50]]);
});
