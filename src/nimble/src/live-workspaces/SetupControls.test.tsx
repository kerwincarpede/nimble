import { act, render, screen } from "@testing-library/react";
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

it("keeps what is typed while the last save finishes, then saves that", async () => {
  const user = userEvent.setup();
  const onCommit = vi.fn();
  const gap = (value: number) => <NumberField label="Outer gap" value={value} onCommit={onCommit} />;
  const { rerender } = render(gap(8));
  const input = screen.getByRole("spinbutton", { name: "Outer gap" });
  await user.clear(input);
  await user.type(input, "1{Enter}2");
  act(() => rerender(gap(1)));
  expect(input).toHaveValue(12);
  await user.tab();
  expect(onCommit.mock.calls).toEqual([[1], [12]]);
  act(() => rerender(gap(12)));
  act(() => rerender(gap(30)));
  expect(input).toHaveValue(30);
});

it("shows the saved number once a rejected one is left behind", async () => {
  const user = userEvent.setup();
  const gap = (value: number) => <NumberField label="Outer gap" value={value} onCommit={vi.fn()} />;
  const { rerender } = render(gap(8));
  const input = screen.getByRole("spinbutton", { name: "Outer gap" });
  await user.clear(input);
  await user.type(input, "9999");
  await user.tab();
  expect(input).toHaveAttribute("aria-invalid", "true");
  act(() => rerender(gap(20)));
  expect(input).toHaveValue(20);
  expect(input).not.toHaveAttribute("aria-invalid");
});
