import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { leaveClickedButtonsUnfocused } from "../test/webkitFocus";
import { describe, expect, it, onTestFinished, vi } from "vitest";
import Dialog from "./Dialog";

function Opener({ onClose = () => {} }: { onClose?: () => void }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button type="button" onClick={() => setOpen(true)}>Open</button>
      {open && (
        <Dialog
          title="Rename"
          eyebrow="Workspace"
          below={<p>Step one</p>}
          footer={<button type="button">Save</button>}
          className="set"
          top
          onClose={() => {
            onClose();
            setOpen(false);
          }}
        >
          <input aria-label="Name" />
        </Dialog>
      )}
    </>
  );
}

describe("Dialog", () => {
  it("shows its title, eyebrow, rows and footer, and focuses the first control", async () => {
    const user = userEvent.setup();
    render(<Opener />);
    await user.click(screen.getByRole("button", { name: "Open" }));
    const dialog = screen.getByRole("dialog", { name: "Rename" });
    expect(dialog).toHaveClass("dlg", "set");
    expect(dialog.parentElement).toHaveClass("dlg-layer", "top");
    expect(screen.getByText("Workspace")).toBeInTheDocument();
    expect(screen.getByText("Step one")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Close" })).toHaveFocus();
  });

  it("focuses an autofocus control first", () => {
    render(
      <Dialog title="Pick" onClose={() => {}}>
        <button type="button">First</button>
        <input aria-label="Search" data-autofocus />
      </Dialog>,
    );
    expect(screen.getByRole("textbox", { name: "Search" })).toHaveFocus();
    expect(screen.queryByRole("contentinfo")).not.toBeInTheDocument();
  });

  it("closes with Escape and gives focus back", async () => {
    const user = userEvent.setup();
    const onClose = vi.fn();
    render(<Opener onClose={onClose} />);
    const open = screen.getByRole("button", { name: "Open" });
    open.focus();
    await user.click(open);
    await user.tab();
    expect(screen.getByRole("textbox", { name: "Name" })).toHaveFocus();
    await user.keyboard("{Escape}");
    expect(onClose).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(open).toHaveFocus();
  });

  it("gives focus back to a clicked button on macOS, not the card around it, without scrolling", async () => {
    onTestFinished(leaveClickedButtonsUnfocused());
    const user = userEvent.setup();
    render(<section tabIndex={-1}><Opener /></section>);
    const open = screen.getByRole("button", { name: "Open" });
    await user.click(open);
    const focus = vi.spyOn(open, "focus");
    await user.keyboard("{Escape}");
    expect(open).toHaveFocus();
    expect(focus).toHaveBeenCalledExactlyOnceWith({ preventScroll: true });
    await user.click(open);
    focus.mockClear();
    await user.click(screen.getByRole("button", { name: "Close" }));
    expect(open).toHaveFocus();
    expect(focus).toHaveBeenCalledExactlyOnceWith({ preventScroll: true, focusVisible: false });
  });

  it("wraps Tab at the end when the last control is a radio Tab doesn't stop on", async () => {
    const user = userEvent.setup();
    render(
      <>
        <button type="button">Behind</button>
        <Dialog title="Channel" onClose={() => {}}>
          <div role="radiogroup" aria-label="Channel">
            <button type="button" role="radio" aria-checked>Stable</button>
            <button type="button" role="radio" aria-checked={false} tabIndex={-1}>Edge</button>
          </div>
        </Dialog>
      </>,
    );
    await user.tab();
    expect(screen.getByRole("radio", { name: "Stable" })).toHaveFocus();
    await user.tab();
    expect(screen.getByRole("button", { name: "Close" })).toHaveFocus();
    await user.tab({ shift: true });
    expect(screen.getByRole("radio", { name: "Stable" })).toHaveFocus();
  });

  it("gives focus to the dialog underneath when the control that opened it is off for now", async () => {
    const user = userEvent.setup();
    function Stack() {
      const [checking, setChecking] = useState(false);
      return (
        <>
          <Dialog title="Settings" onClose={() => {}}>
            <button type="button" disabled={checking} onClick={() => setChecking(true)}>Check now</button>
          </Dialog>
          {checking && <Checking />}
        </>
      );
    }
    function Checking() {
      const [open, setOpen] = useState(true);
      return open ? <Dialog title="Updates" top onClose={() => setOpen(false)}>Checking…</Dialog> : null;
    }
    render(<Stack />);
    await user.click(screen.getByRole("button", { name: "Check now" }));
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog", { name: "Updates" })).not.toBeInTheDocument();
    expect(screen.getByRole("dialog", { name: "Settings" })).toContainElement(document.activeElement as HTMLElement);
  });

  it("gives focus to the dialog underneath when the control that opened it is gone", async () => {
    const user = userEvent.setup();
    function Stack() {
      const [inner, setInner] = useState(false);
      const [found, setFound] = useState(false);
      return (
        <>
          <main><h1 tabIndex={-1}>Page</h1></main>
          <Dialog title="Settings" onClose={() => {}}>
            {found ? <button key="install" type="button">Install…</button> : <button key="check" type="button" onClick={() => { setInner(true); setFound(true); }}>Check now</button>}
          </Dialog>
          {inner && (
            <Dialog title="Updates" top onClose={() => setInner(false)}>
              <button type="button">Later</button>
            </Dialog>
          )}
        </>
      );
    }
    render(<Stack />);
    await user.click(screen.getByRole("button", { name: "Check now" }));
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog", { name: "Updates" })).not.toBeInTheDocument();
    expect(screen.getByRole("dialog", { name: "Settings" })).toContainElement(document.activeElement as HTMLElement);
  });

  it("closes with the close button and with a click outside", async () => {
    const user = userEvent.setup();
    const onClose = vi.fn();
    render(<Opener onClose={onClose} />);
    await user.click(screen.getByRole("button", { name: "Open" }));
    await user.click(screen.getByRole("button", { name: "Close" }));
    expect(onClose).toHaveBeenCalledTimes(1);
    await user.click(screen.getByRole("button", { name: "Open" }));
    await user.click(screen.getByTestId("scrim"));
    expect(onClose).toHaveBeenCalledTimes(2);
  });

  it("keeps Tab and Shift+Tab inside the dialog", async () => {
    const user = userEvent.setup();
    render(<Opener />);
    await user.click(screen.getByRole("button", { name: "Open" }));
    const close = screen.getByRole("button", { name: "Close" });
    const name = screen.getByRole("textbox", { name: "Name" });
    const save = screen.getByRole("button", { name: "Save" });

    save.focus();
    await user.tab();
    expect(close).toHaveFocus();

    await user.tab({ shift: true });
    expect(save).toHaveFocus();

    await user.tab({ shift: true });
    expect(name).toHaveFocus();
    await user.tab();
    expect(save).toHaveFocus();
    await user.tab({ shift: true });
    expect(name).toHaveFocus();

    await user.keyboard("a");
    expect(name).toHaveFocus();
  });

  it("keeps Shift+Tab inside the dialog when the panel itself has focus", async () => {
    const user = userEvent.setup();
    render(<Opener />);
    await user.click(screen.getByRole("button", { name: "Open" }));
    screen.getByRole("dialog").focus();

    await user.tab({ shift: true });
    expect(screen.getByRole("button", { name: "Save" })).toHaveFocus();

    screen.getByRole("dialog").focus();
    await user.tab();
    expect(screen.getByRole("button", { name: "Close" })).toHaveFocus();
  });

  it("moves on from a disclosure's summary in order, and wraps past controls a closed one hides", async () => {
    const user = userEvent.setup();
    const { rerender } = render(
      <Dialog title="Account" onClose={() => {}} footer={<button type="button">Done</button>}>
        <details open>
          <summary>Connection details</summary>
          <button type="button">Reconnect</button>
        </details>
      </Dialog>,
    );
    screen.getByText("Connection details").focus();
    await user.tab();
    expect(screen.getByRole("button", { name: "Reconnect" })).toHaveFocus();

    rerender(
      <Dialog title="Account" onClose={() => {}}>
        <details>
          <summary>More</summary>
          <button type="button">Inside</button>
        </details>
      </Dialog>,
    );
    screen.getByText("More").focus();
    await user.tab();
    expect(screen.getByRole("button", { name: "Close" })).toHaveFocus();
    await user.tab({ shift: true });
    expect(screen.getByText("More")).toHaveFocus();
  });

  it("ignores Tab when nothing inside can take focus, and skips hidden controls", async () => {
    const user = userEvent.setup();
    const { rerender } = render(
      <Dialog title="Empty" onClose={() => {}}>
        <p>Nothing here</p>
      </Dialog>,
    );
    const close = screen.getByRole("button", { name: "Close" });
    close.setAttribute("disabled", "");
    expect(fireEvent.keyDown(screen.getByRole("dialog"), { key: "Tab" })).toBe(true);
    close.removeAttribute("disabled");

    rerender(
      <Dialog title="Empty" onClose={() => {}}>
        <button type="button">Visible</button>
        <div hidden>
          <button type="button">Hidden</button>
        </div>
      </Dialog>,
    );
    const visible = screen.getByRole("button", { name: "Visible" });
    visible.focus();
    await user.tab();
    expect(screen.getByRole("button", { name: "Close" })).toHaveFocus();
  });

  it("stops Tab on text that scrolls, then goes on to the buttons", async () => {
    vi.spyOn(HTMLElement.prototype, "scrollHeight", "get").mockImplementation(function (this: HTMLElement) { return this.className === "dlg-body" ? 900 : 0; });
    vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockImplementation(function (this: HTMLElement) { return this.className === "dlg-body" ? 300 : 0; });
    const user = userEvent.setup();
    render(
      <Dialog title="Suggested keys" onClose={() => {}} footer={<button type="button">Add</button>}>
        <div className="dlg-body"><p>A long list</p></div>
      </Dialog>,
    );
    expect(screen.getByRole("button", { name: "Close" })).toHaveFocus();
    await user.tab();
    expect(screen.getByRole("group", { name: "Suggested keys" })).toHaveFocus();
    await user.tab();
    expect(screen.getByRole("button", { name: "Add" })).toHaveFocus();
    await user.tab({ shift: true });
    expect(screen.getByRole("group", { name: "Suggested keys" })).toHaveFocus();
  });

  it("adds no stop when everything fits", async () => {
    const user = userEvent.setup();
    render(<Dialog title="Short" onClose={() => {}} footer={<button type="button">Add</button>}><div className="dlg-body"><p>Short</p></div></Dialog>);
    await user.tab();
    expect(screen.getByRole("button", { name: "Add" })).toHaveFocus();
  });
});
