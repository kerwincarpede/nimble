import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it } from "vitest";
import { leaveClickedButtonsUnfocused } from "../test/webkitFocus";
import { focusClickedButtons } from "./clickFocus";

let stop: (() => void)[] = [];
beforeEach(() => { stop = [leaveClickedButtonsUnfocused(), focusClickedButtons(window)]; });
afterEach(() => stop.forEach((end) => end()));

it("focuses a clicked button where the web view does not", async () => {
  const user = userEvent.setup();
  render(<section tabIndex={-1}><button type="button"><span>Record</span></button></section>);
  await user.click(screen.getByText("Record"));
  expect(screen.getByRole("button", { name: "Record" })).toHaveFocus();
});

it("leaves focus where the click handler puts it", async () => {
  const user = userEvent.setup();
  render(<><input aria-label="Name" /><button type="button" onClick={() => screen.getByRole("textbox").focus()}>Rename</button></>);
  await user.click(screen.getByRole("button", { name: "Rename" }));
  expect(screen.getByRole("textbox", { name: "Name" })).toHaveFocus();
});

it("leaves focus alone for a button that refuses it", async () => {
  const user = userEvent.setup();
  render(<><input aria-label="Command" /><button type="button" onMouseDown={(event) => event.preventDefault()}>Insert</button></>);
  await user.click(screen.getByRole("textbox", { name: "Command" }));
  await user.click(screen.getByRole("button", { name: "Insert" }));
  expect(screen.getByRole("textbox", { name: "Command" })).toHaveFocus();
});
